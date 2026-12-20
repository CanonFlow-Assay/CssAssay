import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { basename, resolve } from "node:path";
import { isDeepStrictEqual } from "node:util";
import {
  exitForVerdict,
  hasExpectedSource,
  isCleanMaximumReceipt,
  maskSourceBudgetReason,
  receiptsHaveIdenticalBytes,
} from "./wp5-receipt-contract.mjs";

const MAX_SOURCE_BYTES = 512 * 1024;

function parseArguments(argv) {
  const options = {};
  for (let index = 0; index < argv.length; index += 2) {
    const name = argv[index];
    if (!["--cli", "--bindings", "--evidence"].includes(name) || argv[index + 1] === undefined) {
      throw new Error(`Invalid runner arguments at ${name ?? "end of input"}.`);
    }
    options[name] = resolve(argv[index + 1]);
  }
  for (const name of ["--cli", "--bindings", "--evidence"]) {
    if (options[name] === undefined) throw new Error(`Missing ${name}.`);
  }
  return options;
}

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function writeJson(path, value) {
  writeFileSync(path, `${JSON.stringify(value, null, 2)}\n`);
}

const options = parseArguments(process.argv.slice(2));
const root = resolve(import.meta.dirname, "..");
const evidence = options["--evidence"];
const inputRoot = resolve(evidence, "inputs");
const receiptRoot = resolve(evidence, "receipts");
mkdirSync(inputRoot, { recursive: true });
mkdirSync(receiptRoot, { recursive: true });
const require = createRequire(import.meta.url);
const adapter = require(options["--bindings"]);
assert.equal(typeof adapter.check_css, "function");
assert.equal(typeof adapter.rule_catalog, "function");

const fixtures = {
  clean: readFileSync(resolve(root, "examples/wp0/clean.css")),
  violating: readFileSync(resolve(root, "examples/wp0/violating.css")),
  incomplete: readFileSync(resolve(root, "examples/wp0/incomplete.css")),
  trigger: readFileSync(resolve(root, "examples/wp3/trigger.css")),
  admitted: readFileSync(resolve(root, "examples/wp3/admitted.css")),
  compatibility: readFileSync(resolve(root, "examples/wp4/compatibility.css")),
  unicode: Buffer.from("\u{feff}/*😀*/@import \"x\";\r\n.😀 { display: -ms-grid; }"),
};
fixtures.maximum = Buffer.concat([
  fixtures.clean,
  Buffer.alloc(MAX_SOURCE_BYTES - fixtures.clean.length, 0x20),
]);
fixtures.overBudget = Buffer.concat([fixtures.maximum, Buffer.from(" ")]);

const cases = [
  ["clean", "clean", "modern", [], "Pass"],
  ["violating", "violating", "modern", [], "Fail"],
  ["incomplete", "incomplete", "modern", [], "Inconclusive"],
  ["unicode-utf16", "unicode", "modern", [], "Fail"],
  ["wp3-trigger-modern", "trigger", "modern", ["safari=15.4"], "Fail"],
  ["wp3-trigger-audit", "trigger", "audit", ["safari=15.4"], "Fail"],
  ["wp3-admitted", "admitted", "modern", ["safari=15.4"], "Inconclusive"],
  ["wp4-modern", "compatibility", "modern", ["safari=15.4"], "Fail"],
  ["wp4-audit", "compatibility", "audit", ["safari=15.4"], "Inconclusive"],
  ["wp4-supported", "compatibility", "modern", ["safari=16.2"], "Pass"],
  ["explicit-target-order", "clean", "audit", ["safari_ios=16.2.1", "firefox=115", "chrome_android=121.3"], "Pass"],
  ["maximum-source", "maximum", "modern", [], "Pass"],
];
const failureControl = process.env.CSSASSAY_WP5_FAILURE_CONTROL === "1";
const results = [];

for (const [id, fixture, profile, targets, expectedVerdict] of cases) {
  const directory = resolve(inputRoot, id);
  mkdirSync(directory);
  const input = resolve(directory, "playground.css");
  writeFileSync(input, fixtures[fixture]);
  const args = ["check", "playground.css", "--profile", profile, "--json"];
  for (const target of targets) args.push("--target", target);
  const native = spawnSync(options["--cli"], args, {
    cwd: directory,
    encoding: "utf8",
    maxBuffer: 16 * 1024 * 1024,
  });
  if (native.error) throw native.error;
  let nativeText = native.stdout;
  let nativeReceipt = JSON.parse(nativeText);
  const wasmText = adapter.check_css(fixtures[fixture].toString("utf8"), profile, targets.join(" "));
  const wasmReceipt = JSON.parse(wasmText);
  const inputSha256 = sha256(fixtures[fixture]);
  assert.equal(native.status, exitForVerdict(expectedVerdict), id);
  assert.equal(native.signal, null, id);
  assert.equal(native.stderr, "", id);
  assert.equal(nativeReceipt.verdict, expectedVerdict, id);
  assert.equal(wasmReceipt.verdict, expectedVerdict, id);
  assert.ok(hasExpectedSource(nativeReceipt, fixtures[fixture].length, inputSha256), id);
  assert.ok(hasExpectedSource(wasmReceipt, fixtures[fixture].length, inputSha256), id);
  if (id === "maximum-source") {
    assert.ok(isCleanMaximumReceipt(nativeReceipt, MAX_SOURCE_BYTES, inputSha256), "native maximum");
    assert.ok(isCleanMaximumReceipt(wasmReceipt, MAX_SOURCE_BYTES, inputSha256), "Wasm maximum");
  }
  if (failureControl && id === "clean") {
    const changed = structuredClone(nativeReceipt);
    changed.sources[0].sha256 = "0".repeat(64);
    nativeText = `${JSON.stringify(changed, null, 2)}\n`;
    nativeReceipt = changed;
  }
  writeFileSync(resolve(receiptRoot, `${id}.native.json`), nativeText);
  writeFileSync(resolve(receiptRoot, `${id}.wasm.json`), `${wasmText}\n`);
  if (!receiptsHaveIdenticalBytes(nativeText, wasmText)) {
    throw new Error(`WP5 receipt mismatch: ${id}`);
  }
  assert.ok(isDeepStrictEqual(nativeReceipt, wasmReceipt), id);
  results.push({
    id,
    comparison: "exact-receipt-bytes",
    inputSha256: sha256(fixtures[fixture]),
    inputBytes: fixtures[fixture].length,
    nativeInvocation: { executable: options["--cli"], args, cwd: directory },
    wasmInvocation: { function: "check_css", profile, targets },
    nativeExit: native.status,
    verdict: wasmReceipt.verdict,
    nativeReceiptSha256: sha256(nativeText),
    wasmReceiptSha256: sha256(`${wasmText}\n`),
  });
}

const budgetId = "over-budget";
const budgetDirectory = resolve(inputRoot, budgetId);
mkdirSync(budgetDirectory);
writeFileSync(resolve(budgetDirectory, "playground.css"), fixtures.overBudget);
const budgetArgs = ["check", "playground.css", "--profile", "modern", "--json"];
const nativeBudget = spawnSync(options["--cli"], budgetArgs, {
  cwd: budgetDirectory,
  encoding: "utf8",
  maxBuffer: 16 * 1024 * 1024,
});
if (nativeBudget.error) throw nativeBudget.error;
const wasmBudgetText = adapter.check_css(fixtures.overBudget.toString("utf8"), "modern", "");
const nativeBudgetReceipt = JSON.parse(nativeBudget.stdout);
const wasmBudgetReceipt = JSON.parse(wasmBudgetText);
writeFileSync(resolve(receiptRoot, `${budgetId}.native.json`), nativeBudget.stdout);
writeFileSync(resolve(receiptRoot, `${budgetId}.wasm.json`), `${wasmBudgetText}\n`);
assert.equal(nativeBudget.status, 2);
assert.equal(nativeBudget.signal, null);
assert.equal(nativeBudget.stderr, "");
for (const receipt of [nativeBudgetReceipt, wasmBudgetReceipt]) {
  assert.equal(receipt.verdict, "Inconclusive");
  assert.deepEqual(receipt.sources, []);
  assert.deepEqual(receipt.findings, []);
  assert.equal(receipt.missingEvidence.length, 1);
  assert.equal(receipt.missingEvidence[0].path, "playground.css");
  assert.equal(receipt.missingEvidence[0].location, null);
}
assert.equal(
  nativeBudgetReceipt.missingEvidence[0].reason,
  "The stylesheet exceeds the source byte budget.",
);
assert.equal(wasmBudgetReceipt.missingEvidence[0].reason, "The stylesheet exceeds 524288 bytes.");
assert.ok(isDeepStrictEqual(maskSourceBudgetReason(nativeBudgetReceipt), maskSourceBudgetReason(wasmBudgetReceipt)));
results.push({
  id: budgetId,
  comparison: "adapter-specific-source-budget-message",
  inputSha256: sha256(fixtures.overBudget),
  inputBytes: fixtures.overBudget.length,
  nativeInvocation: { executable: options["--cli"], args: budgetArgs, cwd: budgetDirectory },
  wasmInvocation: { function: "check_css", profile: "modern", targets: [] },
  nativeExit: nativeBudget.status,
  verdict: wasmBudgetReceipt.verdict,
  nativeReceiptSha256: sha256(nativeBudget.stdout),
  wasmReceiptSha256: sha256(`${wasmBudgetText}\n`),
});

const nativeCatalog = spawnSync(options["--cli"], ["catalog", "--json"], {
  cwd: root,
  encoding: "utf8",
});
if (nativeCatalog.error) throw nativeCatalog.error;
const wasmCatalog = adapter.rule_catalog();
writeFileSync(resolve(receiptRoot, "catalog.native.json"), nativeCatalog.stdout);
writeFileSync(resolve(receiptRoot, "catalog.wasm.json"), `${wasmCatalog}\n`);
assert.equal(nativeCatalog.status, 0);
assert.equal(nativeCatalog.signal, null);
assert.equal(nativeCatalog.stderr, "");
const catalog = JSON.parse(nativeCatalog.stdout);
assert.equal(catalog.length, 13);
assert.ok(isDeepStrictEqual(catalog, JSON.parse(wasmCatalog)));

const invalidTargets = [
  ["other=1", ["other=1"]],
  ["chrome=0", ["chrome=0"]],
  ["safari=-1", ["safari=-1"]],
  ["edge=1.2.3.4", ["edge=1.2.3.4"]],
  ["firefox=65536", ["firefox=65536"]],
  ["safari=16.", ["safari=16."]],
  ["edge=1 edge=2", ["edge=1", "edge=2"]],
];
const rejections = [];
for (const [target, nativeTargets] of invalidTargets) {
  const directory = resolve(inputRoot, "clean");
  const args = ["check", "playground.css", "--json"];
  for (const nativeTarget of nativeTargets) args.push("--target", nativeTarget);
  const native = spawnSync(options["--cli"], args, { cwd: directory, encoding: "utf8" });
  if (native.error) throw native.error;
  let wasmError;
  try {
    adapter.check_css(fixtures.clean.toString("utf8"), "modern", target);
  } catch (error) {
    wasmError = error;
  }
  assert.ok(wasmError instanceof Error, target);
  assert.equal(native.status, 64, target);
  assert.equal(native.signal, null, target);
  assert.equal(native.stdout, "", target);
  assert.equal(native.stderr, `${wasmError.message}\n`, target);
  rejections.push({ kind: "target", input: target, nativeExit: native.status, message: wasmError.message });
}

const invalidProfileArgs = ["check", "playground.css", "--profile", "strict", "--json"];
const invalidProfile = spawnSync(options["--cli"], invalidProfileArgs, {
  cwd: resolve(inputRoot, "clean"),
  encoding: "utf8",
});
if (invalidProfile.error) throw invalidProfile.error;
assert.equal(invalidProfile.status, 2);
assert.equal(invalidProfile.signal, null);
assert.equal(invalidProfile.stdout, "");
assert.match(invalidProfile.stderr, /invalid value 'strict'/);
assert.throws(
  () => adapter.check_css(fixtures.clean.toString("utf8"), "strict", ""),
  { message: "Choose the modern or audit profile." },
);
rejections.push({
  kind: "profile",
  input: "strict",
  nativeExit: invalidProfile.status,
  message: "Choose the modern or audit profile.",
});

const summary = {
  schemaVersion: "cssassay-wp5-evidence/1",
  status: "Pass",
  node: process.version,
  nativeExecutable: options["--cli"],
  nativeSha256: sha256(readFileSync(options["--cli"])),
  bindings: options["--bindings"],
  bindingsSha256: sha256(readFileSync(options["--bindings"])),
  wasm: resolve(options["--bindings"], "..", `${basename(options["--bindings"], ".js")}_bg.wasm`),
  wasmSha256: sha256(readFileSync(resolve(options["--bindings"], "..", `${basename(options["--bindings"], ".js")}_bg.wasm`))),
  exactReceiptCases: cases.length,
  boundaryCases: 1,
  rejectedInputs: rejections.length,
  catalogRules: catalog.length,
  failureControl: "The WP5 gate reruns this runner with CSSASSAY_WP5_FAILURE_CONTROL=1 and requires exit 1.",
  results,
  catalog: {
    nativeExit: nativeCatalog.status,
    nativeSha256: sha256(nativeCatalog.stdout),
    wasmSha256: sha256(`${wasmCatalog}\n`),
  },
  rejections,
};
writeJson(resolve(evidence, "wp5-summary.json"), summary);
process.stdout.write(`WP5 Pass: ${cases.length} exact receipts, 1 budget boundary, ${rejections.length} rejected inputs, ${catalog.length} catalogue rules.\n`);

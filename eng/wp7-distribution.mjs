import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { once } from "node:events";
import { appendFileSync, lstatSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { spawnSync } from "node:child_process";
import { resolve, sep } from "node:path";
import { expectedTarget, matchesSource } from "./wp6-contract.mjs";

const [distribution, output, chrome, automation, control] = process.argv.slice(2);
assert.ok([undefined, "corrupt-download", "linked-package"].includes(control));
const packageValidation = spawnSync(process.execPath,
  [resolve(import.meta.dirname, "wp7-package.mjs"), "extracted", distribution, "playground"], { encoding: "utf8" });
assert.equal(packageValidation.status, 0, packageValidation.stderr || packageValidation.stdout);
const require = createRequire(import.meta.url);
const { chromium } = require(resolve(automation));
const playwright = require(resolve(automation, "package.json")).version;
const evidence = resolve(output, control ?? "browser");
mkdirSync(evidence);
const path = (name) => resolve(evidence, name);
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
function regularWithin(root, name) {
  const lexicalRoot = resolve(root);
  const rootStat = lstatSync(lexicalRoot);
  assert.ok(rootStat.isDirectory() && !rootStat.isSymbolicLink(), "WP7 package root must be a real directory");
  const rootReal = realpathSync(lexicalRoot);
  let current = rootReal;
  for (const part of name.split("/")) {
    current = resolve(current, part);
    const stat = lstatSync(current);
    assert.ok(!stat.isSymbolicLink(), `WP7 symbolic link rejected: ${name}`);
    if (part !== name.split("/").at(-1)) assert.ok(stat.isDirectory(), `WP7 parent is not a directory: ${name}`);
  }
  assert.ok(lstatSync(current).isFile(), `WP7 packaged asset is not a regular file: ${name}`);
  assert.equal(lstatSync(current).nlink, 1, `WP7 multiply linked packaged asset: ${name}`);
  const resolved = realpathSync(current);
  assert.ok(resolved.startsWith(rootReal + sep), `WP7 packaged asset escapes root: ${name}`);
  return current;
}
regularWithin(distribution, "PROVENANCE.json");
regularWithin(distribution, "SHA256SUMS");
const provenance = JSON.parse(readFileSync(regularWithin(distribution, "PROVENANCE.json"), "utf8"));
assert.equal(provenance.schemaVersion, "cssassay-distribution-provenance/1");
assert.equal(provenance.artifact, "playground");
const manifest = new Map();
for (const line of readFileSync(regularWithin(distribution, "SHA256SUMS"), "utf8").split("\n").filter(Boolean)) {
  const [digest, name] = line.split(/ {2}/u);
  const relative = name.replace(/^\.\//u, "");
  assert.ok(!manifest.has(relative), `WP7 duplicate manifest entry: ${relative}`);
  manifest.set(relative, digest);
}
const files = new Map([
  ["/", "index.html"],
  ["/styles.css", "styles.css"],
  ["/app.js", "app.js"],
  ["/pkg/cssassay_web.js", "pkg/cssassay_web.js"],
  ["/pkg/cssassay_web_bg.wasm", "pkg/cssassay_web_bg.wasm"],
]);
assert.deepEqual([...manifest.keys()].sort(), [...files.values(), "LICENSE", "PROVENANCE.json"].sort());
const assets = new Map([...files].map(([url, name]) => {
  const bytes = readFileSync(regularWithin(distribution, name));
  assert.equal(sha256(bytes), manifest.get(name), `WP7 packaged asset mismatch: ${name}`);
  return [url, { bytes, sha256: sha256(bytes) }];
}));
const log = (event, data) => console.log(JSON.stringify({ event, data }));
const results = [];
const downloads = [];
const errors = [];
const served = new Set();

const server = createServer((request, response) => {
  const asset = assets.get(request.url);
  if (request.method !== "GET" || !asset) {
    errors.push("Unexpected request " + request.url);
    response.writeHead(404).end();
    return;
  }
  const type = request.url.endsWith(".wasm") ? "application/wasm"
    : request.url.endsWith(".js") ? "text/javascript"
      : request.url.endsWith(".css") ? "text/css" : "text/html";
  log("http", { url: request.url, type, sha256: asset.sha256 });
  served.add(request.url);
  response.writeHead(200, { "Content-Type": type, "Cache-Control": "no-store" });
  response.end(asset.bytes);
});

async function observe(page, name, example, verdict) {
  const css = await page.inputValue("#source");
  const digest = sha256(css);
  const text = await page.textContent("#receipt-text");
  writeFileSync(path(name + ".css"), css);
  writeFileSync(path(name + ".json"), text);
  const receipt = JSON.parse(text);
  assert.equal(receipt.schemaVersion, "cssassay-receipt/1");
  assert.equal(receipt.producer, "CssAssay");
  assert.equal(receipt.compatibilitySha256, provenance.compatibilitySha256);
  assert.equal(receipt.verdict, verdict);
  assert.equal(receipt.toolError, null);
  assert.ok(matchesSource(receipt, example, Buffer.byteLength(css), digest), "WP7 source mismatch");
  const target = await page.inputValue("#target");
  assert.deepEqual(receipt.policy, { profile: await page.inputValue("#profile"), target: expectedTarget(target) });
  assert.equal(await page.getAttribute("#status", "data-verdict"), verdict);
  assert.ok(await page.isEnabled("#download"));
  results.push({ name, example, verdict, sourceSha256: digest, receiptSha256: sha256(text) });
  log("receipt", results.at(-1));
  return text;
}

async function noReceipt(page) {
  const state = await page.evaluate(() => ({
    disabled: document.querySelector("#download").disabled,
    hidden: document.querySelector("#receipt").hidden,
    json: document.querySelector("#receipt-text").textContent,
    count: document.querySelector("#findings").childElementCount,
    scope: document.querySelector("#scope").textContent,
    verdict: document.querySelector("#status").dataset.verdict ?? null,
    status: document.querySelector("#status").textContent,
  }));
  assert.ok(state.disabled && state.hidden && !state.json && !state.count && !state.scope);
  assert.equal(state.verdict, null);
  assert.match(state.status, /Run the check/u);
  log("edited", state);
}

async function download(page, name, shownText) {
  const pending = page.waitForEvent("download");
  const [file] = await Promise.all([pending, page.click("#download")]);
  assert.equal(file.suggestedFilename(), "cssassay-receipt.json");
  const destination = path(name + ".download.json");
  await file.saveAs(destination);
  if (control === "corrupt-download") appendFileSync(destination, "\n");
  const shown = Buffer.from(shownText);
  const bytes = readFileSync(destination);
  const row = { name, filename: file.suggestedFilename(), bytes: bytes.length,
    shown: sha256(shown), saved: sha256(bytes) };
  log("download", row);
  assert.ok(bytes.equals(shown), "WP7 download bytes differ from displayed receipt");
  downloads.push(row);
}

async function replay(page, origin) {
  await page.goto(origin);
  await page.waitForSelector("#status[data-verdict]");
  assert.deepEqual(served, new Set(assets.keys()));
  assert.equal(await page.locator("#catalogue details").count(), 13);
  await observe(page, "initial", "modern", "Pass");
  await page.selectOption("#example", "legacy");
  await observe(page, "legacy", "legacy", "Fail");

  const edited = "/* packaged playground */\n.card {\n  display: -ms-grid;\n}\n";
  await page.fill("#source", edited);
  await noReceipt(page);
  await page.click("#run");
  const failed = await observe(page, "button", "custom", "Fail");
  assert.equal(JSON.parse(failed).findings[0].location.line, 3);

  await page.locator("#source").focus();
  await page.keyboard.press("Control+Enter");
  await observe(page, "shortcut", "custom", "Fail");
  await page.fill("#source", edited.replace("-ms-grid", "grid"));
  await noReceipt(page);
  await page.locator("#source").focus();
  await page.keyboard.press("Control+Enter");
  const shown = await observe(page, "repaired", "custom", "Pass");
  await download(page, "repaired", shown);
  await page.screenshot({ path: path("packaged-playground.png") });
  assert.deepEqual(errors, []);
}

async function run() {
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const origin = "http://127.0.0.1:" + server.address().port;
  const browser = await chromium.launch({ executablePath: chrome, headless: true, timeout: 15000,
    args: ["--no-proxy-server", "--disable-background-networking", "--disable-component-update",
      "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"] });
  try {
    const context = await browser.newContext({ viewport: { width: 1280, height: 850 }, acceptDownloads: true });
    context.setDefaultTimeout(5000);
    await context.route("**/*", (route) => {
      const url = route.request().url();
      if (new URL(url).origin === origin) return route.continue();
      errors.push("Blocked non-local request " + url);
      return route.abort();
    });
    const page = await context.newPage();
    page.on("pageerror", (error) => errors.push(error.message));
    page.on("requestfailed", (request) => errors.push(request.url()));
    page.on("console", (message) => {
      log("console", { type: message.type(), text: message.text() });
      if (message.type() === "error") errors.push(message.text());
    });
    try {
      await replay(page, origin);
    } finally {
      await context.close();
    }
    return { schemaVersion: "cssassay-wp7/1", status: "Pass",
      browser: { version: browser.version(), playwright, platform: process.platform, origin },
      provenance, assets: [...files].map(([url, name]) => ({ url, name, sha256: assets.get(url).sha256 })),
      results, downloads };
  } finally {
    await browser.close();
  }
}

try {
  const summary = await run();
  writeFileSync(path("summary.json"), JSON.stringify(summary, null, 2) + "\n");
} finally {
  server.closeAllConnections();
  server.close();
  log("closed", { listening: server.listening, errors });
}

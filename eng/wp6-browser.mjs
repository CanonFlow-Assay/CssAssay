import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { once } from "node:events";
import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { resolve } from "node:path";
import { contrast, examples, expectedTarget, matchesSource, reflowed } from "./wp6-contract.mjs";

const [output, chrome, automation, control] = process.argv.slice(2);
assert.ok([undefined, "stale-source", "corrupt-download"].includes(control));
const require = createRequire(import.meta.url);
const { chromium } = require(resolve(automation));
const playwright = require(resolve(automation, "package.json")).version;
const extension = resolve(import.meta.dirname, "wp6-zoom");
const evidence = resolve(output, control ?? "browser");
mkdirSync(evidence);
const path = (name) => resolve(evidence, name);
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const compatibility = sha256(readFileSync("crates/core/data/browser-support.json"));
const log = (event, data) => console.log(JSON.stringify({ event, data }));
const results = [];
const views = [];
const downloads = [];
const errors = [];
const served = new Set();

// Only these five files are reachable. Never map request paths to the filesystem.
const assets = new Map([
  ["/", ["text/html", "playground/index.html"]],
  ["/styles.css", ["text/css", "playground/styles.css"]],
  ["/app.js", ["text/javascript", "playground/app.js"]],
  ["/pkg/cssassay_web.js", ["text/javascript", resolve(output, "pkg/cssassay_web.js")]],
  ["/pkg/cssassay_web_bg.wasm", ["application/wasm", resolve(output, "pkg/cssassay_web_bg.wasm")]],
].map(([url, [type, file]]) => [url, { type, bytes: readFileSync(file) }]));

const server = createServer((request, response) => {
  const asset = assets.get(request.url);
  if (request.method !== "GET" || !asset) {
    errors.push("Unexpected request " + request.url);
    response.writeHead(404).end();
    return;
  }
  log("http", { url: request.url, type: asset.type, sha256: sha256(asset.bytes) });
  served.add(request.url);
  response.writeHead(200, { "Content-Type": asset.type, "Cache-Control": "no-store" });
  response.end(asset.bytes);
});

async function observe(page, name, example, verdict, profile = "modern", target = examples[example]?.[1]) {
  const css = await page.inputValue("#source");
  const digest = sha256(css);
  const text = await page.textContent("#receipt-text");
  writeFileSync(path(name + ".css"), css);
  writeFileSync(path(name + ".json"), text);
  const receipt = JSON.parse(text);
  const status = await page.innerText("#status");
  const row = { name, example, profile, target, status, sourceSha256: digest, receiptSha256: sha256(text) };
  log("receipt", row);
  assert.equal(await page.inputValue("#example"), example);
  assert.equal(await page.inputValue("#profile"), profile);
  assert.equal(await page.inputValue("#target"), target);
  assert.equal(receipt.schemaVersion, "cssassay-receipt/1");
  assert.equal(receipt.producer, "CssAssay");
  assert.equal(receipt.ruleset, "modern-css/1");
  assert.equal(receipt.compatibilitySha256, compatibility);
  assert.deepEqual(receipt.policy, { profile, target: expectedTarget(target) });
  assert.equal(receipt.verdict, verdict);
  assert.equal(receipt.toolError, null);
  assert.ok(matchesSource(receipt, example, Buffer.byteLength(css), digest), "WP6 source mismatch");
  const errors = receipt.findings.filter((finding) => finding.severity === "error").length;
  const warnings = receipt.findings.length - errors;
  const gaps = receipt.missingEvidence.length;
  assert.equal(await page.getAttribute("#status", "data-verdict"), verdict);
  assert.ok(status.includes([verdict, errors + " errors", warnings + " warnings", gaps + " evidence gaps"].join(" · ")));
  assert.equal(await page.innerText("#scope"), ["playground.css", Buffer.byteLength(css) + " bytes", "modern-css/1"].join(" · "));
  assert.ok(await page.isEnabled("#download"));
  assert.ok(await page.isVisible("#receipt summary"));
  const labels = await page.locator("#findings li p").allTextContents();
  assert.deepEqual(labels, [...receipt.findings.map((item) => item.message), ...receipt.missingEvidence.map((gap) => gap.reason)]);
  results.push(row);
  return receipt;
}

async function noReceipt(page, reason) {
  const state = await page.evaluate(() => ({
    disabled: document.querySelector("#download").disabled,
    hidden: document.querySelector("#receipt").hidden,
    json: document.querySelector("#receipt-text").textContent,
    count: document.querySelector("#findings").childElementCount,
    scope: document.querySelector("#scope").textContent,
    verdict: document.querySelector("#status").dataset.verdict ?? null,
    status: document.querySelector("#status").textContent,
  }));
  log(reason, state);
  assert.ok(state.disabled && state.hidden && !state.json && !state.count && !state.scope);
  assert.equal(state.verdict, reason === "edited" ? null : "ToolFailure");
  assert.match(state.status, reason === "edited" ? /Run the check/ : /ToolFailure/);
}

async function download(page, name, keyboard = false) {
  assert.ok(await page.isVisible("#receipt-text"));
  const shown = Buffer.from(await page.textContent("#receipt-text"));
  assert.ok(shown.equals(readFileSync(path(name + ".json"))));
  const pending = page.waitForEvent("download");
  const [file] = await Promise.all([pending, keyboard ? page.keyboard.press("Enter") : page.click("#download")]);
  assert.equal(file.suggestedFilename(), "cssassay-receipt.json");
  const destination = path(name + ".download.json");
  await file.saveAs(destination);
  if (control === "corrupt-download") appendFileSync(destination, "\n");
  const bytes = readFileSync(destination);
  const row = { name, filename: file.suggestedFilename(), bytes: bytes.length, shown: sha256(shown), saved: sha256(bytes) };
  log("download", row);
  assert.ok(bytes.equals(shown), "WP6 download bytes differ from displayed receipt");
  downloads.push(row);
}

async function focus(page, key, selector) {
  await page.keyboard.press(key);
  const actual = await page.evaluate((expected) => {
    const node = document.activeElement;
    const rect = node.getBoundingClientRect();
    const style = getComputedStyle(node);
    return {
      matches: node.matches(expected) && node.matches(":focus-visible"),
      element: node.id || node.tagName,
      outline: style.outline, width: parseFloat(style.outlineWidth), clip: style.clipPath,
      visible: rect.top < innerHeight && rect.bottom > 0 && rect.left >= 0 && rect.right <= innerWidth,
    };
  }, selector);
  log("focus", { key, selector, ...actual });
  assert.ok(actual.matches && actual.visible && actual.width >= 3 && actual.clip === "none", selector);
}

async function colors(page, theme) {
  const samples = await page.evaluate(() => {
    const background = (node) => {
      const color = getComputedStyle(node).backgroundColor;
      return color === "rgba(0, 0, 0, 0)" ? background(node.parentElement) : color;
    };
    const selectors = ["body", "a", ".intro p", ".panel", "#run", "select", "#source", ".small",
      "#status", ".jump", "#download", ".severity", ".receipt-body", "summary", ".site-footer"];
    return selectors.map((selector) => {
      const node = document.querySelector(selector);
      const style = getComputedStyle(node);
      return { selector, color: style.color, background: background(node) };
    });
  });
  assert.equal(samples[0].background, theme === "dark" ? "rgb(15, 23, 42)" : "rgb(248, 250, 252)");
  for (const sample of samples) {
    const ratio = contrast(sample.color, sample.background);
    log("contrast", { theme, ...sample, ratio });
    assert.ok(ratio >= 4.5, sample.selector);
  }
}

async function layout(page, worker, theme, factor) {
  // Real browser zoom. A viewport resize, pinch or screenshot scale alone cannot pass.
  const zoom = await worker.evaluate((value) => self.setTabZoom(value), factor);
  await page.waitForFunction((expected) => devicePixelRatio === expected, factor);
  const metrics = await page.evaluate(() => ({
    width: innerWidth, height: innerHeight, dpr: devicePixelRatio, visualScale: visualViewport.scale,
    pageWidth: document.documentElement.scrollWidth,
    columns: getComputedStyle(document.querySelector(".workspace")).gridTemplateColumns.split(" ").length,
    overflow: [...document.querySelectorAll("body, main, .panel, .options, select, textarea, .diagnostic, .receipt-body, pre, .rule")]
      .filter((node) => node.scrollWidth > node.clientWidth + 1).map((node) => node.id || node.className || node.tagName),
  }));
  const view = { theme, factor, zoom, ...metrics };
  log("viewport", view);
  assert.ok(reflowed(view, factor), "WP6 reflow or zoom mismatch");
  views.push(view);
}

async function capture(page, name) {
  await page.locator("#download").evaluate((node) => node.scrollIntoView({ block: "center" }));
  const session = await page.context().newCDPSession(page);
  const { data } = await session.send("Page.captureScreenshot", { captureBeyondViewport: false });
  await session.detach();
  writeFileSync(path(name + ".png"), Buffer.from(data, "base64"));
}

async function boundaries(page) {
  const checks = await page.evaluate(async () => {
    const { decodeReceipt, decodeRules } = await import(location.origin + "/app.js");
    const engine = await import(location.origin + "/pkg/cssassay_web.js");
    const rules = decodeRules(engine.rule_catalog());
    const labels = new Map(rules.map((rule) => [rule.id, rule.title]));
    const decode = (json) => decodeReceipt(json, labels);
    const valid = decode(engine.check_css("a { display: gird }", "modern", ""));
    const pass = decode(engine.check_css("a { display: grid }", "modern", ""));
    const budget = decode(engine.check_css(" ".repeat(524289), "modern", ""));
    const invalid = (changes) => decode(JSON.stringify({ ...valid, ...changes })) === null;
    const failure = { ...pass, verdict: "ToolFailure", toolError: "Unavailable data", sources: [] };
    const malformed = (read) => {
      try {
        return read() === null;
      } catch {
        return false;
      }
    };
    return {
      extra: {
        actualPass: pass.verdict === "Pass",
        toolFailure: decode(JSON.stringify(failure))?.verdict === "ToolFailure",
        malformedCatalogue: malformed(() => decodeRules("[")),
        malformedReceipt: malformed(() => decode("{")),
        incompleteRule: decodeRules(JSON.stringify([{ id: "x", title: "X" }])) === null,
        missingFindings: invalid({ findings: undefined }),
        unknownRule: invalid({ findings: [{ ...valid.findings[0], rule: "unknown" }] }),
        wrongPath: invalid({ findings: [{ ...valid.findings[0], path: "different.css" }] }),
        badGapPath: invalid({ missingEvidence: [{ location: null, reason: "missing" }] }),
        passWithError: decode(JSON.stringify({ ...pass, toolError: "unexpected" })) === null,
        failureWithSource: decode(JSON.stringify({ ...failure, sources: pass.sources })) === null,
      },
      actualFailure: valid.verdict === "Fail",
      actualGap: budget.verdict === "Inconclusive" && budget.sources.length === 0,
      wrongVerdict: invalid({ verdict: "Pass" }),
      badLocation: invalid({ findings: [{ ...valid.findings[0], location: { line: 0, column: 1 } }] }),
      missingMessage: invalid({ findings: [{ ...valid.findings[0], message: null }] }),
      emptyCatalogue: decodeRules("[]") === null,
      duplicateRule: decodeRules(JSON.stringify([...rules, rules[0]])) === null,
    };
  });
  const { extra, ...original } = checks;
  log("decoders", original);
  log("boundaryChecks", extra);
  for (const [name, passed] of Object.entries({ ...original, ...extra })) {
    assert.equal(passed, true, name);
  }
}

async function checkPolicy(context, origin) {
  // Isolate the expected CSP error from the real replay's clean console assertion.
  const probe = await context.newPage();
  try {
    await probe.goto(origin);
    await probe.waitForSelector("#status[data-verdict=Pass]");
    const blocked = await probe.evaluate(async () => {
      const violation = new Promise((resolve) => {
        const timer = setTimeout(() => resolve(null), 2000);
        document.addEventListener("securitypolicyviolation", (event) => {
          clearTimeout(timer);
          resolve([event.effectiveDirective, event.blockedURI, event.disposition]);
        }, { once: true });
      });
      const rejected = await fetch("data:text/plain,blocked").then(() => false, () => true);
      return { rejected, violation: await violation };
    });
    log("blockedConnection", blocked);
    assert.deepEqual(blocked, { rejected: true, violation: ["connect-src", "data", "enforce"] });
  } finally {
    await probe.close();
  }
}

async function checkInvalidResult(context, origin) {
  // Intercept only this tab's generated binding. The main replay uses the real Wasm engine.
  const probe = await context.newPage();
  try {
    const binding = assets.get("/pkg/cssassay_web.js").bytes.toString();
    const original = "export function check_css(";
    assert.ok(binding.includes(original));
    const body = binding.replace(original, "function originalCheck(") + `
      let firstCall = true;
      export function check_css(...args) {
        if (!firstCall) return "{";
        firstCall = false;
        return originalCheck(...args);
      }
    `;
    await probe.route(origin + "/pkg/cssassay_web.js", (route) =>
      route.fulfill({ contentType: "text/javascript", body }));
    await probe.goto(origin);
    await probe.waitForSelector("#status[data-verdict=Pass]");
    assert.ok(await probe.isEnabled("#download"));
    await probe.click("#run");
    await noReceipt(probe, "invalid");
    assert.match(await probe.textContent("#status"), /invalid receipt/);
    log("invalidReceipt", { staleResultCleared: true });
  } finally {
    await probe.close();
  }
}

async function accessibleControls(page) {
  const controls = [
    ["button", "Run check", "run"],
    ["combobox", "Example", "example"],
    ["combobox", "Policy", "profile"],
    ["combobox", "Browser target", "target"],
    ["textbox", "CSS source", "source"],
    ["button", "Download JSON", "download"],
    ["list", "Findings", "findings"],
  ];
  for (const [role, name, id] of controls) {
    const control = page.getByRole(role, { name, exact: true });
    assert.equal(await control.getAttribute("id"), id);
    assert.ok(await control.isVisible(), name);
  }
  assert.equal(await page.getByRole("status").getAttribute("id"), "status");
  assert.equal(await page.getAttribute("#source", "aria-describedby"), "editor-help");
  assert.ok(await page.isVisible("#editor-help"));
  log("accessibleControls", controls);
}

async function replay(page, worker, origin) {
  const styleResponse = page.waitForResponse(origin + "/styles.css");
  const documentResponse = await page.goto(origin);
  const style = await styleResponse;
  const header = await documentResponse.headerValue("content-security-policy");
  const sheet = await page.evaluate(() => {
    const links = document.head.querySelectorAll('link[rel="stylesheet"]');
    const [link] = links;
    return links.length === 1 && link.href === location.origin + "/styles.css"
      && link.sheet !== null && !link.sheet.disabled && link.sheet.cssRules.length > 0;
  });
  const delivery = { header, sheet, status: style.status(), type: await style.headerValue("content-type") };
  log("localDelivery", delivery);
  assert.deepEqual(delivery, { header: null, sheet: true, status: 200, type: "text/css" });
  await page.waitForSelector("#status[data-verdict]");
  assert.deepEqual(served, new Set(assets.keys()));
  assert.equal(await page.locator("#catalogue details").count(), 13);
  assert.equal(await page.locator("#example option:enabled").count(), Object.keys(examples).length);
  assert.equal(await page.locator("#target option").count(), 5);
  assert.equal(await page.locator("#profile option").count(), 2);
  const csp = await page.getAttribute("meta[http-equiv=Content-Security-Policy]", "content");
  assert.equal(csp, "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'");
  log("csp", csp);
  await accessibleControls(page);
  if (control === "stale-source") {
    await page.locator("#source").evaluate((node) => { node.value += " "; });
  }
  await observe(page, "initial", "modern", "Pass");
  await boundaries(page);
  await focus(page, "Tab", ".skip");
  await page.screenshot({ path: path("skip.png") });
  await focus(page, "Enter", "#main");
  assert.equal(new URL(page.url()).hash, "#main");
  for (const selector of ["#run", "#example", "#profile", "#target", "#source", "#download", "#receipt summary"]) {
    await focus(page, "Tab", selector);
  }
  await focus(page, "Enter", "#receipt summary");
  await focus(page, "Tab", ".receipt-body");
  await focus(page, "Shift+Tab", "#receipt summary");
  await focus(page, "Shift+Tab", "#download");
  await download(page, "initial", true);

  for (const example of ["legacy", "fallback", "guard", "invalid"]) {
    const [, , verdict] = examples[example];
    if (example === "legacy") {
      for (const selector of ["#source", "#target", "#profile", "#example"]) {
        await focus(page, "Shift+Tab", selector);
      }
      await focus(page, "ArrowDown", "#example");
    } else {
      await page.selectOption("#example", example);
    }
    const receipt = await observe(page, example, example, verdict);
    if (example === "legacy") {
      assert.equal(receipt.findings.length, 5);
      assert.equal(receipt.findings.filter((item) => item.severity === "error").length, 2);
      await focus(page, "Tab", "#profile");
      await focus(page, "ArrowDown", "#profile");
      const audit = await observe(page, "audit", example, "Pass", "audit");
      assert.equal(audit.findings.length, 5);
      assert.ok(audit.findings.every((item) => item.severity === "warning"));
      await focus(page, "ArrowUp", "#profile");
      await observe(page, "restored", example, "Fail");
    }
    if (example === "guard") {
      assert.equal(receipt.missingEvidence[0].location.line, 3);
      await download(page, "guard");
      for (const [target, outcome] of [["safari=17", "Pass"], ["firefox=115", "Pass"], ["chrome=109", "Inconclusive"], ["", "Pass"]]) {
        await page.selectOption("#target", target);
        await observe(page, "target-" + (target || "baseline"), example, outcome, "modern", target);
      }
    }
    if (example === "invalid") assert.equal(receipt.findings[0].rule, "invalid-css");
  }

  const edited = "/* 🌐 */\n.card {\n  display: -ms-grid;\n}\n";
  await page.fill("#source", edited);
  await noReceipt(page, "edited");
  await page.click("#run");
  const checked = await observe(page, "button", "custom", "Fail", "modern", "");
  assert.deepEqual(checked.findings[0].location, { line: 3, column: 3 });
  await page.locator("#download").focus();
  await focus(page, "Tab", ".jump");
  assert.equal(await page.innerText(".jump"), "Line 3");
  await focus(page, "Enter", "#source");
  const selection = await page.locator("#source").evaluate((node) => ({
    start: node.selectionStart, end: node.selectionEnd,
    selected: node.value.slice(node.selectionStart, node.selectionEnd),
  }));
  log("selection", selection);
  assert.equal(selection.start, edited.indexOf("  display"));
  assert.equal(selection.selected, "  display: -ms-grid;");
  await page.keyboard.insertText("  display: grid;");
  await noReceipt(page, "edited");
  await focus(page, "Control+Enter", "#source");
  assert.equal(await page.inputValue("#source"), edited.replace("-ms-grid", "grid"));
  await observe(page, "shortcut", "custom", "Pass", "modern", "");
  await download(page, "shortcut");

  // Exercise the real adapter's rejection path, without replacing its exports.
  await page.locator("#profile").evaluate((select) => select.add(new Option("Invalid", "invalid")));
  await page.selectOption("#profile", "invalid");
  await noReceipt(page, "bad-profile");
  assert.match(await page.textContent("#status"), /Choose the modern or audit profile/);
  await page.selectOption("#profile", "modern");
  await observe(page, "recovered", "custom", "Pass", "modern", "");
  await page.selectOption("#example", "modern");
  await observe(page, "modern", "modern", "Pass");

  await page.selectOption("#example", "legacy");
  await page.locator(".jump").first().click();
  for (const theme of ["light", "dark"]) {
    await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
    await colors(page, theme);
    for (const factor of [1, 2, 4]) {
      await layout(page, worker, theme, factor);
      await focus(page, "Tab", "#download");
      await focus(page, "Shift+Tab", "#source");
      await focus(page, "Control+Enter", "#source");
      const name = theme + "-" + factor + "x";
      await observe(page, name, "legacy", "Fail");
      await focus(page, "Tab", "#download");
      await capture(page, name);
      await download(page, name, true);
      await focus(page, "Shift+Tab", "#source");
    }
  }
  await worker.evaluate(() => self.setTabZoom(1));
  await page.waitForFunction(() => devicePixelRatio === 1);
  await page.setViewportSize({ width: 375, height: 812 });
  await page.emulateMedia({ forcedColors: "active" });
  await focus(page, "Tab", "#download");
  const narrow = await page.evaluate(() => ({
    width: innerWidth, height: innerHeight, pageWidth: document.documentElement.scrollWidth,
    forcedColors: matchMedia("(forced-colors: active)").matches,
    reducedMotion: matchMedia("(prefers-reduced-motion: reduce)").matches,
    stacked: document.querySelector(".results-panel").offsetTop > document.querySelector(".input-panel").offsetTop,
  }));
  log("narrow", narrow);
  assert.deepEqual(narrow, { width: 375, height: 812, pageWidth: 375, forcedColors: true, reducedMotion: true, stacked: true });
  await page.screenshot({ path: path("narrow.png") });
  return narrow;
}

async function run() {
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const origin = "http://127.0.0.1:" + server.address().port;
  const context = await chromium.launchPersistentContext("", {
    executablePath: chrome, headless: true, viewport: { width: 1280, height: 850 },
    colorScheme: "light", acceptDownloads: true, timeout: 15000,
    args: ["--no-proxy-server", "--disable-background-networking", "--disable-component-update",
      "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1",
      "--disable-extensions-except=" + extension, "--load-extension=" + extension],
  });
  try {
    context.setDefaultTimeout(5000);
    await context.route("**/*", (route) => {
      const url = route.request().url();
      if (new URL(url).origin === origin) return route.continue();
      errors.push("Blocked non-local request " + url);
      return route.abort();
    });
    const [page] = context.pages();
    page.on("pageerror", (error) => errors.push(error.message));
    page.on("requestfailed", (request) => errors.push(request.url()));
    page.on("console", (message) => {
      log("console", { type: message.type(), text: message.text() });
      if (message.type() === "error") errors.push(message.text());
    });
    const worker = context.serviceWorkers()[0] ?? await context.waitForEvent("serviceworker");
    const browser = { version: context.browser().version(), playwright, platform: process.platform, origin };
    log("browser", browser);
    const narrow = await replay(page, worker, origin);
    await checkPolicy(context, origin);
    await checkInvalidResult(context, origin);
    assert.deepEqual(errors, []);
    return { schemaVersion: "cssassay-wp6/1", status: "Pass", browser, results, downloads, views, narrow };
  } finally {
    await context.close();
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

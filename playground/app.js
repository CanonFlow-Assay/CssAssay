const examples = {
  modern: {
    target: "",
    css: `.catalog {
  container-type: inline-size;
  padding-inline: 1rem;
}

.cards {
  display: grid;
  grid-template-columns: 1fr;
  gap: 1rem;
}

@container (min-width: 34rem) {
  .cards {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
`,
  },
  legacy: {
    target: "",
    css: `.cards {
  display: -ms-grid;
  *zoom: 1;
}

.card {
  float: left;
  width: 50%;
  padding-left: 1rem;
  height: 64px;
  overflow: hidden;
}
`,
  },
  fallback: {
    target: "safari=15.4",
    css: `.card {
  color: #292240;
  padding-inline: 1rem;
}

@supports (color: color-mix(in srgb, rebeccapurple, white)) {
  .card {
    color: color-mix(in srgb, rebeccapurple, white);
  }
}
`,
  },
  guard: {
    target: "safari=15.4",
    css: `@supports (color: color-mix(in srgb, rebeccapurple, white)) {
  .card {
    color: color-mix(in srgb, rebeccapurple, white);
  }
}
`,
  },
  invalid: {
    target: "",
    css: `.cards {
  display: gird;
  gap: ;
}
`,
  },
};

const byId = (id) => document.getElementById(id);
const example = byId("example");
const profile = byId("profile");
const target = byId("target");
const source = byId("source");
const run = byId("run");
const status = byId("status");
const scope = byId("scope");
const findings = byId("findings");
const receipt = byId("receipt");
const receiptText = byId("receipt-text");
const download = byId("download");
const catalogue = byId("catalogue");

const verdicts = new Set(["Pass", "Fail", "Inconclusive", "ToolFailure"]);
const icons = { Pass: "✓", Fail: "×", Inconclusive: "?", ToolFailure: "!" };
const levels = { error: "Error", warning: "Warning", missing: "Missing evidence" };
let downloadUrl;

function clearReceipt() {
  scope.textContent = "";
  findings.replaceChildren();
  receipt.hidden = true;
  receiptText.textContent = "";
  download.disabled = true;
  if (downloadUrl) {
    URL.revokeObjectURL(downloadUrl);
    downloadUrl = undefined;
  }
}

function showStatus(text, verdict) {
  status.textContent = text;
  if (verdict) {
    status.dataset.verdict = verdict;
  } else {
    delete status.dataset.verdict;
  }
}

function createText(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  node.textContent = text;
  return node;
}

function goTo(place) {
  const lines = source.value.split("\n");
  const start = lines.slice(0, place.line - 1).reduce((total, line) => total + line.length + 1, 0);
  const end = start + (lines[place.line - 1]?.length ?? 0);
  source.focus();
  source.setSelectionRange(start, end);
}

function diagnostic(title, message, level, place) {
  const item = createText("li", "diagnostic", "");
  const heading = createText("div", "diagnostic-title", "");
  const marker = createText("span", "severity", levels[level]);
  marker.dataset.level = level;
  heading.append(marker, createText("span", "", title));
  if (place && Number.isSafeInteger(place.line) && place.line > 0) {
    const jump = createText("button", "jump", `Line ${place.line}`);
    jump.type = "button";
    jump.addEventListener("click", () => goTo(place));
    heading.append(jump);
  }
  item.append(heading, createText("p", "", message));
  return item;
}

function validLocation(value) {
  return value && Number.isSafeInteger(value.line) && value.line > 0
    && Number.isSafeInteger(value.column) && value.column > 0;
}

function hasText(value) {
  return typeof value === "string" && value.trim().length > 0;
}

// Validate the fields used for presentation before enabling a download.
export function decodeReceipt(json, labels) {
  let value;
  try {
    value = JSON.parse(json);
  } catch {
    return null;
  }
  if (!value || value.schemaVersion !== "cssassay-receipt/1" || !verdicts.has(value.verdict)) return null;
  if (value.producer !== "CssAssay" || !hasText(value.ruleset) || !Array.isArray(value.sources)) return null;
  const validFinding = (item) => item?.path === "playground.css" && labels.has(item.rule) && hasText(item.message)
    && (item.severity === "error" || item.severity === "warning") && validLocation(item.location);
  const validGap = (item) => item?.path === "playground.css" && hasText(item.reason)
    && (item.location === null || validLocation(item.location));
  if (!Array.isArray(value.findings) || !value.findings.every(validFinding)) return null;
  if (!Array.isArray(value.missingEvidence) || !value.missingEvidence.every(validGap)) return null;
  if (value.verdict === "ToolFailure") {
    return hasText(value.toolError) && !value.sources.length && !value.findings.length ? value : null;
  }
  if (value.toolError !== null) return null;
  if (value.sources.length === 0) {
    return value.verdict === "Inconclusive" && value.missingEvidence.length && !value.findings.length ? value : null;
  }
  const [input] = value.sources;
  if (value.sources.length !== 1 || input?.path !== "playground.css"
    || !Number.isSafeInteger(input.bytes) || input.bytes < 0 || input.bytes > 524288) return null;
  const hasErrors = value.findings.some((item) => item.severity === "error");
  const expected = hasErrors ? "Fail" : value.missingEvidence.length ? "Inconclusive" : "Pass";
  return value.verdict === expected ? value : null;
}

export function decodeRules(json) {
  let value;
  try {
    value = JSON.parse(json);
  } catch {
    return null;
  }
  const validRule = (item) => item && hasText(item.id) && hasText(item.title) && hasText(item.explanation);
  if (!Array.isArray(value) || !value.length || !value.every(validRule)) return null;
  return new Set(value.map((item) => item.id)).size === value.length ? value : null;
}

function render(result, json, labels) {
  clearReceipt();
  const errors = result.findings.filter((item) => item.severity === "error").length;
  const warnings = result.findings.length - errors;
  const [input] = result.sources;
  scope.textContent = input
    ? `${input.path} · ${input.bytes} bytes · ${result.ruleset}`
    : "The checker evaluated no source.";
  showStatus(`${icons[result.verdict]} ${result.verdict} · ${errors} errors · ${warnings} warnings · ${result.missingEvidence.length} evidence gaps`, result.verdict);
  for (const item of result.findings) {
    const title = labels.get(item.rule) ?? item.rule;
    findings.append(diagnostic(title, item.message, item.severity, item.location));
  }
  for (const gap of result.missingEvidence) {
    findings.append(diagnostic("Scope or browser evidence", gap.reason, "missing", gap.location));
  }
  if (result.toolError) findings.append(diagnostic("Checker failure", result.toolError, "error"));
  if (result.verdict === "Pass" && findings.childElementCount === 0) {
    findings.append(createText("li", "diagnostic", "The checker found no violations in this stylesheet."));
  }
  receiptText.textContent = json;
  receipt.hidden = false;
  download.disabled = false;
}

function showCatalogue(rules) {
  const labels = new Map();
  for (const rule of rules) {
    labels.set(rule.id, rule.title);
    const section = createText("details", "rule", "");
    section.append(
      createText("summary", "", rule.title),
      createText("p", "small", rule.explanation),
      createText("code", "", rule.id),
    );
    catalogue.append(section);
  }
  return labels;
}

function setExample() {
  const sample = Object.hasOwn(examples, example.value) ? examples[example.value] : examples.modern;
  source.value = sample.css;
  target.value = sample.target;
}

async function start() {
  setExample();
  try {
    const engine = await import("./pkg/cssassay_web.js");
    await engine.default();
    const rules = decodeRules(engine.rule_catalog());
    if (!rules) {
      showStatus("! ToolFailure · The checker returned an invalid rule catalogue.", "ToolFailure");
      return;
    }
    const labels = showCatalogue(rules);
    const check = () => {
      try {
        const json = engine.check_css(source.value, profile.value, target.value);
        const result = decodeReceipt(json, labels);
        if (result) {
          render(result, json, labels);
        } else {
          clearReceipt();
          showStatus("! ToolFailure · The checker returned an invalid receipt.", "ToolFailure");
        }
      } catch (error) {
        clearReceipt();
        const message = error instanceof Error ? error.message : "The checker stopped.";
        showStatus(`! ToolFailure · ${message}`, "ToolFailure");
      }
    };
    const invalidate = () => {
      example.value = "custom";
      if (!status.dataset.verdict) return;
      clearReceipt();
      showStatus("Run the check to refresh the result and enable the download.");
    };
    example.addEventListener("change", () => {
      setExample();
      check();
    });
    profile.addEventListener("change", check);
    target.addEventListener("change", check);
    source.addEventListener("input", invalidate);
    source.addEventListener("keydown", (event) => {
      if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
        event.preventDefault();
        check();
      }
    });
    run.addEventListener("click", check);
    download.addEventListener("click", () => {
      downloadUrl ??= URL.createObjectURL(new Blob([receiptText.textContent], { type: "application/json" }));
      const link = document.createElement("a");
      link.href = downloadUrl;
      link.download = "cssassay-receipt.json";
      link.click();
    });
    for (const control of [run, example, profile, target]) control.disabled = false;
    source.readOnly = false;
    check();
  } catch {
    showStatus("! ToolFailure · The WebAssembly checker could not load. Reload the page to retry.", "ToolFailure");
  }
}

void start();

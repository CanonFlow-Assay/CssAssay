# WP0 baseline and replay

## Frozen observation

The untouched CssAssay commit was `218cb01894c4d030db3bee431dfa32ee8bd6a9ee`,
tree `9f4786df7527e365106805b62136bf3d6d52f423`. The owner's raw preflight
is in the local directory `artifacts/wp0-preflight-218cb01`.
Keep that directory separate from candidate runs.

On Linux x86-64 with rustc and Cargo 1.98.1, formatting, strict workspace
Clippy on all targets, workspace tests, the native build and the release
`wasm32-unknown-unknown` build exited 0. Cargo used the locked offline
dependency set. The two native CLI tests and ten core policy tests passed.
The runner reported zero failures and zero ignored tests.

CssAssay 0.1.0 used `cssassay-receipt/1`, `modern-css/1`, the modern profile
and Baseline Widely Available as of 2026-11-14. The compatibility data was
`web-features@3.49.0/cssassay-1` with SHA-256
`803bb61d6468418bcc1622f0783bad7c5fc9b3d5adfe560815edbc4709e65aed`.

| Observation | Expected outcome |
| --- | --- |
| `doctor`, `catalog --json`, `explain fallback` | Each exits 0. Readiness passes and the catalogue has 13 rules. |
| [Clean grid](../examples/wp0/clean.css) | Pass/0, three declarations, no findings or gaps |
| [Retired display](../examples/wp0/violating.css) | Fail/1, one `legacy-browser-syntax` error at line 2, column 3 |
| [Unresolved import](../examples/wp0/incomplete.css) | Inconclusive/2, one import gap at line 1, column 1 |
| `--target safari=0` | Exit 64 with a version diagnostic and no receipt |
| `playground/styles.css` | Pass/0, one source, 213 declarations, no findings or gaps |

The examples preserve the preflight fixture bytes. Receipt paths now start
with `examples/wp0/`. Compare the two clean outputs with each other and the
two violating outputs with each other. Both preflight pairs were byte-identical.
ToolFailure/3 is a separate product outcome outside these expected cases.

The preflight used RustAssay source `803e524` and the local debug executable.
`rust-assay check crates/core/src --check-deps crates/core/Cargo.toml --json`
returned Pass/0 with five scanned files, zero findings or gaps and 22 runtime
packages. This lexical check covers the core and the selected dependency
audit. The CLI filesystem boundary and Wasm adapter are outside that scan.
For a replay, identify the binary by its recorded path and hash. The current
revision of a nearby RustAssay checkout cannot establish which source built it.

## Replay the candidate

Use Bash 5, Git, jq, awk, grep, cmp, GNU coreutils and findutils. Have the
pinned Rust toolchain, rustfmt, Clippy, Wasm target and locked crates cached
locally. Supply the reviewed RustAssay executable by path or put `rust-assay`
on `PATH`. Run from the checkout root.

```sh
RUST_ASSAY_BIN=/path/to/rust-assay eng/qualify-wp0.sh
```

Each run prints a fresh directory under `artifacts/`. Inspect `commands.tsv`,
the raw streams in `logs/` and the source and executable hashes. The script
stops at the first mismatch and checksums partial evidence too. `checks.exit`
records the status before manifest processing. Gate exit 0 requires all
checks and successful creation and verification of `SHA256SUMS`.
From the printed directory, rerun
`sha256sum --strict --check SHA256SUMS` to check the recorded files.
Checksums establish byte integrity only.

## Separate playground evidence

The preflight `html5assay chain playground --policy cff-web-strict --format json`
returned Inconclusive/2. The raw `html5-chain.stdout.log` records two
`cantTell` findings **per inconclusive stage**. HTML5 could not classify the
CSP or fully decide the `link` content model (`index.html` lines 6 and 9).
TypeScript flagged the two `JSON.parse` boundaries (`app.js` lines 146 and
159). JavaScript and STE passed. This host-specific chain stays separate
from the portable gate. The wasm-bindgen CLI and browser replay were
unavailable. Compilation alone leaves browser behavior, accessibility and
production readiness unverified.

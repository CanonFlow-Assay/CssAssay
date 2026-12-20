# WP8 evidence register

Use this register with the [owner decision matrix](wp8-owner-decision.md).
The assessed revision is `53caa046406c9713cd6e88f69852284036604381`.
All short commit names below refer to its local Git history.
The [evidence index](wp8-evidence.json) records full identifiers and archive locations.
The [index schema](wp8-evidence.schema.json) defines its format.

## Review lineage

The table reports the final work package checks. Each Pass applies only to that package's stated checks.
Counts give commands and, where shown, tests. The last column records a separate integration observation.
Request numbers refer to local Forgejo discussions.
The public index identifies private Forgejo archives by digest. It omits their attachment addresses.

| Merge | Author | Independent review | Integration |
| --- | --- | --- | --- |
| WP0 · request 1 `b3b282c` | Codex Pass on 14 baseline commands. | Kimi Pass, 54 commands and 12 tests. Missing RustAssay stopped the gate. | Fast-forward recorded. The joint WP2 replay covers this baseline. |
| WP1 · request 2 `9ed1bfb` | Codex Pass, 86 commands and 17 tests. | Kimi Pass on the same head, including contradictory receipt controls. | Fast-forward recorded. The joint WP2 replay includes the contract checks. |
| WP2 · request 3 `0fc2f5c` | Codex Pass on staged inputs. The recorded parent is `fb5d4fb`. | Kimi requested changes, then passed 99 commands and 31 tests after both overlap repairs. | Joint WP0 through WP2 replay at `0fc2f5c` passed 99 commands and 31 tests. |
| WP3 · request 4 `0f5e9dd` | Kimi Pass, 111 commands and 35 tests. | Codex closed five findings on re-review. The 85 expected CLI outcomes matched. | Pass, 111 commands and 35 tests. |
| WP4 · request 5 `ef9edbb` | Codex Pass, 122 commands and 43 tests. | Kimi Pass on the same head, including nine counterexamples. | Pass, 122 commands and 43 tests. |
| WP5 · request 6 `0788f42` | Kimi Pass on `18ad51f`. Only two documents changed afterward. | Codex closed the inclusive limit and executable path findings. Both final gates passed. | Pass, 122 and 31 commands. The first adapter attempt lacked ShellCheck. |
| WP6 · request 7 `a474750` | Codex Pass on staged inputs. The logs identify parent `0788f42`. | Kimi Pass on the committed head, including browser checks. | Pass, 126, 31 and 43 commands. |
| WP7 · request 8 `53caa04` | Kimi Pass on two distribution runs. Ledgers and success output survive without separate author process exit files. | Codex closed the replacement input finding. The clean 193-command replay passed. | Pass on all four gates below. |

**Attribution.** WP1 originally assigned Kimi to author and Codex to review. The actual WP1 handoff and independent receipts record the reverse.
WP3 and WP7 identify Kimi as author even though their Git author fields say Codex.
The local Forgejo account submitted all eight requests. Account labels alone cannot authenticate who performed a check.
The named review records and separate replays establish the reported roles. The owner retains the attribution decision in R22.

**Historical evidence.** Use the independent and integrated runs for the exact committed heads.
The WP2 tests cover both root orders and the overlapping rejected link. The earlier failures belong to superseded heads.
The 218 entries in the WP2 integration zip include two directories and 216 files.
The WP4 discussion records a digest without an attachment link. The WP8 evidence archive includes the matching local copy under `inputs/wp4-combined.tar.gz`.
In the WP7 bundle, the ordinary manifest covers 5,409 files. The separate `BUNDLE.json` list covers 155 paths with line breaks.
The WP7 integration manifest covers 1,004 payloads. Counts from different archives describe different scopes.

## Integrated regression

The integrated WP7 archive contains the raw results under `gates/`.
Each directory has a command ledger, input hashes and a verified file manifest.
The 393 entries are commands across four ledgers. Some controls require a nonzero exit.

| Gate directory | Matched exits | Manifest entries | Observed result |
| --- | ---: | ---: | --- |
| `wp4.jiODW6j5` | 126/126 | 270 | 43 named tests, formatting, strict Clippy, native and Wasm builds, CLI controls and core RustAssay |
| `wp5.YykG8Dir` | 31/31 | 112 | 12 exact receipt pairs, one over-budget pair, eight rejected inputs and 13 catalogue entries |
| `wp6.Yte3KlJF` | 43/43 | 157 | 21 results, nine downloads and six zoom views |
| `wp7.QstlaxEV` | 193/193 | 443 | Extracted CLI, packaged browser, five browser results, one download and distribution controls |

- [WP0](wp0-baseline.md) retained the original 213-declaration stylesheet. WP6 added a separate 253-declaration result for the live file at the same path. The four extra commands explain the increase from 122 to 126.
- [WP1](wp1-receipt.md) and [WP2](wp2-scope.md) retain the receipt and traversal checks. ContractAssay returned authoritative Pass for 40/40, 20/20 and 16/16 checks. The files are `policy.json.stdout`, `scope-policy.json.stdout` and `wp3-policy.json.stdout`. Each has empty missing evidence and tool failure lists. The 40 and 20 counts belong to separate policies.
- [WP3](wp3-rules.md) covers 13 rules, admitted cases, malformed syntax and both profiles. [WP4](wp4-compatibility.md) traces 26 WebDX records and 182 thresholds to web-features 3.49.0. The default policy snapshot is 2026-11-14. The evidence covers selected syntax and fallback reasoning.

### Receipt outcomes

The WP0 through WP4 gate retains these streams under `logs/`.

| Producer verdict | Exit | Raw evidence and interpretation |
| --- | ---: | --- |
| Pass | 0 | `clean.stdout` met the selected policy. Warnings can coexist with Pass. |
| Fail | 1 | `violating.stdout` has a blocking error. An error takes priority over gaps and the receipt retains them. |
| Inconclusive | 2 | `incomplete.stdout` records missing evidence. A gap alone cannot establish compliance. |
| ToolFailure | 3 | `drift.stdout` and `malformed.stdout` record intentional embedded data faults in isolated builds. The gate required both failures. |

An invalid target returned 64 and produced no receipt. A failed command without a receipt cannot establish a producer verdict.
No final integration gate reported an unexpected tool failure.

## RustAssay

WP8 scanned the unchanged integrated Rust inputs again. The index records the four raw receipt digests.
In the WP8 archive, use `logs/rust-*.stdout` for original JSON and `analysis/*-sites.json` for source lines and hashes.
The runtime package counts are per scan. Some packages occur in more than one scan.

| Root | Files | Runtime packages | Result | Recomputed findings |
| --- | ---: | ---: | --- | --- |
| `crates/core/src` | 5 | 22 | Pass, exit 0 | Zero. The raw receipt matches the integrated gate. |
| `crates/web/src` | 1 | 26 | Pass, exit 0 | Zero in this adapter scope. |
| `crates/cli/src` | 2 | 38 | Fail, exit 1 | 15 total. Eight shell sites and seven dependency sites. One additional coverage gap. |
| `crates/core/tests` | 4 | No dependency scan | Fail, exit 1 | 37 total. One in coverage, 11 in policy and 25 in receipt tests. |

- **R01.** Five `RSA-F003` sites cover exit handling, three diagnostic writes and the filesystem import. Three `RSA-F004` sites read platform constants or the current directory.
- **R02.** Seven `RSA-F006` sites name file streams. Six occur in `anstream` 1.0.1, including two test references. One occurs in `anstyle-wincon` 3.0.12. The earlier attribution of all 15 findings to dependencies conflicts with these paths.
- **R03.** `windows-sys` 0.101.0 expands `Windows/mod.rs` at `src/lib.rs:15`. The missing evidence entry is separate from the 15 findings.
- **R04.** The test scan reports 22 `RSA-F001` unwrap or expect sites, 14 `RSA-F005` index sites and one `RSA-F004` version read. These static findings remain open despite passing tests.

The CLI and test findings and missing evidence match WP5. WP4 and WP7 have identical Rust sources, manifests and lockfile.
The applicable core Pass cannot clear the supplemental Fail results.

## Adapter results

The [WP5 runner](wp5-core-adapters.md) compared the same logical input through the CLI and Wasm in Node.
It accounted for the CLI's final newline. A 524,288-byte source passed with one verified source.
At 524,289 bytes both adapters returned Inconclusive with one gap, no source and no finding.
Only the reason in `receipts/over-budget.*.json` differs.

| Adapter | Exact reason |
| --- | --- |
| CLI | `The stylesheet exceeds the source byte budget.` |
| Wasm | `The stylesheet exceeds 524288 bytes.` |

The earlier missing generator and browser observations describe earlier runs.
WP5 exercised Node bindings. WP6 and WP7 subsequently exercised generated web bindings with a browser.

## Static checks

| Scope and receipt | Observation | Decision rows |
| --- | --- | --- |
| WP6 `reviewer/static/html-strict.stdout` | The `cff-web-strict` chain returned Inconclusive, exit 2. HTML5 and TypeScript each returned Inconclusive. JavaScript and STE each passed. No blocking, advisory or untested results occurred. | R08 to R10 |
| HTML5 stage | Two `cantTell` observations. `H5A-SAFE-006` concerns `'wasm-unsafe-eval'`. `H5A-DOC-005` concerns the stylesheet link content model. | R08, R09 |
| TypeScript stage | Two `TSA-BOUNDARY-001` observations concern `JSON.parse` in `app.js` at lines 153 and 178. Decoders check fields used by the page. | R10 |
| WP7 `reviewer/final/static/javascript-receipt.json` | Standalone JavaScriptAssay returned Inconclusive, exit 2. Seven syntax checks and five commands passed with zero findings. The scope lacks `package.json` and `package-lock.json`. | R11 |
| WP7 `reviewer/final/static/bash.stdout` | BashAssay passed four required commands. They include ShellCheck and omit shfmt. | R20 |
| WP7 `reviewer/final/static/ste-raw/` and `ste/` | STEAssay failed without the baseline. The convergence profile passed with four retained README findings. Three abbreviations and one 27-word sentence remain. | R21 |

The WP6 strict receipts apply to unchanged playground files. The chain's JavaScript stage and standalone assessment have different scopes.
The WP7 review identified an older author receipt before packaging. The sealed bundle contains a refreshed author copy identical to the reviewer's receipt.
All 18 file digests match the integrated inputs. The refreshed verdict remains Inconclusive.

## Browser and distribution

[WP6](wp6-playground.md) exercised edits, focus, keyboard controls, recovery and saved receipts.
The six light and dark views used 100, 200 and 400 percent zoom.
The separate narrow viewport exercised forced colors and reduced motion.
The packaged [WP7](wp7-distribution.md) run checked served assets and a 689-byte download.
Both runs used Chromium 151.0.7922.34 on Linux with Playwright 1.62.1.
The ten download observations match their displayed bytes. No other browser, screen reader or complete accessibility assessment follows from those results.

| Native target | Evidence |
| --- | --- |
| `x86_64-unknown-linux-gnu` | Release check, build, extraction and execution. Four CLI receipts matched. Catalogue, doctor and invalid target checks passed. |
| `aarch64-unknown-linux-gnu` | Release compilation check only. |
| `x86_64-apple-darwin`, `aarch64-apple-darwin` | Release compilation checks only. |
| `x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc` | Release compilation checks only. |

The distribution gate checks the canonical source tree and rejects Git replacement inputs.
The direct source helper alone depends on inherited Git settings. Use the complete gate.
Two author builds, one reviewer build and the integrated build produced identical CLI and playground archives on the same host.
The embedded provenance names the integrated revision and tree. The digests in the [decision matrix](wp8-owner-decision.md) identify those unsigned bytes.
The checks leave independent host reproduction, deployment, signing and notarization open.

# WP6 playground checks

## Offline replay

Use a local Linux checkout with the [WP0 tools](wp0-baseline.md#replay-the-candidate).
Cache the locked crates, Rust 1.98.1 and its `wasm32-unknown-unknown` target before replay.
Use Node 24.19.0, `wasm-bindgen` 0.2.130, ShellCheck 0.11.0 and GNU `timeout`.
Supply the installed `playwright-core` 1.62.1 directory and a Chromium executable that supports unpacked extensions in headless mode.
The author used Chrome for Testing 151.0.7922.34.
The [gate](../eng/qualify-wp6.sh) installs nothing.

Run this command from the repository root with ShellCheck on the executable search path.

```sh
NODE_BIN=/path/to/node \
WASM_BINDGEN_BIN=/path/to/wasm-bindgen \
CHROME_BIN=/path/to/chrome \
PLAYWRIGHT_CORE=/path/to/node_modules/playwright-core \
eng/qualify-wp6.sh
```

The gate builds the release Wasm module offline.
It generates `--target web --no-typescript` bindings in a fresh `artifacts/wp6.*/pkg` directory.
The [runner](../eng/wp6-browser.mjs) serves only the three playground files and two generated files on `127.0.0.1`.
It uses a temporary profile and closes the browser and server after each replay.
The test extension changes tab zoom with `chrome.tabs.setZoom`.
The playground itself needs no extension.

## Expected evidence

Exit 0 requires all replay assertions, both rejection controls and a verified evidence manifest.
Inspect `commands.tsv` for the command arguments and expected and actual exits.
Check `logs/before-hashes.stdout`, `logs/tool-hashes.stdout`, `logs/playwright-hashes.stdout` and `logs/build-hashes.stdout` for source, tool and binding identities.
The gate checks the identities again after replay.
The build and browser have separate output streams under `logs/`.

- Read `logs/replay.stdout` as newline-delimited JSON. It records requests, focus, selection, contrast samples and viewport measurements.
- Inspect `browser/summary.json` for 21 results, nine downloads, six zoom measurements and the narrow layout.
- Compare each `browser/*.download.json` with its corresponding displayed `.json` file. A final newline also counts as a difference.
- Inspect the source files and screenshots under `browser/`.
- Check `logs/stale.stderr` and `logs/corrupt.stderr`. Each control requires exit 1 and its specific assertion message.
- Run `sha256sum --strict --check SHA256SUMS` in the printed directory.

The initial page checks the modern grid. The replay covers all five examples, both profiles and all five target choices.
Editing clears diagnostics, scope, receipt and download access.
Run check evaluates the edited CSS. The line button selects the full diagnostic line after a Unicode character.
Ctrl+Enter checks the repair without inserting a newline.
An invalid profile exercises the real Wasm exception. Selecting a valid profile restores the receipt.
The runner also tests the decoders against changed findings and duplicate catalogue entries.
One separate control changes the editor without firing an input event. The other adds a newline to a saved download.

## P2 web checks

The transcript retains the seven original decoder checks. Read the eleven additional results in `boundaryChecks`.
They cover valid output, malformed JSON, missing fields, unknown rules, conflicting paths and contradictory verdicts.
The ToolFailure control uses a synthetic receipt. The valid Pass, Fail and oversized input cases use the actual engine.
The decoders reject malformed JSON and require each diagnostic to name `playground.css`.
They check the presentation fields. Complete schema validation remains a separate check.

In a separate tab, the runner changes the generated binding in memory for one test.
The first call returns the real result. The second call returns malformed JSON.
Check `invalidReceipt` and `invalid` for ToolFailure, an empty display and a disabled download.

Read `localDelivery` for the observed local response. The server sends no CSP header.
Chromium loads the stylesheet from the document head with status 200 and type `text/css`.
The runner checks the loaded rules and the exact policy in the document.
In a separate tab, `blockedConnection` records rejection of a data URL and the enforced `connect-src` violation.
Deployment headers and complete link conformance remain open.

## Presentation and limits

The playground follows CanonFlow design 0.1.0, Blue, revision `3b1c3d10363a46cbb3c717f3bf798c4f608d1631`.
It follows system light and dark preferences and pairs each status color with its background.
It uses Inter and IBM Plex Mono when available, with system font fallbacks.
The editor and receipt keep a dark code surface in both themes.
The summary keeps the producer verdict beside source size, ruleset and unresolved evidence.

At 100, 200 and 400 percent zoom, expect widths of 1280, 640 and 320 CSS pixels.
The runner checks browser zoom, pixel ratio, layout columns and horizontal overflow with the receipt open.
It exercises the skip link, focus outlines, form controls, finding navigation, disclosure and download.
A separate 375 by 812 viewport exercises forced colors and reduced motion.
These checks cover one Linux browser. They cannot establish screen reader usability or full WCAG conformance.

## Separate static checks

Run the following checks with pinned Node on the executable search path.

```sh
node /path/to/HTML5Assay/dist/src/cli/index.js chain playground --policy cff-web-strict --format json
node /path/to/JavaScriptAssay/src/cli.js verify .
PYTHONPATH=/path/to/BashAssay/src python3 -m bash_assay verify --policy eng/wp6-bash-assay.json
```

The strict chain returns Inconclusive/2. HTML5 and TypeScript each report two `cantTell` observations.
The JavaScript and STE stages pass. The chain reports no `untested` observations.

- `H5A-SAFE-006` cannot classify `'wasm-unsafe-eval'`. The policy permits local Wasm compilation and keeps the default deny rule.
- `H5A-DOC-005` lacks an exact content model for `link`. The stylesheet link remains in the document head.
- `TSA-BOUNDARY-001` identifies both `JSON.parse` calls by pattern. Runtime decoders check the catalogue and receipt fields that the page uses.

The replay checks the policy text, local resource loads and rendered results. It does not assess deployment headers.
Standalone JavaScriptAssay returns Inconclusive/2 for the missing `package.json` and `package-lock.json`.
The pinned verifier binds both files automatically. The playground uses generated bindings without npm packaging.
Retain the syntax and command results separately. Dependency completeness needs a supported assessment for this packaging model.
BashAssay checks both changed gates. Keep static receipts separate from compilation and browser results.

## Retained checks

Run the [WP4 replay](wp4-compatibility.md#replay) with the pinned WebDX archive.
The gate reads the original stylesheet from local Git blob `0ad221a5af2d6343c6d766698239a53f92b59f96`.
Use a checkout with that object. A missing object stops the gate.
The original 213-declaration receipt retains its exact digest.
The live 253-declaration stylesheet has a separate exact digest and the same logical path.
Run the [WP5 gate](wp5-core-adapters.md#replay) separately for native and Node adapter parity.

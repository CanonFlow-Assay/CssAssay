# WP5 core and adapter checks

## Observed contract

The [WP5 runner](../eng/wp5-core-adapters.mjs) invokes the release native CLI and
`cssassay-web` through fresh `wasm-bindgen` 0.2.130 Node bindings. It uses no
npm packages or mocked Wasm module.

Both adapters use the path `playground.css` for each accepted input. The runner
requires the complete native JSON output, including its final newline, to equal
the Wasm JSON output plus a newline. This compares source bytes and hashes,
UTF-16 coordinates, finding and gap order, policy, compatibility identity,
verdict and every other receipt field. Separate assertions require each expected
verdict, native exit, source path, byte count and SHA-256 before this equality
check.

Twelve exact comparisons cover the retained WP0, WP3 and WP4 fixtures and both
policy profiles. They also cover explicit target ordering and a specimen with a
byte-order mark, emoji and CRLF. The largest admitted input has exactly 524,288
bytes. The maximum input must produce
Pass with one correct source and no findings or gaps. The clean-limit predicates
reject a shared off-by-one error even when both receipts match. The over-budget input has
524,289 bytes. Both adapters must produce Inconclusive with no sources or
findings and one gap at `playground.css` with a null location. Their existing
messages differ because the CLI rejects the file in its filesystem adapter:

- CLI: `The stylesheet exceeds the source byte budget.`
- Wasm core: `The stylesheet exceeds 524288 bytes.`

The runner checks both exact messages and requires every other receipt field
to match. Seven invalid or duplicate target cases must produce native exit 64,
no receipt, and the same diagnostic from both adapters. An invalid profile
produces native Clap exit 2 and a Wasm exception. The compact Wasm catalogue
and pretty native catalogue must contain the same 13 rules.

## Replay

Use Linux with the pinned Rust 1.98.1 toolchain and cached locked crates. Supply
Node 24.19.0, the matching `wasm-bindgen` executable, RustAssay and ShellCheck
0.11.0. No network access or installation is part of the gate.

The `NODE_BIN`, `WASM_BINDGEN_BIN` and `RUST_ASSAY_BIN` overrides accept an
executable name or path. Without an override, the gate resolves `node`,
`wasm-bindgen` or `rust-assay` from the executable search path. Bash `type -P` resolves every tool.
The gate executes and fingerprints the same resolved path, then checks those
identities again after the final source comparison. Missing tools stop the gate.

```sh
NODE_BIN=/path/to/node \
WASM_BINDGEN_BIN=/path/to/wasm-bindgen \
RUST_ASSAY_BIN=/path/to/rust-assay \
eng/qualify-wp5.sh
```

The [gate](../eng/qualify-wp5.sh) builds the release CLI and release
`wasm32-unknown-unknown` module with Cargo offline and locked. It generates
`--target nodejs --no-typescript` bindings in a fresh ignored evidence
directory. It requires the runtime summary and raw receipts, then reruns the
runner with `CSSASSAY_WP5_FAILURE_CONTROL=1`. That control changes one source
hash before comparison. The gate requires exit 1 and the mismatch diagnostic.
Missing executables, bindings, runtime output or a valid summary stop the gate
with a nonzero status.

The gate prints a directory under `artifacts/wp5.*`. `commands.tsv` records the
actual argument vectors and expected and observed exits. `wp5-summary.json`
records input, executable, binding, Wasm and receipt hashes. `inputs/` and
`receipts/` retain the compared bytes. `logs/` retains build, tool, runtime,
RustAssay and failure-control streams. Verify all retained files:

```sh
cd /path/to/printed/wp5-evidence
sha256sum --strict --check SHA256SUMS
```

Run the retained portable regression gate independently, supplying the pinned
WebDX archive for its source trace:

```sh
WEB_FEATURES_TGZ=/path/to/web-features-3.49.0.tgz \
RUST_ASSAY_BIN=/path/to/rust-assay eng/qualify-wp0.sh
```

The WP0 through WP4 gate keeps its 43 named tests and existing command contract. The
WP5 gate separately reruns RustAssay on `crates/core/src` with the runtime
dependency audit from `crates/core/Cargo.toml`.

Run the shell and JavaScript source checks with their local producers:

```sh
PYTHONPATH=/path/to/BashAssay/src python3 -m bash_assay verify \
  --policy eng/wp5-bash-assay.json
node /path/to/JavaScriptAssay/src/cli.js verify eng
```

BashAssay must return Pass/0 with Bash syntax, ShellCheck and Node syntax
commands. JavaScriptAssay returns Inconclusive/2 because this non-npm checkout
has no `package.json` or `package-lock.json`. Its pure helper and adapter have
no static findings, and its Node syntax command passes. Adding package manifests
or dependencies is outside WP5. The raw receipts for the candidate are under
`artifacts/wp5-assays/`.

## Limits

The evidence covers one Linux host, Node execution, single-source in-memory
checks and the generated Node bindings. It does not execute a browser, establish
browser rendering or accessibility, or test another operating system. Native
multi-file discovery, invalid UTF-8, links, traversal and total-scope budgets
remain native adapter behavior covered by WP2. JavaScript callers supply
well-formed Unicode strings and their own source-scope policy. The binding
encodes those strings as UTF-8 for Wasm. The two source budget diagnostics
above remain intentionally visible in the evidence.

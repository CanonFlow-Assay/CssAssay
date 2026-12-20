# WP7 distribution checks

## Local packages

The [WP7 gate](../eng/qualify-wp7.sh) builds the native CLI and WebAssembly module with the locked offline dependency set. It creates two archives in the printed evidence directory:

- `cssassay-cli-<host>.tar.gz` contains `bin/cssassay`, the Apache-2.0 license, `PROVENANCE.json` and `SHA256SUMS`.
- `cssassay-playground.tar.gz` contains the three playground files, fresh `wasm-bindgen` web bindings, the license, `PROVENANCE.json` and `SHA256SUMS`.

The provenance records product version 0.1.0, the source commit and tree, target, Rust version, compatibility identity and compatibility hash. The playground provenance also records `wasm-bindgen` 0.2.130. The extracted checks require one JSON record and validate every field against independently observed build inputs. They also compare the native ELF identity with the compiler host and require a valid Wasm module. A wrong-target package with consistent checksums must fail the provenance check.

The archives are local test artifacts. The gate does not sign, upload, release or install them.

Before a binary release, record the distribution channel, authorized signer and trusted verification method.
Verify signatures against the approved artifact digests. Local checksums alone cannot identify the publisher.
For macOS, retain the signed package, notarization result and installation checks on each target architecture.
The local gate provides none of that platform evidence.

The build uses a fresh target directory outside the checkout. `RUSTUP_TOOLCHAIN=1.98.1`, the absolute `RUSTC` path and disabled rustup automatic installation and self-update prevent a dependency build script from selecting another toolchain. Inspect `logs/compiler-selection.stdout`, `logs/tool-hashes.stdout` and `logs/build-hashes.stdout` for these identities.

The gate then extracts both archives into a temporary path containing spaces. The archive validator preserves significant filename whitespace and requires exact unique relative members. It permits only directories and regular files. It rejects links, special files, duplicate names, unsafe paths, missing files and extra files. The whole extraction directory must contain exactly the two expected roots. The extracted-package validator repeats these checks and verifies every manifest entry. Payload files must have one directory entry and remain under the package root without following links. The standalone browser runner invokes this same full package validator.

## External replay

Use Linux, Bash 5, GNU tar and coreutils, Node 24.19.0, `wasm-bindgen` 0.2.130, ShellCheck 0.11.0, `playwright-core` 1.62.1 and a Chromium executable. Cache Rust 1.98.1, the listed native targets, the Wasm target and locked crates before replay. The gate installs nothing.

```sh
NODE_BIN=/path/to/node \
WASM_BINDGEN_BIN=/path/to/wasm-bindgen \
CHROME_BIN=/path/to/chrome \
PLAYWRIGHT_CORE=/path/to/node_modules/playwright-core \
eng/qualify-wp7.sh
```

The gate requires a clean Git checkout before it builds. It rejects tracked, staged and untracked input changes and records every tracked file, including the license and workflow. The gate also compares every working file and owner execute mode directly with its canonical Git blob. It disables replacement and lazy-fetch lookups and rejects active replacement refs. A local replacement ref must stop before the build. This byte check does not rely on index flags or content filters. A modified file marked `assume-unchanged` must stop at this check.

The gate compares both extracted licenses and all three extracted playground assets with Git blobs from the declared commit. A modified or empty staged asset must fail these comparisons. A disposable dirty clone must stop before the build.

The gate resolves the checkout and temporary roots before building. The gate reads canonical checkout and temporary roots with NUL termination before building. It rejects newline and carriage-return characters in logical or canonical paths. It rejects equal, nested and link-resolved containment between the canonical roots. A nested replay with `TMPDIR` inside the checkout must stop at this check. The gate removes the temporary build and extraction directories on exit. The evidence directory retains the archives, raw streams and replay outputs.

The packaged CLI runs with a minimal environment, without Cargo or a source checkout. Four receipt pairs compare its output with the just-built reference CLI:

- WP0 clean CSS: exit 0 and a byte-identical Pass receipt.
- WP0 retired syntax: exit 1 and a byte-identical Fail receipt.
- WP0 unresolved import: exit 2 and a byte-identical Inconclusive receipt.
- WP4 compatibility with Safari 15.4: exit 1 and a byte-identical Fail receipt.

The catalogue must also match byte for byte. The packaged `doctor` command must pass. An invalid target must return 64 without a receipt.

The [playground runner](../eng/wp7-distribution.mjs) serves only five files from the extracted archive. It checks each served file against the extracted package manifest. A real Chromium session covers initial load, the legacy example and editing invalidation. It then exercises Run check, Ctrl+Enter and a repaired custom input. The five results must have the expected verdicts and source identities. The downloaded JSON must equal the displayed receipt exactly.

A control appends a newline to the saved download and requires the runner to reject it. Another control replaces the extracted CLI after the valid comparisons and requires its package checksum to fail. A linked playground must fail both the package validator and the standalone browser runner. These controls do not modify the archives or the source checkout.

## Expected evidence

The complete gate has 198 commands. Inspect `commands.tsv` for every expected and observed exit. The `browser/summary.json` file records five results, one download and five served asset hashes. Compare `browser/repaired.download.json` with `browser/repaired.json`.

Five P5 commands test the source helper directly in a disposable clone with a replacement for the license blob.
The helper reads the canonical tree and blobs for a full commit identifier, even outside the gate.
It accepts the original license and rejects an empty copy hidden with `assume-unchanged`.
Use the complete gate for checkout cleanliness, rejection of replacement refs and distribution checks.

Verify the evidence manifest from the printed directory:

```sh
sha256sum --strict --check SHA256SUMS
```

The gate uses deterministic tar ordering and metadata for a fixed payload. Identical archive bytes across repeated runs establish reproducibility only for the observed source, toolchain and host. They do not establish reproducible builds on other systems.

## Platform coverage

The gate runs `cargo check --release` for every installed native target. The author host provides these six lanes:

- `x86_64-unknown-linux-gnu`
- `aarch64-unknown-linux-gnu`
- `x86_64-apple-darwin`
- `aarch64-apple-darwin`
- `x86_64-pc-windows-msvc`
- `aarch64-pc-windows-msvc`

The gate builds, packages and executes only `x86_64-unknown-linux-gnu`. The other lanes establish offline compilation checks only. They do not establish linking, executable behavior, installer behavior or platform support. The playground replay covers one Linux Chromium installation. The replay does not execute a macOS or Windows browser.

## Separate checks and retained gates

Run JavaScriptAssay on the repository policy. Run BashAssay with `eng/wp7-bash-assay.json`. JavaScriptAssay remains Inconclusive for the non-npm checkout even when its syntax commands and source checks pass. Run STEAssay on the changed documentation with the project vocabulary and glossary. WP7 does not change HTML, CSS or Rust source. It therefore does not alter the WP6 strict-chain or Rust source findings.

Run the retained gates separately:

```sh
WEB_FEATURES_TGZ=/path/to/web-features-3.49.0.tgz \
RUST_ASSAY_BIN=/path/to/rust-assay eng/qualify-wp0.sh

RUST_ASSAY_BIN=/path/to/rust-assay eng/qualify-wp5.sh
eng/qualify-wp6.sh
```

Use the pinned tools documented by those gates. WP7 preserves the 126 retained commands, 43 tests, WP5 adapter parity and WP6 browser replay. Supplemental RustAssay findings, the strict HTML5 chain, screen-reader behavior, full WCAG conformance, shfmt and unobserved platforms remain outside this distribution Pass.

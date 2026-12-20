# CssAssay

CssAssay checks authored CSS against a versioned modern web policy. The native
Rust CLI and the [browser playground](https://canonflow-assay.github.io/CssAssay/)
use the same rule engine. The playground evaluates CSS locally in WebAssembly.

## Run the CLI

Build with the pinned Rust toolchain on Linux, macOS, or Windows.

```sh
cargo build --release --locked
cargo run --locked -- doctor
cargo run --locked -- check site/styles --json
cargo run --locked -- check site/styles --profile audit
cargo run --locked -- check site/styles --target safari=15.4 --target firefox=115
cargo run --locked -- catalog
cargo run --locked -- explain fallback
```

`check` accepts CSS files and directories. It reads UTF-8 CSS from the declared
scope. Supply the original paths instead of symbolic links.
See [native source scope](docs/wp2-scope.md) for limits and missing evidence.
The default browser target is Baseline Widely Available on 2026-11-14.
Explicit targets replace that snapshot for the check. Use `chrome`,
`chrome_android`, `edge`, `firefox`, `firefox_android`, `safari`, or `safari_ios`.

## Policy

| Default in modern mode | Checks |
| --- | --- |
| Error | Named Internet Explorer hacks, structural parse errors, empty standard declarations, selected invalid display values and invalid import placement. Tracked features below the target also trigger errors without a recognized fallback. |
| Missing evidence | Scope gaps, unresolved imports, missing browser data and guarded enhancements where the checker cannot establish a supported base declaration. |
| Warning | Layout checks cover physical spacing edges, floated percentage-width columns, fixed boxes with clipping and content-box sizing with padding. Other checks cover full viewport height, viewport-only font sizes, visual reordering and adjacent shorthand resets. |

In audit mode, retired syntax and browser target errors become migration
warnings. Structural errors and missing evidence still affect the verdict.
Valid uses of floats and interoperable prefixes remain available.

The selected compatibility entries come from [WebDX web-features 3.49.0](https://www.npmjs.com/package/web-features/v/3.49.0).
The [policy data](crates/core/data/browser-support.json) names the source feature
and compatibility key. The receipt records the policy data hash and target.
The [compatibility trace](docs/wp4-compatibility.md) checks 26 records against
the pinned archive and exercises all 182 browser thresholds.

## Evidence and limits

| Exit | Meaning |
| --- | --- |
| 0 | Pass. The checker observed the supplied scope and found no errors under the selected rules. |
| 1 | Fail. The checker found a blocking violation. |
| 2 | Inconclusive. Evidence required by the policy is missing. |
| 3 | ToolFailure. The checker could not produce a trustworthy result. |

A receipt keeps missing evidence alongside errors. It records the source paths
and byte hashes, the producer and ruleset versions, and each finding's rule and
location. Lines and columns are one-based. Columns count UTF-16 code units.
See the [receipt contract](docs/wp1-receipt.md) for ordering, target versions
and the [JSON Schema](docs/cssassay-receipt-v1.schema.json).

The fallback rule checks the strongest earlier declaration for the same property.
The base must have the same priority and a recognized value that the target supports.
For an exact positive `@supports` test, the checker considers earlier rules
with the same selector at the same level.
Check bundled CSS to include the full input when the source uses
`@import`. Browser tests establish actual layout, focus, and accessibility.
The compatibility catalogue covers the listed syntax forms and the given CSS
scope. After the build, check the styles your framework generated.

## Build the playground locally

Install the Wasm target and the matching bindings generator. Run these commands
from the checkout with a shell such as Bash.

```sh
rustup target add wasm32-unknown-unknown --toolchain 1.98.1
cargo install wasm-bindgen-cli --version 0.2.130 --locked
cargo build --locked --release -p cssassay-web --target wasm32-unknown-unknown
mkdir -p dist
cp playground/index.html playground/styles.css playground/app.js dist/
wasm-bindgen --target web --no-typescript --out-dir dist/pkg target/wasm32-unknown-unknown/release/cssassay_web.wasm
python3 -m http.server --bind 127.0.0.1 --directory dist 4173
```

Open [the local playground](http://127.0.0.1:4173/). Try the legacy columns and
supported and missing fallback examples. Edit the CSS and download the JSON
receipt to inspect the evidence.

## Verify a change

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
rust-assay check crates/core/src --check-deps crates/core/Cargo.toml --json
```

RustAssay covers the pure rules, parser adapter, and receipt reducer in
`crates/core`. The CLI owns filesystem access and the playground adapter
owns the browser boundary. The [Pages workflow](.github/workflows/pages.yml)
builds the site from source and runs the native tests on Windows, macOS, and
Linux on x86-64 and 64-bit Arm.

The [WP4 replay](docs/wp4-compatibility.md#replay) includes the WP3 rules,
WP2 source scope, WP1 receipt contract and WP0 baseline. The
[WP5 core and adapter gate](docs/wp5-core-adapters.md) compares the release CLI
with actual Wasm execution through generated Node bindings. The
[WP6 playground gate](docs/wp6-playground.md) replays the real page in Chromium.
The [WP7 distribution gate](docs/wp7-distribution.md) extracts and exercises local
CLI and playground archives outside the checkout.
See the [platform observations](docs/p4-platforms.md) for tested browsers and limitations.
The [owner decision matrix](docs/wp8-owner-decision.md) records the original risks.
Source publication does not approve production use or a binary release.
The [production uplift handoff](docs/production-uplift.md) assigns independent review and integration.

Licensed under Apache-2.0.

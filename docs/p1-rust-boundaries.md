# P1 RustAssay findings and CLI errors

The [WP8 owner matrix](wp8-owner-decision.md#source-and-receipt-limits) records the original observations at `53caa04`.
Replaying all four scans at `c7b894b` reproduced the counts below. Both supplemental scans still fail. The owner retains all four decisions.

| Scope | WP8 findings | P1 findings | P1 verdict and exit |
| --- | --- | --- | --- |
| Core and 22 runtime packages | 0 | 0 | Pass, exit 0. |
| Web adapter and 26 runtime packages | 0 | 0 | Pass, exit 0. |
| CLI and 38 runtime packages | 15 | 12 | Fail, 1. One include gap remains. |
| Four core test files | 37 | 1 | Fail, 1 |

## R01 · CLI effects

The original CLI had eight findings in its own source. Three diagnostic writes could panic when the error stream failed.
The regression closes the read end of a pipe before starting the CLI. The original invalid target case exited 101.
The CLI now tolerates failed diagnostic writes. A rejected target policy or unknown rule still exits 64 without a receipt.
If the output write or flush fails, the CLI exits 3 even when the diagnostic also fails.
The new write still performs an effect. RustAssay no longer flags the three macros.

The five remaining source findings belong to the CLI boundary.
In `main.rs`, `ExitCode` communicates the result. Two target constants identify the operating system and architecture for `doctor`.
In `scope.rs`, the filesystem import supports inspection, traversal and bounded reads. Failed reads produce gaps.
The working directory provides relative labels. If its canonical path is unavailable, the CLI uses the supplied or resolved path.
These checks assume stable input paths. They leave concurrent replacement open.

## R02 · Seven dependency references

The default color feature of `clap` 4.6.10 brings in `anstream` 1.0.1 through `clap_builder`.
In `src/output/fmt.rs`, the formatter passes locked standard streams to `AutoStream`.
In `anstream`, lines 31, 119, 241 and 282 of `src/stream.rs` implement stream traits for files.
Lines 313 and 314 are test assertions. The seventh reference is the file writer in `anstyle-wincon` 3.0.12 at `src/stream.rs` line 67.
That implementation forwards writes to a supplied file. The inspected formatter path supplies no file.
This source trace leaves other callers and runtime reachability unverified.

## R03 · Windows include

Both Windows target checks selected eight source files from `windows-sys` 0.101.0.
The crate archive matches the lockfile. The eight files in the compiler dependency records match the archived bytes.
The included `src/Windows/mod.rs` has SHA-256 digest `dc6dc2370aff279ba02c6ea4a33fd9c4af0e0b6b05b68f923702461486840888`.
The selected modules expose Win32 foundation and console bindings. The color dependencies query and set console modes and text attributes.
RustAssay separately scanned the five selected files under `src/Windows` and returned Pass.
The CLI dependency scan still reports the unsupported include. Neither Windows target ran natively.

## R04 · Core test findings

The original test scan found 22 calls to `unwrap` or `expect`, 14 indices and one version check.
Test setup and serialization now propagate errors. Slice patterns check cardinality, and the target permutation uses array reversal.
The receipt test still compares the producer version with the package version from Cargo at compile time.
Retain this independent assertion and its `RSA-F004` finding. The test also checks the literal version in the complete expected receipt.

## Replay

Run the [full regression gate](wp4-compatibility.md#replay) with the upstream archive. Expect all 43 previous tests and the new pipe regression.
Run each supplemental check separately from the checkout root. Retain the raw output and exit of each invocation.

```sh
cargo test --locked --offline -p cssassay --test native cli_broken_diagnostic_pipe_preserves_the_exit_code -- --exact
rust-assay check crates/core/src --check-deps crates/core/Cargo.toml --json
rust-assay check crates/web/src --check-deps crates/web/Cargo.toml --json
rust-assay check crates/cli/src --check-deps crates/cli/Cargo.toml --json
rust-assay check crates/core/tests --json
cargo tree --offline --locked -p cssassay -e features -i anstream
cargo tree --offline --locked -p cssassay --target x86_64-pc-windows-msvc -e features -i windows-sys
cargo check --offline --locked -p cssassay --target x86_64-pc-windows-msvc --tests
cargo check --offline --locked -p cssassay --target aarch64-pc-windows-msvc --tests
```

For each Windows target, read the `windows_sys-*.d` file in the target's `debug/deps` directory.
Compare the selected files with the verified crate archive. Copy only those files into an empty tree with their relative paths intact.
From its `src` directory, run `rust-assay check Windows --json`. Keep this limited scan separate from the CLI result.

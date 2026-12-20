#!/usr/bin/env bash
# Build and compare the native CLI and actual WebAssembly adapter with Node.
set -euo pipefail
unset CDPATH
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
export LC_ALL=C CARGO_NET_OFFLINE=true CARGO_TERM_COLOR=never RUSTUP_AUTO_INSTALL=0
export CARGO_TARGET_DIR="$PWD/target"
mkdir -p artifacts
out=$(mktemp -d artifacts/wp5.XXXXXXXX)
logs=$out/logs
mkdir "$logs"

finish() {
    local status=$?
    trap - EXIT
    printf '%s\n' "$status" >"$out/checks.exit" || status=1
    if ! (
        cd -- "$out" &&
            find . -type f ! -path ./SHA256SUMS -print0 |
                sort -z | xargs -0 -r sha256sum -- >SHA256SUMS &&
            test -s SHA256SUMS &&
            sha256sum --strict --quiet --check SHA256SUMS
    ); then
        printf 'WP5 evidence manifest creation or verification failed in %s\n' "$out" >&2
        exit 1
    fi
    if ((status == 0)); then
        printf 'WP5 checks passed and evidence manifest verified in %s\n' "$out"
    else
        printf 'WP5 stopped with exit %d. Evidence retained in %s\n' "$status" "$out" >&2
    fi
    exit "$status"
}
trap finish EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'exit 129' HUP
printf 'WP5 evidence directory %s\n' "$out"
printf 'step\texpected_exit\tactual_exit\tcommand\n' >"$out/commands.tsv"
declare -p PWD BASH_VERSION LC_ALL CARGO_TARGET_DIR CARGO_NET_OFFLINE CARGO_TERM_COLOR RUSTUP_AUTO_INSTALL >"$out/environment"

run() {
    local name=$1 expected=$2 actual=0 command
    shift 2
    printf -v command '%q ' "$@"
    "$@" >"$logs/$name.stdout" 2>"$logs/$name.stderr" || actual=$?
    printf '%s\t%s\t%s\t%s\n' "$name" "$expected" "$actual" "$command" >>"$out/commands.tsv"
    if ((actual != expected)); then
        printf '%s expected exit %d, got %d. See %s/%s.*\n' "$name" "$expected" "$actual" "$logs" "$name" >&2
        exit 1
    fi
}

snapshot() {
    run "$1-revision" 0 git show -s --format='%H %T' HEAD
    run "$1-files" 0 git ls-files -z --cached --others --exclude-standard -- \
        .gitattributes Cargo.toml Cargo.lock rust-toolchain.toml crates playground README.md docs eng examples
    run "$1-hashes" 0 xargs -0 -r -a "$logs/$1-files.stdout" sha256sum --
}

snapshot before
run status 0 git status --short --branch --untracked-files=all
run node-path 0 type -P -- "${NODE_BIN:-node}"
node=$(<"$logs/node-path.stdout")
run wasm-bindgen-path 0 type -P -- "${WASM_BINDGEN_BIN:-wasm-bindgen}"
wasm_bindgen=$(<"$logs/wasm-bindgen-path.stdout")
run rust-assay-path 0 type -P -- "${RUST_ASSAY_BIN:-rust-assay}"
rust_assay=$(<"$logs/rust-assay-path.stdout")
run node-version 0 "$node" --version
run node-pin 0 grep -Fx 'v24.19.0' "$logs/node-version.stdout"
run wasm-bindgen-version 0 "$wasm_bindgen" --version
run wasm-bindgen-pin 0 grep -Fx 'wasm-bindgen 0.2.130' "$logs/wasm-bindgen-version.stdout"
run shellcheck 0 shellcheck eng/qualify-wp5.sh
run bash-syntax 0 bash -n eng/qualify-wp5.sh
run tool-hashes 0 sha256sum -- "$node" "$wasm_bindgen" "$rust_assay"
run native-build 0 cargo build --release --locked --offline -p cssassay
run wasm-build 0 cargo build --release --locked --offline -p cssassay-web --target wasm32-unknown-unknown
run bindings-directory 0 mkdir "$out/pkg"
run bindings 0 "$wasm_bindgen" --target nodejs --no-typescript --out-dir "$out/pkg" \
    target/wasm32-unknown-unknown/release/cssassay_web.wasm
run build-hashes 0 sha256sum -- target/release/cssassay \
    target/wasm32-unknown-unknown/release/cssassay_web.wasm "$out/pkg/cssassay_web.js" "$out/pkg/cssassay_web_bg.wasm"

runner=("$node" eng/wp5-core-adapters.mjs --cli target/release/cssassay \
    --bindings "$out/pkg/cssassay_web.js" --evidence "$out")
run wp5-runtime 0 "${runner[@]}"
run wp5-evidence 0 jq -e '
    .schemaVersion == "cssassay-wp5-evidence/1" and .status == "Pass"
    and .exactReceiptCases == 12 and .boundaryCases == 1 and .rejectedInputs == 8
    and .catalogRules == 13 and (.results | length == 13)
    and all(.results[];
        (.inputSha256 | test("^[0-9a-f]{64}$"))
        and (if .comparison == "exact-receipt-bytes" then .nativeReceiptSha256 == .wasmReceiptSha256
            else .nativeReceiptSha256 != .wasmReceiptSha256 end)
        and .nativeExit == ({Pass:0,Fail:1,Inconclusive:2,ToolFailure:3}[.verdict]))
    and (.rejections | length == 8)
' "$out/wp5-summary.json"
control_runner=("$node" eng/wp5-core-adapters.mjs --cli target/release/cssassay \
    --bindings "$out/pkg/cssassay_web.js" --evidence "$out/failure-control")
run wp5-failure-control 1 env CSSASSAY_WP5_FAILURE_CONTROL=1 "${control_runner[@]}"
run wp5-failure-control-check 0 grep -F 'WP5 receipt mismatch: clean' "$logs/wp5-failure-control.stderr"
run rust-assay-core 0 "$rust_assay" check crates/core/src \
    --check-deps crates/core/Cargo.toml --json
run rust-assay-receipt 0 jq -e '
    .schemaVersion == "rust-assay/v0.1" and .root == "crates/core/src"
    and .scannedFiles == 5 and .verdict == "Pass" and .findings == []
    and (has("missingEvidence") == false or .missingEvidence == [])
    and .dependencyAudit.manifest == "crates/core/Cargo.toml"
    and (.dependencyAudit.packages | length == 22)
' "$logs/rust-assay-core.stdout"
snapshot after
run same-revision 0 cmp "$logs/before-revision.stdout" "$logs/after-revision.stdout"
run same-inputs 0 cmp "$logs/before-hashes.stdout" "$logs/after-hashes.stdout"
run tool-hashes-unchanged 0 sha256sum --strict --check "$logs/tool-hashes.stdout"

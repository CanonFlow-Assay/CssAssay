#!/usr/bin/env bash
# Qualify fresh web bindings and the actual playground in Chromium over loopback.
set -euo pipefail
unset CDPATH
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
export LC_ALL=C CARGO_NET_OFFLINE=true CARGO_TERM_COLOR=never RUSTUP_AUTO_INSTALL=0
export CARGO_TARGET_DIR="$PWD/target"
mkdir -p artifacts
out=$(mktemp -d artifacts/wp6.XXXXXXXX)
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
        printf 'WP6 evidence manifest creation or verification failed in %s\n' "$out" >&2
        exit 1
    fi
    if ((status == 0)); then
        printf 'WP6 checks passed and evidence manifest verified in %s\n' "$out"
    else
        printf 'WP6 stopped with exit %d. Evidence retained in %s\n' "$status" "$out" >&2
    fi
    exit "$status"
}
trap finish EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'exit 129' HUP
printf 'WP6 evidence directory %s\n' "$out"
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
        .gitattributes .jsassay.json Cargo.toml Cargo.lock rust-toolchain.toml crates playground README.md docs eng examples
    run "$1-hashes" 0 xargs -0 -r -a "$logs/$1-files.stdout" sha256sum --
}

snapshot before
run status 0 git status --short --branch --untracked-files=all
run node-path 0 type -P -- "${NODE_BIN:-node}"
node=$(<"$logs/node-path.stdout")
run wasm-bindgen-path 0 type -P -- "${WASM_BINDGEN_BIN:-wasm-bindgen}"
wasm_bindgen=$(<"$logs/wasm-bindgen-path.stdout")
run chrome-path 0 type -P -- "${CHROME_BIN:-chrome}"
chrome=$(<"$logs/chrome-path.stdout")
run playwright-path 0 realpath -e -- "${PLAYWRIGHT_CORE:?Set PLAYWRIGHT_CORE to the installed playwright-core directory}"
automation=$(<"$logs/playwright-path.stdout")
run playwright-package 0 jq -e '.name == "playwright-core" and .version == "1.62.1"' "$automation/package.json"
run playwright-files 0 find "$automation" -type f -print0
run playwright-hashes 0 xargs -0 -r -a "$logs/playwright-files.stdout" sha256sum --
run rustc-path 0 rustup which rustc
run cargo-path 0 rustup which cargo
rustc=$(<"$logs/rustc-path.stdout")
cargo=$(<"$logs/cargo-path.stdout")
module=target/wasm32-unknown-unknown/release/cssassay_web.wasm
run tool-hashes 0 sha256sum -- "$node" "$wasm_bindgen" "$chrome" "$rustc" "$cargo"
run rustc 0 "$rustc" -Vv
run cargo 0 "$cargo" -Vv
run rustc-pin 0 grep -E '^rustc 1\.98\.1 ' "$logs/rustc.stdout"
run cargo-pin 0 grep -E '^cargo 1\.98\.1 ' "$logs/cargo.stdout"
run node-version 0 "$node" --version
run node-pin 0 grep -Fx 'v24.19.0' "$logs/node-version.stdout"
run chrome-version 0 "$chrome" --version
run wasm-bindgen-version 0 "$wasm_bindgen" --version
run wasm-bindgen-pin 0 grep -Fx 'wasm-bindgen 0.2.130' "$logs/wasm-bindgen-version.stdout"
run shellcheck 0 shellcheck eng/qualify-wp6.sh
run bash-syntax 0 bash -n eng/qualify-wp6.sh
run browser-syntax 0 "$node" --check eng/wp6-browser.mjs
run page-syntax 0 "$node" --check playground/app.js
run wasm-build 0 "$cargo" build --release --locked --offline -p cssassay-web --target wasm32-unknown-unknown
run bindings 0 "$wasm_bindgen" --target web --no-typescript --out-dir "$out/pkg" "$module"
run build-hashes 0 sha256sum -- "$module" "$out/pkg/cssassay_web.js" "$out/pkg/cssassay_web_bg.wasm"

runner=(timeout --kill-after=10s 90s "$node" eng/wp6-browser.mjs "$out" "$chrome" "$automation")
run replay 0 "${runner[@]}"
run summary 0 jq -e '
    .schemaVersion == "cssassay-wp6/1" and .status == "Pass"
    and .browser.platform == "linux" and .browser.playwright == "1.62.1"
    and (.browser.version | test("^[0-9]+[.]"))
    and (.results | map(.name) | unique | length == 21)
    and ([.results[].example] | unique == ["custom","fallback","guard","invalid","legacy","modern"])
    and (.downloads | map(.name) | unique | length == 9)
    and all(.downloads[]; .shown == .saved and (.saved | test("^[0-9a-f]{64}$")) and .bytes > 0)
    and (.views | length == 6)
    and ([.views[] | select(.theme == "light") | .width] == [1280,640,320])
    and ([.views[] | select(.theme == "dark") | .width] == [1280,640,320])
    and .narrow.stacked and .narrow.forcedColors
' "$out/browser/summary.json"
run transcript 0 jq -se '
    (map(select(.event == "edited")) | length == 2)
    and any(.[]; .event == "bad-profile")
    and any(.[]; .event == "selection")
    and any(.[]; .event == "decoders" and (.data | length == 7 and all(.[]; . == true)))
    and any(.[]; .event == "boundaryChecks" and (.data | length == 11 and all(.[]; . == true)))
    and any(.[]; .event == "localDelivery" and .data == {header:null, sheet:true, status:200, type:"text/css"})
    and any(.[]; .event == "blockedConnection" and .data == {rejected:true, violation:["connect-src","data","enforce"]})
    and any(.[]; .event == "invalidReceipt" and .data.staleResultCleared == true)
    and .[-1] == {event:"closed", data:{listening:false, errors:[]}}
' "$logs/replay.stdout"
run stale 1 "${runner[@]}" stale-source
run stale-check 0 grep -F 'WP6 source mismatch' "$logs/stale.stderr"
run corrupt 1 "${runner[@]}" corrupt-download
run corrupt-check 0 grep -F 'WP6 download bytes differ from displayed receipt' "$logs/corrupt.stderr"
snapshot after
run same-revision 0 cmp "$logs/before-revision.stdout" "$logs/after-revision.stdout"
run same-inputs 0 cmp "$logs/before-hashes.stdout" "$logs/after-hashes.stdout"
run unchanged 0 sha256sum --strict --check "$logs/tool-hashes.stdout" "$logs/playwright-hashes.stdout" "$logs/build-hashes.stdout"

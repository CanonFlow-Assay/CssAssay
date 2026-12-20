#!/usr/bin/env bash
# Build local CLI and playground archives, then replay both outside the checkout.
set -euo pipefail
unset CDPATH
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
supported_path() {
    [[ $1 != *$'\n'* && $1 != *$'\r'* ]]
}
if ! supported_path "$PWD" || ! supported_path "${TMPDIR:-/tmp}"; then
    printf 'WP7 checkout and temporary paths must not contain newline or carriage return characters.\n' >&2
    exit 1
fi
export LC_ALL=C CARGO_NET_OFFLINE=true CARGO_TERM_COLOR=never RUSTUP_AUTO_INSTALL=0
export RUSTUP_TOOLCHAIN=1.98.1 RUSTUP_AUTO_SELF_UPDATE=disable
export GIT_NO_REPLACE_OBJECTS=1 GIT_NO_LAZY_FETCH=1 GIT_TERMINAL_PROMPT=0
mkdir -p artifacts
out=$(mktemp -d artifacts/wp7.XXXXXXXX)
logs=$out/logs
mkdir "$logs"
external=$(mktemp -d "${TMPDIR:-/tmp}/cssassay wp7 replay.XXXXXXXX")
export CARGO_TARGET_DIR="$external/build-target"

finish() {
    local status=$?
    trap - EXIT
    rm -rf -- "$external" || status=1
    if ! (
        cd -- "$out" &&
            find . -type f ! -path ./SHA256SUMS -print0 |
                sort -z | xargs -0 -r sha256sum -- >SHA256SUMS &&
            test -s SHA256SUMS &&
            sha256sum --strict --quiet --check SHA256SUMS
    ); then
        printf 'WP7 evidence manifest creation or verification failed in %s\n' "$out" >&2
        exit 1
    fi
    if ((status == 0)); then
        printf 'WP7 checks passed and evidence manifest verified in %s\n' "$out"
    else
        printf 'WP7 stopped with exit %d. Evidence retained in %s\n' "$status" "$out" >&2
    fi
    exit "$status"
}
trap finish EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'exit 129' HUP
printf 'WP7 evidence directory %s\n' "$out"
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
    run "$1-files" 0 git ls-files -z --cached --others --exclude-standard
    run "$1-hashes" 0 xargs -0 -r -a "$logs/$1-files.stdout" sha256sum --
}

write_manifest() (
    set -euo pipefail
    cd -- "$1"
    find . -type f ! -path ./SHA256SUMS -print0 |
        sort -z | xargs -0 -r sha256sum -- >SHA256SUMS
)

append_file() {
    cat -- "$1" >>"$2"
}

newline_alias_control() (
    cd -L -- "$external/newline-alias"
    env TMPDIR="$external/newline-alias/artifacts" NODE_BIN="$node" \
        WASM_BINDGEN_BIN="$wasm_bindgen" CHROME_BIN="$chrome" PLAYWRIGHT_CORE="$automation" \
        bash eng/qualify-wp7.sh
)

paths_separate() {
    [[ ${1}/ != "${2}/"* && ${2}/ != "${1}/"* ]]
}

run checkout-root 0 realpath -e -z -- "$PWD"
IFS= read -r -d '' checkout_root <"$logs/checkout-root.stdout"
run canonical-checkout-supported 0 supported_path "$checkout_root"
run external-identity 0 realpath -e -z -- "$external"
IFS= read -r -d '' external_root <"$logs/external-identity.stdout"
run canonical-external-supported 0 supported_path "$external_root"
run external-separation 0 paths_separate "$checkout_root" "$external_root"
snapshot before
read -r revision tree <"$logs/before-revision.stdout"
run clean-tracked 0 git diff --quiet
run clean-index 0 git diff --cached --quiet
run untracked-inputs 0 git ls-files --others --exclude-standard
run clean-untracked 0 test ! -s "$logs/untracked-inputs.stdout"
run replacement-refs 0 git replace -l
run no-replacements 0 test ! -s "$logs/replacement-refs.stdout"
run status 0 git status --short --branch --untracked-files=all
run host 0 uname -a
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
export RUSTC="$rustc"
run compiler-selection 0 printenv RUSTUP_TOOLCHAIN RUSTUP_AUTO_INSTALL RUSTUP_AUTO_SELF_UPDATE RUSTC
cli_binary=$CARGO_TARGET_DIR/release/cssassay
module=$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/cssassay_web.wasm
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
run installed-targets 0 rustup target list --installed --toolchain 1.98.1
run shellcheck 0 shellcheck eng/qualify-wp7.sh
run bash-syntax 0 bash -n eng/qualify-wp7.sh
run distribution-syntax 0 "$node" --check eng/wp7-distribution.mjs
run package-syntax 0 "$node" --check eng/wp7-package.mjs
run source-tree 0 "$node" eng/wp7-package.mjs source "$PWD" "$revision"
run cli-build 0 "$cargo" build --release --locked --offline -p cssassay
run wasm-build 0 "$cargo" build --release --locked --offline -p cssassay-web --target wasm32-unknown-unknown
while read -r target; do
    if [[ $target == wasm32-unknown-unknown ]]; then
        continue
    fi
    lane=${target//[^[:alnum:]]/_}
    run "target-check-$lane" 0 "$cargo" check --release --locked --offline -p cssassay --target "$target"
done <"$logs/installed-targets.stdout"
run compatibility 0 sha256sum crates/core/data/browser-support.json
run license-source 0 git show HEAD:LICENSE
run index-source 0 git show HEAD:playground/index.html
run styles-source 0 git show HEAD:playground/styles.css
run app-source 0 git show HEAD:playground/app.js

host=$(awk '/^host:/ {print $2}' "$logs/rustc.stdout")
read -r compatibility _ <"$logs/compatibility.stdout"
cli_name=cssassay-cli-$host
web_name=cssassay-playground
cli_stage=$out/staging/$cli_name
web_stage=$out/staging/$web_name
cli_archive=$out/$cli_name.tar.gz
web_archive=$out/$web_name.tar.gz
run staging 0 mkdir -p "$cli_stage/bin" "$web_stage/pkg"
run cli-copy 0 cp "$cli_binary" "$cli_stage/bin/cssassay"
run cli-license 0 cp LICENSE "$cli_stage/LICENSE"
run web-copy 0 cp playground/index.html playground/styles.css playground/app.js LICENSE "$web_stage/"
run staged-index-source 0 cmp "$logs/index-source.stdout" "$web_stage/index.html"
run staged-styles-source 0 cmp "$logs/styles-source.stdout" "$web_stage/styles.css"
run staged-app-source 0 cmp "$logs/app-source.stdout" "$web_stage/app.js"
run bindings 0 "$wasm_bindgen" --target web --no-typescript --out-dir "$web_stage/pkg" "$module"
run build-hashes 0 sha256sum -- "$cli_binary" "$module" \
    "$web_stage/pkg/cssassay_web.js" "$web_stage/pkg/cssassay_web_bg.wasm"
run cli-provenance 0 jq -n --arg artifact cli --arg revision "$revision" --arg tree "$tree" --arg target "$host" \
    --arg compatibility "$compatibility" -f eng/wp7-provenance.jq
run web-provenance 0 jq -n --arg artifact playground --arg revision "$revision" --arg tree "$tree" \
    --arg target wasm32-unknown-unknown --arg compatibility "$compatibility" -f eng/wp7-provenance.jq
run cli-provenance-copy 0 cp "$logs/cli-provenance.stdout" "$cli_stage/PROVENANCE.json"
run web-provenance-copy 0 cp "$logs/web-provenance.stdout" "$web_stage/PROVENANCE.json"
run cli-manifest 0 write_manifest "$cli_stage"
run web-manifest 0 write_manifest "$web_stage"
run cli-stage-package 0 "$node" eng/wp7-package.mjs extracted "$cli_stage" cli
run web-stage-package 0 "$node" eng/wp7-package.mjs extracted "$web_stage" playground
run cli-manifest-check 0 env -C "$cli_stage" sha256sum --strict --quiet --check SHA256SUMS
run web-manifest-check 0 env -C "$web_stage" sha256sum --strict --quiet --check SHA256SUMS
run cli-archive 0 tar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner -czf "$cli_archive" -C "$out/staging" "$cli_name"
run web-archive 0 tar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner -czf "$web_archive" -C "$out/staging" "$web_name"
run cli-archive-validation 0 "$node" eng/wp7-package.mjs archive "$cli_archive" cli "$cli_name"
run web-archive-validation 0 "$node" eng/wp7-package.mjs archive "$web_archive" playground "$web_name"
run cli-archive-list 0 tar -tzf "$cli_archive"
run web-archive-list 0 tar -tzf "$web_archive"
run archive-hashes 0 sha256sum -- "$cli_archive" "$web_archive"

run external-dirs 0 mkdir -p "$external/extract" "$external/work" "$external/home"
run cli-extract 0 tar -xzf "$cli_archive" -C "$external/extract"
run web-extract 0 tar -xzf "$web_archive" -C "$external/extract"
cli_root=$external/extract/$cli_name
web_root=$external/extract/$web_name
run extraction-roots 0 "$node" eng/wp7-package.mjs roots "$external/extract" "$cli_name" "$web_name"
run external-cli-package 0 "$node" eng/wp7-package.mjs extracted "$cli_root" cli
run external-web-package 0 "$node" eng/wp7-package.mjs extracted "$web_root" playground
run external-cli-native 0 "$node" eng/wp7-package.mjs native "$cli_root/bin/cssassay" "$host"
run external-cli-manifest 0 env -C "$cli_root" sha256sum --strict --quiet --check SHA256SUMS
run external-web-manifest 0 env -C "$web_root" sha256sum --strict --quiet --check SHA256SUMS
run external-cli-license 0 cmp "$logs/license-source.stdout" "$cli_root/LICENSE"
run external-web-license 0 cmp "$logs/license-source.stdout" "$web_root/LICENSE"
run external-index-source 0 cmp "$logs/index-source.stdout" "$web_root/index.html"
run external-styles-source 0 cmp "$logs/styles-source.stdout" "$web_root/styles.css"
run external-app-source 0 cmp "$logs/app-source.stdout" "$web_root/app.js"
run external-cli-provenance 0 jq -se --arg artifact cli --arg revision "$revision" --arg tree "$tree" \
    --arg target "$host" --arg compatibility "$compatibility" -f eng/wp7-provenance-check.jq "$cli_root/PROVENANCE.json"
run external-web-provenance 0 jq -se --arg artifact playground --arg revision "$revision" --arg tree "$tree" \
    --arg target wasm32-unknown-unknown --arg compatibility "$compatibility" -f eng/wp7-provenance-check.jq "$web_root/PROVENANCE.json"
run external-inputs 0 cp -R examples "$external/work/"
cli=("$cli_root/bin/cssassay")
packaged=(env -i -C "$external/work" PATH=/usr/bin:/bin HOME="$external/home" LC_ALL=C "${cli[@]}")
run source-clean 0 "$cli_binary" check examples/wp0/clean.css --json
run packaged-clean 0 "${packaged[@]}" check examples/wp0/clean.css --json
run clean-match 0 cmp "$logs/source-clean.stdout" "$logs/packaged-clean.stdout"
run source-violating 1 "$cli_binary" check examples/wp0/violating.css --json
run packaged-violating 1 "${packaged[@]}" check examples/wp0/violating.css --json
run violating-match 0 cmp "$logs/source-violating.stdout" "$logs/packaged-violating.stdout"
run source-incomplete 2 "$cli_binary" check examples/wp0/incomplete.css --json
run packaged-incomplete 2 "${packaged[@]}" check examples/wp0/incomplete.css --json
run incomplete-match 0 cmp "$logs/source-incomplete.stdout" "$logs/packaged-incomplete.stdout"
run source-wp4 1 "$cli_binary" check examples/wp4/compatibility.css --target safari=15.4 --json
run packaged-wp4 1 "${packaged[@]}" check examples/wp4/compatibility.css --target safari=15.4 --json
run wp4-match 0 cmp "$logs/source-wp4.stdout" "$logs/packaged-wp4.stdout"
run source-catalog 0 "$cli_binary" catalog --json
run packaged-catalog 0 "${packaged[@]}" catalog --json
run catalog-match 0 cmp "$logs/source-catalog.stdout" "$logs/packaged-catalog.stdout"
run packaged-doctor 0 "${packaged[@]}" doctor
run packaged-invalid 64 "${packaged[@]}" check examples/wp0/clean.css --target safari=0 --json
run invalid-empty 0 test ! -s "$logs/packaged-invalid.stdout"

runner=(timeout --kill-after=10s 60s "$node" eng/wp7-distribution.mjs "$web_root" "$out" "$chrome" "$automation")
run replay 0 "${runner[@]}"
run summary 0 jq -e --arg revision "$revision" --arg tree "$tree" \
    -f eng/wp7-summary.jq "$out/browser/summary.json"
run transcript 0 jq -se '
    (map(select(.event == "http")) | length == 5)
    and (map(select(.event == "edited")) | length == 2)
    and .[-1] == {event:"closed", data:{listening:false, errors:[]}}
' "$logs/replay.stdout"
run corrupt-download 1 "${runner[@]}" corrupt-download
run corrupt-download-check 0 grep -F 'WP7 download bytes differ from displayed receipt' "$logs/corrupt-download.stderr"

linked_root=$external/linked-package
run linked-copy 0 cp -a "$web_root" "$linked_root"
run linked-asset 0 ln -sfn "$PWD/playground/app.js" "$linked_root/app.js"
run linked-package-check 1 "$node" eng/wp7-package.mjs extracted "$linked_root" playground
run linked-package-runner 1 timeout --kill-after=10s 60s "$node" eng/wp7-distribution.mjs \
    "$linked_root" "$out" "$chrome" "$automation" linked-package
run linked-package-runner-check 0 grep -F 'WP7 symbolic link rejected' "$logs/linked-package-runner.stderr"

wrong_root=$out/wrong-target-package
run wrong-target-copy 0 cp -a "$cli_root" "$wrong_root"
run wrong-target-json 0 jq '.target = "aarch64-apple-darwin"' "$cli_root/PROVENANCE.json"
run wrong-target-write 0 cp "$logs/wrong-target-json.stdout" "$wrong_root/PROVENANCE.json"
run wrong-target-manifest 0 write_manifest "$wrong_root"
run wrong-target-package 0 "$node" eng/wp7-package.mjs extracted "$wrong_root" cli
run wrong-target-native 0 "$node" eng/wp7-package.mjs native "$wrong_root/bin/cssassay" "$host"
run wrong-target-provenance 1 jq -se --arg artifact cli --arg revision "$revision" --arg tree "$tree" \
    --arg target "$host" --arg compatibility "$compatibility" -f eng/wp7-provenance-check.jq "$wrong_root/PROVENANCE.json"

stream_root=$out/json-stream-package
run json-stream-copy 0 cp -a "$cli_root" "$stream_root"
run json-stream-first 0 cp "$logs/wrong-target-json.stdout" "$stream_root/PROVENANCE.json"
run json-stream-second 0 append_file "$cli_root/PROVENANCE.json" "$stream_root/PROVENANCE.json"
run json-stream-manifest 0 write_manifest "$stream_root"
run json-stream-package 0 "$node" eng/wp7-package.mjs extracted "$stream_root" cli
run json-stream-provenance 1 jq -se --arg artifact cli --arg revision "$revision" --arg tree "$tree" \
    --arg target "$host" --arg compatibility "$compatibility" -f eng/wp7-provenance-check.jq "$stream_root/PROVENANCE.json"

run symbolic-root 0 ln -s "$web_root" "$external/symbolic-root"
run symbolic-root-check 1 "$node" eng/wp7-package.mjs extracted "$external/symbolic-root/" playground
run symbolic-root-runner 1 timeout --kill-after=10s 60s "$node" eng/wp7-distribution.mjs \
    "$external/symbolic-root/" "$out" "$chrome" "$automation" linked-package
hard_root=$external/hardlink-package
run hardlink-copy 0 cp -a "$web_root" "$hard_root"
run hardlink-move 0 mv "$hard_root/app.js" "$external/hardlink-app.js"
run hardlink-asset 0 ln "$external/hardlink-app.js" "$hard_root/app.js"
run hardlink-check 1 "$node" eng/wp7-package.mjs extracted "$hard_root" playground
run hardlink-runner 1 timeout --kill-after=10s 60s "$node" eng/wp7-distribution.mjs \
    "$hard_root" "$out" "$chrome" "$automation" linked-package
incomplete_root=$external/incomplete-package
run incomplete-copy 0 cp -a "$web_root" "$incomplete_root"
run incomplete-license 0 rm "$incomplete_root/LICENSE"
run incomplete-runner 1 timeout --kill-after=10s 60s "$node" eng/wp7-distribution.mjs \
    "$incomplete_root" "$out" "$chrome" "$automation" linked-package

stage_loss_root=$out/stage-loss-package
run stage-loss-copy 0 cp -a "$web_root" "$stage_loss_root"
run stage-loss-input 0 cp /dev/null "$stage_loss_root/styles.css"
run stage-loss-manifest 0 write_manifest "$stage_loss_root"
run stage-loss-package 0 "$node" eng/wp7-package.mjs extracted "$stage_loss_root" playground
run stage-loss-source 1 cmp "$logs/styles-source.stdout" "$stage_loss_root/styles.css"

run owner-clone 0 git clone --quiet --no-hardlinks "$PWD" "$external/owner-source"
run owner-flag 0 git -C "$external/owner-source" update-index --assume-unchanged eng/qualify-wp6.sh
run owner-mode 0 chmod u-x "$external/owner-source/eng/qualify-wp6.sh"
run owner-gate 1 env -C "$external/owner-source" TMPDIR="$external" NODE_BIN="$node" \
    WASM_BINDGEN_BIN="$wasm_bindgen" CHROME_BIN="$chrome" PLAYWRIGHT_CORE="$automation" PATH="$PATH" bash eng/qualify-wp7.sh
run owner-gate-check 0 grep -F 'source-tree expected exit 0, got 1' "$logs/owner-gate.stderr"

newline_root=$external/$'source\n'
run newline-clone 0 git clone --quiet --no-hardlinks "$PWD" "$newline_root"
run newline-tmp 0 mkdir -p "$newline_root/artifacts"
run newline-alias 0 ln -s "$newline_root" "$external/newline-alias"
run newline-alias-gate 1 newline_alias_control
run newline-alias-check 0 grep -F 'canonical-checkout-supported expected exit 0, got 1' "$logs/newline-alias-gate.stderr"

run shifted-archive 0 tar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner \
    --transform='s|^cssassay-playground$| cssassay-playground|' \
    -czf "$out/shifted-playground.tar.gz" -C "$out/staging" "$web_name"
run shifted-archive-check 1 "$node" eng/wp7-package.mjs archive "$out/shifted-playground.tar.gz" playground "$web_name"
run newline-path-control 1 supported_path "$PWD"$'\n'

run assumed-clone 0 git clone --quiet --no-hardlinks "$PWD" "$external/assumed-source"
run assumed-flag 0 git -C "$external/assumed-source" update-index --assume-unchanged playground/app.js
run assumed-input 0 cp README.md "$external/assumed-source/playground/app.js"
run assumed-gate 1 env -C "$external/assumed-source" TMPDIR="$external" NODE_BIN="$node" \
    WASM_BINDGEN_BIN="$wasm_bindgen" CHROME_BIN="$chrome" PLAYWRIGHT_CORE="$automation" PATH="$PATH" bash eng/qualify-wp7.sh
run assumed-gate-check 0 grep -F 'source-tree expected exit 0, got 1' "$logs/assumed-gate.stderr"

run replacement-clone 0 git clone --quiet --no-hardlinks "$PWD" "$external/replacement-source"
run replacement-original 0 git -C "$external/replacement-source" rev-parse HEAD:LICENSE
read -r replacement_original <"$logs/replacement-original.stdout"
run replacement-empty 0 git -C "$external/replacement-source" hash-object -w /dev/null
read -r replacement_empty <"$logs/replacement-empty.stdout"
run replacement-add 0 git -C "$external/replacement-source" replace "$replacement_original" "$replacement_empty"
run replacement-gate 1 env -C "$external/replacement-source" TMPDIR="$external" NODE_BIN="$node" \
    WASM_BINDGEN_BIN="$wasm_bindgen" CHROME_BIN="$chrome" PLAYWRIGHT_CORE="$automation" PATH="$PATH" bash eng/qualify-wp7.sh
run replacement-gate-check 0 grep -F 'no-replacements expected exit 0, got 1' "$logs/replacement-gate.stderr"
run direct-original 0 env -u GIT_NO_REPLACE_OBJECTS "$node" eng/wp7-package.mjs source "$external/replacement-source" "$revision"
run direct-hidden 0 git -C "$external/replacement-source" update-index --assume-unchanged LICENSE
run direct-modify 0 cp /dev/null "$external/replacement-source/LICENSE"
run direct-replaced 1 env -u GIT_NO_REPLACE_OBJECTS "$node" eng/wp7-package.mjs source "$external/replacement-source" "$revision"
run direct-replaced-check 0 grep -F 'WP7 source differs from Git blob: LICENSE' "$logs/direct-replaced.stderr"

run dirty-clone 0 git clone --quiet --no-hardlinks "$PWD" "$external/dirty-source"
run dirty-input 0 cp README.md "$external/dirty-source/LICENSE"
run dirty-gate 1 env -C "$external/dirty-source" TMPDIR="$external" NODE_BIN="$node" \
    WASM_BINDGEN_BIN="$wasm_bindgen" CHROME_BIN="$chrome" PLAYWRIGHT_CORE="$automation" PATH="$PATH" bash eng/qualify-wp7.sh
run dirty-gate-check 0 grep -F 'clean-tracked expected exit 0, got 1' "$logs/dirty-gate.stderr"
run inside-tmp 1 env TMPDIR="$PWD/artifacts" NODE_BIN="$node" WASM_BINDGEN_BIN="$wasm_bindgen" \
    CHROME_BIN="$chrome" PLAYWRIGHT_CORE="$automation" PATH="$PATH" bash eng/qualify-wp7.sh
run inside-tmp-check 0 grep -F 'external-separation expected exit 0, got 1' "$logs/inside-tmp.stderr"

run corrupt-cli-bytes 0 cp "$logs/source-catalog.stdout" "$cli_root/bin/cssassay"
run corrupt-cli-check 1 env -C "$cli_root" sha256sum --strict --check SHA256SUMS

snapshot after
run same-revision 0 cmp "$logs/before-revision.stdout" "$logs/after-revision.stdout"
run same-inputs 0 cmp "$logs/before-hashes.stdout" "$logs/after-hashes.stdout"
run unchanged 0 sha256sum --strict --check "$logs/tool-hashes.stdout" "$logs/playwright-hashes.stdout" "$logs/build-hashes.stdout" "$logs/archive-hashes.stdout"

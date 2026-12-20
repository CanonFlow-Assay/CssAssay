#!/usr/bin/env bash
# Replay WP0 through WP4. Supply WEB_FEATURES_TGZ for the upstream data check.
set -euo pipefail
unset CDPATH
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
export LC_ALL=C CARGO_NET_OFFLINE=true CARGO_TERM_COLOR=never RUSTUP_AUTO_INSTALL=0
export CARGO_TARGET_DIR="$PWD/target"
mkdir -p artifacts
out=$(mktemp -d artifacts/wp4.XXXXXXXX)
logs=$out/logs
probe=

finish() {
    local status=$?
    trap - EXIT
    if [[ -n $probe ]]; then
        rm -rf -- "$probe" || status=1
    fi
    printf '%s\n' "$status" >"$out/checks.exit" || status=1
    # Check the entire run, including partial logs. Do not modify it afterwards.
    if ! (
        cd -- "$out" &&
            find . -type f ! -path ./SHA256SUMS -print0 |
                sort -z | xargs -0 -r sha256sum -- >SHA256SUMS &&
            test -s SHA256SUMS &&
            sha256sum --strict --quiet --check SHA256SUMS
    ); then
        printf 'WP4 evidence manifest creation or verification failed in %s\n' "$out" >&2
        exit 1
    fi
    if ((status == 0)); then
        printf 'Checks passed and evidence manifest verified in %s\n' "$out"
    else
        printf 'WP4 stopped with exit %d. Evidence retained in %s\n' "$status" "$out" >&2
    fi
    exit "$status"
}
trap finish EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'exit 129' HUP
printf 'WP4 evidence directory %s\n' "$out"
mkdir "$logs"
printf 'step\texpected_exit\tactual_exit\tcommand\n' >"$out/commands.tsv"
declare -p PWD BASH_VERSION LC_ALL CARGO_TARGET_DIR CARGO_NET_OFFLINE CARGO_TERM_COLOR RUSTUP_AUTO_INSTALL >"$out/environment"

run() {
    local name=$1 expected=$2 actual=0 command
    shift 2
    printf -v command '%q ' "$@"
    "$@" >"$logs/$name.stdout" 2>"$logs/$name.stderr" || actual=$?
    printf '%s\t%s\t%s\t%s\n' "$name" "$expected" "$actual" "$command" >>"$out/commands.tsv"
    if ((actual != expected)); then
        if [[ $name == rust-assay-path ]]; then
            printf 'Set RUST_ASSAY_BIN to an executable or put rust-assay on PATH.\n' >&2
        fi
        printf '%s expected exit %d, got %d. See %s/%s.*\n' "$name" "$expected" "$actual" "$logs" "$name" >&2
        exit 1
    fi
}

# Include uncommitted additions. The commit alone cannot identify these bytes.
snapshot() {
    run "$1-revision" 0 git show -s --format='%H %T' HEAD
    run "$1-files" 0 git ls-files -z --cached --others --exclude-standard -- \
        .gitattributes Cargo.toml Cargo.lock rust-toolchain.toml crates playground README.md docs eng examples/wp0 examples/wp3 examples/wp4
    run "$1-hashes" 0 xargs -0 -r -a "$logs/$1-files.stdout" sha256sum --
}

snapshot before
run status 0 git status --short --branch --untracked-files=all
run rustc 0 rustc -Vv
run cargo 0 cargo -Vv
run rustc-pin 0 grep -E '^rustc 1\.98\.1 ' "$logs/rustc.stdout"
run cargo-pin 0 grep -E '^cargo 1\.98\.1 ' "$logs/cargo.stdout"
run rustfmt 0 cargo fmt --version
run clippy-version 0 cargo clippy --version
run jq-version 0 jq --version
run rust-assay-path 0 type -P -- "${RUST_ASSAY_BIN:-rust-assay}"
rust_assay=$(<"$logs/rust-assay-path.stdout")
run rust-assay-hash 0 sha256sum -- "$rust_assay"

# Only read data.json after verifying the exact archive. No package code runs.
if [[ -n ${WEB_FEATURES_TGZ:-} ]]; then
    archive=$out/web-features-3.49.0.tgz
    run webdx-copy 0 cp -- "$WEB_FEATURES_TGZ" "$archive"
    printf '6243efa307653d6f89e94694be7f15af4be6940661ac32a82aecfb400849b85e  %s\n' "$archive" >"$out/webdx.sha256"
    run webdx-archive 0 sha256sum --strict --check "$out/webdx.sha256"
    run webdx-data 0 tar -xOzf "$archive" package/data.json
    run webdx-trace 0 jq -e --slurpfile policy crates/core/data/browser-support.json \
        -f eng/wp4-webdx.jq "$logs/webdx-data.stdout"
else
    printf 'Portable checks only. WP4 source trace requires WEB_FEATURES_TGZ.\n' >"$out/webdx-missing.txt"
    cat "$out/webdx-missing.txt" >&2
fi

run fmt 0 cargo fmt --all --check
run clippy 0 cargo clippy --workspace --all-targets --locked --offline -- -D warnings
run tests 0 cargo test --workspace --locked --offline
# Parse whole libtest summary fields. Check the individual successful tests too.
cat >"$out/test-counts.awk" <<'AWK'
    NR == FNR { wanted[$0]++; next }
    /^test [[:alnum:]_:]+ \.\.\. ok$/ {
        if (wanted[$2] != 1 || seen[$2]++) bad = 1
        if ($2 ~ /^cli_scope_/) scope++
        else if ($2 ~ /^cli_/) cli++
        passed++
    }
    /^test result:/ {
        if ($0 !~ /^test result: ok\. (0|1|3|4|5|8|10|14) passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in [0-9.]+s$/) bad = 1
        if ($4 != passed + 0 || cli + 0 != ($4 == 3 ? 3 : 0)) bad = 1
        if (scope + 0 != ($4 == 14 ? 14 : 0)) bad = 1
        suites[$4]++
        total += $4
        scope = cli = passed = 0
    }
    END {
        print total + 0, "passed"
        for (name in wanted) if (seen[name] != 1) bad = 1
        exit (bad || passed || suites[1] != 1 || suites[3] != 1 || suites[4] != 1 || suites[5] != 1 || suites[8] != 1 || suites[10] != 1 || suites[14] != 1 || total != 45)
    }
AWK
run expected-tests 0 cat eng/wp1-tests.txt eng/wp2-tests.txt eng/wp3-tests.txt eng/wp4-tests.txt eng/p1-tests.txt eng/p3-tests.txt
run test-counts 0 awk -f "$out/test-counts.awk" "$logs/expected-tests.stdout" "$logs/tests.stdout"
run build 0 cargo build --locked --offline
run wasm-build 0 cargo build --release --locked --offline -p cssassay-web --target wasm32-unknown-unknown
cli=target/debug/cssassay
run build-hashes 0 sha256sum -- "$cli" target/wasm32-unknown-unknown/release/cssassay_web.wasm

run doctor 0 "$cli" doctor
run readiness 0 grep -Fx 'Readiness check: Pass.' "$logs/doctor.stdout"
run catalog 0 "$cli" catalog --json
run catalog-check 0 jq -se '
    length == 1 and (.[0] | type == "array" and length == 13 and (map(.id) | unique | length == 13)
        and any(.[]; .id == "legacy-browser-syntax" and .modern_level == "error")
        and any(.[]; .id == "fallback" and .modern_level == "inconclusive"))
' "$logs/catalog.stdout"
run explain 0 "$cli" explain fallback
run explanation 0 grep -Fx 'fallback — Fallback evidence' "$logs/explain.stdout"

cat >"$out/receipt.jq" <<'JQ'
length == 1 and (.[0] |
    .schemaVersion == "cssassay-receipt/1" and .producer == "CssAssay" and .producerVersion == "0.1.0"
    and .ruleset == "modern-css/1" and .compatibilityData == "web-features@3.49.0/cssassay-1"
    and .compatibilitySha256 == $compat
    and .policy == {profile:"modern", target:{kind:"baselineWidelyAvailable", as_of:"2026-11-14"}}
    and .verdict == $verdict and has("toolError") and .toolError == null
    and .sources == [{path:$file, bytes:($css | utf8bytelength), sha256:$hash, declarations:$count}]
    and (if $verdict == "Fail" then
        .missingEvidence == [] and (.findings | length == 1) and
        (.findings[0] | .path == $file and .location == {line:2,column:3}
            and .rule == "legacy-browser-syntax" and .severity == "error" and (.message | type == "string" and length > 0))
    elif $verdict == "Inconclusive" then
        .findings == [] and (.missingEvidence | length == 1) and
        (.missingEvidence[0] | .path == $file and .location == {line:1,column:1}
            and (.reason | startswith("Imported CSS was not resolved.")))
    else .findings == [] and .missingEvidence == [] end))
JQ
run compatibility 0 sha256sum crates/core/data/browser-support.json
read -r compatibility _ <"$logs/compatibility.stdout"
check_css() {
    local name=$1 file=$2 expected=$3 verdict=$4 declarations=$5 hash
    run "$name" "$expected" "$cli" check "$file" --json
    run "$name-hash" 0 sha256sum "$file"
    read -r hash _ <"$logs/$name-hash.stdout"
    run "$name-receipt" 0 jq -se --arg file "$file" --arg hash "$hash" --rawfile css "$file" \
        --arg compat "$compatibility" --arg verdict "$verdict" --argjson count "$declarations" \
        -f "$out/receipt.jq" "$logs/$name.stdout"
}

check_css clean examples/wp0/clean.css 0 Pass 3
check_css violating examples/wp0/violating.css 1 Fail 1
check_css incomplete examples/wp0/incomplete.css 2 Inconclusive 1
check_css self-css playground/styles.css 0 Pass 253
# Retain the original 213-declaration input and receipt alongside the live
# stylesheet. Use only the local WP0 blob and preserve its logical path.
run wp0-sheet 0 env GIT_ALLOW_PROTOCOL= git cat-file blob 0ad221a5af2d6343c6d766698239a53f92b59f96
run wp0-sheet-dir 0 mkdir -p "$out/wp0/playground"
run wp0-sheet-copy 0 cp "$logs/wp0-sheet.stdout" "$out/wp0/playground/styles.css"
run wp0-self-css 0 env -C "$out/wp0" "$PWD/$cli" check playground/styles.css --json
# Exact CLI stdout from b3b282c plus the WP6 self-check, including final newlines.
cat >"$out/wp0-receipts.sha256" <<EOF
d8067ff266f5ac73e7be59df41eaa38aae780477dab1fc0c25763fbdc9feaa8f  $logs/clean.stdout
5b16dc01bc353203c8328b59f564a2c22aa85d5b1082546d73c0c5b1d1c3b2d9  $logs/violating.stdout
850ffbb4eb3226ed732b095c19b006a36211d5b76f48f4068d3939cb5eed31b6  $logs/incomplete.stdout
371898aefb0adf9a3c66c2cfab5e8aefd33c93dd64a49a14205e2214778b046b  $logs/wp0-self-css.stdout
7bcdaad198313dc3d4ae8148dc8b5f07367885143f6247f864804e3fed5843e0  $logs/self-css.stdout
EOF
run wp0-bytes 0 sha256sum --strict --check "$out/wp0-receipts.sha256"
run clean-repeat 0 "$cli" check examples/wp0/clean.css --json
run violating-repeat 1 "$cli" check examples/wp0/violating.css --json
for name in clean violating; do
    run "$name-identical" 0 cmp "$logs/$name.stdout" "$logs/$name-repeat.stdout"
done
run invalid-target 64 "$cli" check examples/wp0/clean.css --target safari=0 --json
run invalid-diagnostic 0 grep -Fx 'Invalid browser version 0.' "$logs/invalid-target.stderr"
run no-receipt 0 test ! -s "$logs/invalid-target.stdout"

cat >"$out/rules.jq" <<'JQ'
(.["$defs"].finding.properties.rule.enum | sort) == ($catalog[0] | map(.id) | sort)
JQ
run contract-rules 0 jq -e --slurpfile catalog "$logs/catalog.stdout" \
    -f "$out/rules.jq" docs/cssassay-receipt-v1.schema.json
run mixed 1 "$cli" check examples/wp0/violating.css examples/wp0/incomplete.css --json
run mixed-reversed 1 "$cli" check examples/wp0/incomplete.css examples/wp0/violating.css --json
run mixed-identical 0 cmp "$logs/mixed.stdout" "$logs/mixed-reversed.stdout"
run mixed-check 0 jq -se '
    length == 3 and .[2] == (.[0] * {sources:(.[1].sources + .[0].sources), missingEvidence:.[1].missingEvidence})
' "$logs/violating.stdout" "$logs/incomplete.stdout" "$logs/mixed.stdout"
run audit 2 "$cli" check examples/wp0/violating.css examples/wp0/incomplete.css \
    --profile audit --target safari=16.2.1 --target firefox=115 --json
run audit-check 0 jq -se '
    length == 2 and .[1] == (.[0] | .verdict = "Inconclusive" | .findings[0].severity = "warning"
        | .policy = {profile:"audit", target:{kind:"browserVersions", versions:{firefox:[115,0,0], safari:[16,2,1]}}})
' "$logs/mixed.stdout" "$logs/audit.stdout"

# Exercise the real CLI failure path without a product fault switch or changes to the checkout.
cat >"$out/failure.jq" <<'JQ'
length == 1 and (.[0] |
    del(.sources,.toolError,.missingEvidence,.compatibilitySha256,.verdict) ==
        ($clean[0] | del(.sources,.toolError,.missingEvidence,.compatibilitySha256,.verdict))
    and .verdict == "ToolFailure" and .sources == [] and .compatibilitySha256 == $hash
    and (.missingEvidence | map(.path) == [$out+"/a.css",$out+"/z.css"]
        and all(.[]; has("location") and .location == null and (.reason | length > 0)))
    and (.toolError | if $fault == "drift" then startswith("Embedded compatibility data does not match")
        else startswith("Invalid embedded compatibility data:") end))
JQ
probe=$(mktemp -d target/wp2.XXXXXXXX)
run copy-probe 0 cp -R -- Cargo.lock Cargo.toml rust-toolchain.toml crates "$probe/"
data=$probe/crates/core/data/browser-support.json
for fault in drift malformed; do
    if [[ $fault == drift ]]; then
        printf '\n' >>"$data"
    else
        printf '{\n' >"$data"
    fi
    run "$fault-data" 0 sha256sum "$data"
    read -r hash _ <"$logs/$fault-data.stdout"
    run "$fault-build" 0 cargo build --offline --locked --manifest-path "$probe/Cargo.toml" \
        --target-dir "$probe/target" -p cssassay
    run "$fault-binary" 0 sha256sum "$probe/target/debug/cssassay"
    run "$fault" 3 "$probe/target/debug/cssassay" check examples/wp0/clean.css \
        "$out/z.css" "$out/a.css" "$out/z.css" --json
    run "$fault-check" 0 jq -se --arg hash "$hash" --arg out "$out" --arg fault "$fault" \
        --slurpfile clean "$logs/clean.stdout" -f "$out/failure.jq" "$logs/$fault.stdout"
done

# Prepare a separate ContractAssay run. WP0 had no schema, so both sides use v1.
run contract-policy 0 cp eng/wp1-contract.json "$out/policy.json"
run contract-base 0 cp docs/cssassay-receipt-v1.schema.json "$out/base.json"
run contract-candidate 0 cp docs/cssassay-receipt-v1.schema.json "$out/candidate.json"
run wrong-version 0 jq -e '.schemaVersion = "cssassay-receipt/2"' "$logs/clean.stdout"
run wrong-hash 0 jq -e '.compatibilitySha256 = ("0" * 64)' "$logs/clean.stdout"
run wrong-date 0 jq -e '.policy.target.as_of = "2026-11-15"' "$logs/clean.stdout"
run bad-browser 0 jq -e '.policy.target.versions.firefox = [0,0,0]' "$logs/audit.stdout"
run bad-column 0 jq -e '.findings[0].location.column = 0' "$logs/violating.stdout"
run pass-with-gap 0 jq -e '.verdict = "Pass"' "$logs/incomplete.stdout"
run fail-without-error 0 jq -e '.verdict = "Fail"' "$logs/audit.stdout"
run hidden-error 0 jq -e '.verdict = "Inconclusive"' "$logs/mixed.stdout"
run inconclusive-without-gap 0 jq -e '.missingEvidence = []' "$logs/incomplete.stdout"
run missing-tool-error 0 jq -e '.toolError = null' "$logs/drift.stdout"

# Rebuild the supplementary WP2 specimens in the disposable probe directory.
run scope-policy 0 cp eng/wp2-contract.json "$out/scope-policy.json"
run scope-directory 0 mkdir "$probe/real"
run scope-file 0 cp examples/wp0/clean.css "$probe/real/sheet.css"
run scope-link 0 ln -s real "$probe/alias"
printf '\377' >"$probe/bad.css"
run alias-duplicate 0 "$cli" check "$probe/real" "./$probe/real/sheet.css" --json
run link-component 2 "$cli" check "$probe/alias/sheet.css" --json
run invalid-and-violation 1 "$cli" check examples/wp0/violating.css "$probe/bad.css" "$probe/alias/" --json
run import-and-link 2 "$cli" check "$probe/alias" examples/wp0/incomplete.css --json
run missing-gap 0 jq -e '.missingEvidence = []' "$logs/link-component.stdout"
run lost-failure 0 jq -e '.verdict = "Inconclusive"' "$logs/invalid-and-violation.stdout"
run repeated-gap 0 jq -e '.missingEvidence += .missingEvidence' "$logs/import-and-link.stdout"
run excess-bytes 0 jq -e '.sources[0].bytes = 524289' "$logs/alias-duplicate.stdout"

# Exercise every catalogue rule through the native CLI in both policy profiles.
run rules-modern 1 "$cli" check examples/wp3/trigger.css --profile modern --target safari=15.4 --json
run rules-audit 1 "$cli" check examples/wp3/trigger.css --profile audit --target safari=15.4 --json
run rules-admitted 2 "$cli" check examples/wp3/admitted.css --profile modern --target safari=15.4 --json
run rules-trigger-hash 0 sha256sum examples/wp3/trigger.css
run rules-admitted-hash 0 sha256sum examples/wp3/admitted.css
read -r trigger_hash _ <"$logs/rules-trigger-hash.stdout"
read -r admitted_hash _ <"$logs/rules-admitted-hash.stdout"
cat >"$out/rules-wp3.jq" <<'JQ'
def expected_rules: [
    "legacy-browser-syntax", "invalid-css", "import-position", "browser-target",
    "logical-edges", "float-columns", "box-sizing", "fixed-height-clipping",
    "viewport-height", "viewport-font-size", "visual-order", "shorthand-reset"
];
def expected_locations: {
    "legacy-browser-syntax": {line:2,column:3}, "invalid-css": {line:6,column:3},
    "browser-target": {line:9,column:1}, "logical-edges": {line:22,column:3},
    "float-columns": {line:26,column:3}, "box-sizing": {line:31,column:3},
    "fixed-height-clipping": {line:37,column:3}, "viewport-height": {line:42,column:3},
    "viewport-font-size": {line:46,column:3}, "visual-order": {line:50,column:3},
    "shorthand-reset": {line:55,column:3}, "import-position": {line:58,column:1}
};
length == 1 and (.[0] |
    .schemaVersion == "cssassay-receipt/1" and .verdict == "Fail" and .toolError == null
    and .policy == {profile:$profile, target:{kind:"browserVersions", versions:{safari:[15,4,0]}}}
    and .sources == [{path:"examples/wp3/trigger.css", bytes:($fixture | utf8bytelength),
        sha256:$hash, declarations:17}]
    and (.findings | length == 12 and (map(.rule) | sort) == (expected_rules | sort))
    and all(.findings[];
        .path == "examples/wp3/trigger.css" and .location == expected_locations[.rule]
        and .severity == (if .rule == "invalid-css" or .rule == "import-position" then "error"
            elif $profile == "modern" and (.rule == "legacy-browser-syntax" or .rule == "browser-target")
            then "error" else "warning" end))
    and (.missingEvidence | length == 1)
    and (.missingEvidence[0] | .path == "examples/wp3/trigger.css"
        and .location == {line:17,column:5}
        and (.reason | contains("No supported base declaration"))))
JQ
run rules-modern-check 0 jq -se --arg profile modern --arg hash "$trigger_hash" \
    --rawfile fixture examples/wp3/trigger.css -f "$out/rules-wp3.jq" "$logs/rules-modern.stdout"
run rules-audit-check 0 jq -se --arg profile audit --arg hash "$trigger_hash" \
    --rawfile fixture examples/wp3/trigger.css -f "$out/rules-wp3.jq" "$logs/rules-audit.stdout"
cat >"$out/admitted-wp3.jq" <<'JQ'
length == 1 and (.[0] | .verdict == "Inconclusive" and .findings == [] and .toolError == null
    and .policy == {profile:"modern", target:{kind:"browserVersions", versions:{safari:[15,4,0]}}}
    and .sources == [{path:"examples/wp3/admitted.css", bytes:($fixture | utf8bytelength),
        sha256:$hash, declarations:18}]
    and (.missingEvidence | length == 1)
    and (.missingEvidence[0] | .path == "examples/wp3/admitted.css"
        and .location == {line:1,column:1}
        and (.reason | startswith("Imported CSS was not resolved."))))
JQ
run rules-admitted-check 0 jq -se --arg hash "$admitted_hash" --rawfile fixture examples/wp3/admitted.css \
    -f "$out/admitted-wp3.jq" "$logs/rules-admitted.stdout"
run wp3-contract-policy 0 cp eng/wp3-contract.json "$out/wp3-policy.json"
run wp3-pass-with-errors 0 jq -e '.verdict = "Pass"' "$logs/rules-modern.stdout"
run wp3-unknown-rule 0 jq -e '(.findings[] | select(.rule == "legacy-browser-syntax") | .rule) = "made-up"' \
    "$logs/rules-modern.stdout"
run wp3-admitted-without-gap 0 jq -e '.missingEvidence = []' "$logs/rules-admitted.stdout"

# Keep the reset warning in all three lanes. Only the unsupported target has a gap.
fixture=examples/wp4/compatibility.css
run wp4-hash 0 sha256sum "$fixture"
read -r fixture_hash _ <"$logs/wp4-hash.stdout"
run wp4-modern 1 "$cli" check "$fixture" --target safari=15.4 --profile modern --json
run wp4-audit 2 "$cli" check "$fixture" --target safari=15.4 --profile audit --json
run wp4-supported 0 "$cli" check "$fixture" --target safari=16.2 --json
for lane in modern audit supported; do
    run "wp4-$lane-check" 0 jq -se --arg lane "$lane" --arg hash "$fixture_hash" \
        --arg path "$fixture" --arg compat "$compatibility" --rawfile css "$fixture" \
        -f eng/wp4-receipt.jq "$logs/wp4-$lane.stdout"
done

run rust-assay-core 0 "$rust_assay" check crates/core/src --check-deps crates/core/Cargo.toml --json
# rust-assay/v0.1 omits missingEvidence when there are no gaps.
run rust-assay-receipt 0 jq -se '
    length == 1 and (.[0] |
        .schemaVersion == "rust-assay/v0.1" and .root == "crates/core/src" and .scannedFiles == 5
        and .verdict == "Pass" and .findings == [] and (has("missingEvidence") == false or .missingEvidence == [])
        and .dependencyAudit.manifest == "crates/core/Cargo.toml"
        and (.dependencyAudit.packages | type == "array" and length == 22
            and all(.[]; (.id | type == "string" and length > 0) and (.library | type == "string" and length > 0))
            and (map(.id) | unique | length == 22)))
' "$logs/rust-assay-core.stdout"
run rust-assay-unchanged 0 sha256sum --strict --check "$logs/rust-assay-hash.stdout"
snapshot after
run same-revision 0 cmp "$logs/before-revision.stdout" "$logs/after-revision.stdout"
run same-inputs 0 cmp "$logs/before-hashes.stdout" "$logs/after-hashes.stdout"

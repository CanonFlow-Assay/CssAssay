# WP1 receipt contract

CssAssay 0.1.0 emits `cssassay-receipt/1` for `check --json`.
The [JSON Schema](cssassay-receipt-v1.schema.json) describes this producer and its pinned policy.
A schema check can detect invalid fields and contradictory verdicts.
Compare the inputs yourself to verify hashes, positions and order.

## Identity and positions

The ruleset is `modern-css/1`. The default profile is `modern`.
The baseline target uses `{"kind":"baselineWidelyAvailable","as_of":"2026-11-14"}`.
Keep the spelling `as_of` when reading version 1.

Explicit targets replace the baseline.
For example, `--target safari=16.2 --target firefox=115` produces this target.

```json
{
  "kind": "browserVersions",
  "versions": { "firefox": [115, 0, 0], "safari": [16, 2, 0] }
}
```

Each version has three unsigned 16-bit components. The major version starts at one.
The CLI rejects duplicate browsers and invalid target values with exit 64 and no receipt.

The [compatibility data](../crates/core/data/browser-support.json) identifies `web-features@3.49.0/cssassay-1`.
Its SHA-256 is `803bb61d6468418bcc1622f0783bad7c5fc9b3d5adfe560815edbc4709e65aed`.
CssAssay records the observed digest even when the data fails validation.
Review the data ID, digest, schema and regression fixtures together for any data update.

Each source records the path, UTF-8 byte count, SHA-256 and declaration count.
The byte count and hash include a leading byte-order mark and original line endings.
The parser skips one leading byte-order mark.
Lines start at one. CRLF counts as one line break.
Columns start at one and count UTF-16 code units.
For example, the emoji in the [position test](../crates/core/tests/receipt.rs) takes two columns.

## Order and outcomes

- Sort sources by path and then by SHA-256. The core retains equal paths.
- Sort findings by path, line, column, rule and message.
- Sort gaps by path, optional location and reason. Place null locations first within each path.
  Retain only one copy of each identical gap.
- Compare strings by their UTF-8 bytes. Use numeric order for positions.

Use the first matching row. A warning alone permits Pass.

| Condition | Verdict | Exit |
| --- | --- | --- |
| The embedded data fails decoding or its digest differs. | ToolFailure | 3 |
| At least one finding has severity `error`. | Fail | 1 |
| At least one gap remains. | Inconclusive | 2 |
| CssAssay observed a source and found no errors or gaps. | Pass | 0 |

A data failure stops evaluation before analysis and keeps the caller's gaps.
Only ToolFailure supplies a nonempty `toolError`. Other receipts use JSON null.
An empty scope produces a gap. An error keeps all gaps alongside it.
A write failure also exits 3. The output stream may contain an incomplete receipt.

## Replay

Use the [WP0 prerequisites](wp0-baseline.md#replay-the-candidate) and run from the checkout root.
The gate keeps its original path. Commit `b3b282c` contains the original 12-test gate.

```sh
RUST_ASSAY_BIN=/path/to/rust-assay eng/qualify-wp0.sh
```

The gate checks the [17 test names](../eng/wp1-tests.txt) and compares four CLI outputs with WP0 hashes.
It builds two temporary copies with changed data under `target/`.
One adds a newline. The other contains malformed JSON. Both must exit 3.
Inspect `commands.tsv` and `logs/` in the printed directory.
Run `sha256sum --strict --check SHA256SUMS` from that directory.

The gate prepares a [ContractAssay policy](../eng/wp1-contract.json).
Run ContractAssay separately with its locked Python environment from the printed directory.

```sh
python /path/to/contract_assay.pyz verify --policy policy.json
```

Expect Pass for eight actual receipts and ten rejection cases.
WP0 had no formal schema. Both sides use this draft's schema.
This check covers the listed examples only.
The [browser evidence limits](wp0-baseline.md#separate-playground-evidence) still apply.

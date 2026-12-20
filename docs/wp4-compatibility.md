# WP4 compatibility checks

## Source and thresholds

The [policy](../crates/core/data/browser-support.json) selects 26 records from 20 features in
[WebDX web-features 3.49.0](https://registry.npmjs.org/web-features/3.49.0).
The gate checks the archive digest before it reads `package/data.json`.
It runs no package code.

For each policy row, the [trace](../eng/wp4-webdx.jq) looks up `features[web_features_id]`.

- For 24 rows, the key must occur in `compat_features`.
  Use `status.by_compat_key[compat_key]` for that key.
- For `nesting` and `viewport-units`, the key is null. Use the feature's own `status`.
- Compare `baseline_high_date` with `widely_available_since`.
  Six records lack a high date and stay outside the default snapshot of 2026-11-14.
- Compare all seven `support` versions after filling missing minor and patch components with zero.
  For example, `grid` uses `css.properties.display.grid` in the `grid` feature.
  Safari starts at `10.1` and Safari for iOS starts at `10.3`.

The [tests](../crates/core/tests/compatibility.rs) supply one CSS example per policy row.
They check each of the 182 thresholds at the declared version and one version tuple below it.
The predecessor uses 65535 for a borrowed component. This synthetic version tests tuple ordering.
Explicit targets replace the snapshot. Every supplied browser must support the feature.

## Fallback evidence

Within a declaration block, the checker records the last value at the strongest priority for each selected property.
An important declaration outranks a normal one.
The base must precede the enhancement and match its priority.
A later normal declaration cannot displace an important base.

A reset participates at its own priority.
For example, `background` can reset `background-color`, and `all` can reset every selected property.
A change to a single border side can invalidate evidence for the entire `border-color` value.
A later supported literal can restore that evidence.
The adjacent shorthand warning remains separate from the browser decision.

For a simple positive `@supports` test, the checker uses earlier sibling rules with the same selector text.
It compares the property without regard to letter case and requires the same trimmed value text.
An unrelated property leaves the base intact.
A selector mismatch, nested boundary, compound query or negation cannot establish the base.
The checker does not resolve arbitrary selectors, custom properties, the complete cascade or runtime rendering.

The [CLI fixture](../examples/wp4/compatibility.css) has one real reset and a guard without a matching base.
The gate checks the target, source identity, declaration count, diagnostic locations and severity.

| Safari | Profile | Exit | Expected result |
| --- | --- | --- | --- |
| 15.4 | modern | 1 | Fail with a reset warning, a browser error and one gap |
| 15.4 | audit | 2 | Inconclusive with two warnings and one gap |
| 16.2 | modern | 0 | Pass with only the reset warning |

## Replay

Use the [WP0 prerequisites](wp0-baseline.md#replay-the-candidate) on Linux and GNU tar.
Use the archive from the evidence directory, or obtain the
[pinned package](https://registry.npmjs.org/web-features/-/web-features-3.49.0.tgz) once.
Its SHA-256 is `6243efa307653d6f89e94694be7f15af4be6940661ac32a82aecfb400849b85e`.
From the checkout root, run the offline gate.

```sh
WEB_FEATURES_TGZ=/path/to/web-features-3.49.0.tgz \
RUST_ASSAY_BIN=/path/to/rust-assay eng/qualify-wp0.sh
```

WP4 had 43 named tests, including the 35 earlier tests. [P1](p1-rust-boundaries.md) and [P3](wp2-scope.md#p3-changes-during-a-scan) add one regression each for a total of 45.
The [WP6 stylesheet checks](wp6-playground.md#retained-checks) increase the command count from 122 to 126.
Check `logs/webdx-trace.stdout` in the printed evidence directory for all source versions and normalized thresholds.
Without the archive setting, the portable regression run records `webdx-missing.txt`.
That run leaves the source trace unverified.
An incorrect archive stops the gate.

Run the [three retained ContractAssay policies](wp3-rules.md#replay) separately in the evidence directory.
Expect 40, 20 and 16 checks respectively.
The configured RustAssay scan covers the shared core and its runtime dependencies.
Keep the test and CLI scans separate, including their findings and missing evidence.
These checks leave browser execution, accessibility, other platforms and concurrent filesystem changes unverified.

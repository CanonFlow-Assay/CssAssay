# WP3 rule coverage

WP3 checks all 13 catalogue rules in modern and audit profiles.
The isolated tests pair one triggering stylesheet with one admitted stylesheet.
The target is Safari 15.4. This target keeps `color-mix()` below the declared support level.

## Rule matrix

| Rule | Trigger | Admitted case | Expected evidence |
| --- | --- | --- | --- |
| `legacy-browser-syntax` | `display: -ms-grid` | `display: grid` | Error in modern; warning in audit. |
| `invalid-css` | `display: gird` | `display: block` | Error in both profiles. |
| `import-position` | An import after a style rule | An initial import | Error for the trigger. The admitted import retains its unresolved-scope gap. |
| `browser-target` | `@scope` | `@layer` | Error in modern; warning in audit. |
| `fallback` | A guarded `color-mix()` without a base declaration | The same guard with an earlier hexadecimal colour | Missing evidence for the trigger. The admitted case passes. |
| `logical-edges` | `margin-left` | `margin-inline-start` | Warning in both profiles. |
| `float-columns` | A left float with percentage width | Grid with percentage width | Warning in both profiles. |
| `box-sizing` | A fixed content-box width with padding | The same box with `border-box` | Warning in both profiles. |
| `fixed-height-clipping` | Fixed height with hidden overflow | Minimum height with visible overflow | Warning in both profiles. |
| `viewport-height` | `height: 100vh` | `height: 100%` | Warning in both profiles. |
| `viewport-font-size` | `font-size: 4vw` | A font size with a relative component | Warning in both profiles. |
| `visual-order` | `order: 1` | `order: 0` | Warning in both profiles. |
| `shorthand-reset` | A background shorthand after its longhand | The longhand after the shorthand | Warning in both profiles. |

A valid import still needs its target stylesheet.
The admitted import case therefore remains Inconclusive without a finding.
Fallback evidence is also a gap, not a finding with the `fallback` rule identifier.

## Parser boundaries

The tests place apparent triggers in comments, strings and custom properties.
These contexts must not produce findings.
An escaped `expression()` function and a star hack must retain their legacy findings.
The malformed cases cover invalid values, empty standard declarations and unclosed constructs.
Structural and invalid-value errors remain errors in audit mode.
An empty custom property remains admitted.

## Aggregate CLI evidence

The [trigger fixture](../examples/wp3/trigger.css) combines 12 rule findings with one fallback gap.
The [admitted fixture](../examples/wp3/admitted.css) has no findings and retains one unresolved-import gap.
The gate checks both fixtures through the native CLI.
It checks the exact rule set, every severity and the requested policy in modern and audit profiles.
It also checks fixture hashes, byte counts, declaration counts, finding paths and locations.
The aggregate admitted case uses the modern profile. Isolated admitted cases use both profiles.

## Replay

Use the [WP0 prerequisites](wp0-baseline.md#replay-the-candidate) on Linux.
Run the complete gate from the checkout root.

```sh
RUST_ASSAY_BIN=/path/to/rust-assay eng/qualify-wp0.sh
```

The gate checks the WP1, WP2 and [WP3 test list](../eng/wp3-tests.txt).
Expect 35 tests and 111 commands.
The gate also checks all previous receipt compatibility and scope cases.

Use the locked ContractAssay Python environment in the printed evidence directory.
Run all three policies separately and retain each receipt.

```sh
python /path/to/contract_assay.pyz verify --policy policy.json
python /path/to/contract_assay.pyz verify --policy scope-policy.json
python /path/to/contract_assay.pyz verify --policy wp3-policy.json
```

Expect 40 WP1 checks, 20 WP2 checks and 16 WP3 checks.
The WP3 policy validates three actual receipts and three rejected mutations.

RustAssay checks the shared core and its runtime dependencies.
The configured core scan passes. A supplemental scan of three test files returns Fail/1.
It reports 36 findings in retained tests and one fixed-target `expect` in the WP3 test helper.
These are test-file findings, not dependency-source findings. No production source is in this scope.
Native CLI checks exercise the rule fixtures through the application boundary.
These checks do not trace compatibility provenance. WP4 owns that review.
Browser rendering, accessibility and concurrent filesystem changes remain unobserved.

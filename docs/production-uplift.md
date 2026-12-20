# CssAssay production uplift handoff

Forgejo `main` integrated the [WP0 baseline](wp0-baseline.md) at `b3b282c`.
It integrated the [WP1 receipt contract](wp1-receipt.md) at `9ed1bfb`.
It integrated the [WP2 source scope](wp2-scope.md) at `0fc2f5c` after Kimi's independent re-review.
It integrated the [WP3 rule coverage](wp3-rules.md) at `0f5e9dd` after Codex re-reviewed the repair.
Forgejo `main` integrated the [WP4 compatibility checks](wp4-compatibility.md) at `ef9edbb`.
The [WP5 core and adapter checks](wp5-core-adapters.md) form the integrated base at `0788f42`.
Forgejo `main` integrated the [WP6 playground checks](wp6-playground.md) at `a474750` after Kimi's independent review.
Forgejo `main` integrated the [WP7 distribution checks](wp7-distribution.md) at `53caa04` after Codex reviewed Kimi's repairs.
Codex prepared the [WP8 decision matrix](wp8-owner-decision.md) and [evidence register](wp8-evidence.md) for independent review by Kimi.
The owner retains integration authority. Recheck dependent packages if integration changes their inputs.

## Review rotation

The author gives the reviewer the base, candidate diff, input hashes, raw
results and gaps. The reviewer checks scope, reruns the relevant commands in
a separate worktree with the same candidate bytes and tries to falsify the
claim. For WP0, verify that the gate rejects an incorrect test count,
a missing RustAssay executable and a failed manifest check.
Record discrepancies against the exact candidate.
The author repairs findings and the reviewer rechecks the affected evidence.

The owner resolves disagreements, accepts or returns each package and alone
integrates the reviewed candidate. Record the integrated revision as the
next base. Author and reviewer checks confer no publication authority.

## Work packages

| Package | Author / reviewer | Evidence for the owner |
| --- | --- | --- |
| WP0 · Baseline | Codex / Kimi | Replay the 12 tests, CLI cases, builds, self-check and RustAssay scan. Verify the evidence hashes and preserve the separate web limits. |
| WP1 · Receipt contract | Codex / Kimi | Pin the schema, target and data identity, UTF-16 positions and ordering. Exercise Fail with gaps, Inconclusive and ToolFailure separately. |
| WP2 · Source scope | Codex / Kimi | Probe duplicate paths, links, invalid UTF-8, depth and byte limits and unresolved imports in the native CLI. |
| WP3 · Rule coverage | Kimi / Codex | Pair triggering and admitted CSS for each catalogue rule. Check modern and audit severity, escapes, comments and malformed syntax. |
| WP4 · Compatibility | Codex / Kimi | Trace the selected WebDX records to browser thresholds. Challenge fallback order, priority, resets and matching `@supports` guards. |
| WP5 · Core and adapters | Kimi / Codex | Compare native and Wasm receipts for the same logical input. Check boundary errors and rerun RustAssay on core and its runtime dependencies. |
| WP6 · Playground | Codex / Kimi | Generate matching bindings, replay edits and downloads in a browser, check keyboard and zoom, and investigate the strict chain observations. |
| WP7 · Distribution | Kimi / Codex | Exercise locally built CLI and playground artifacts from outside the checkout. Record platform coverage, provenance and missing lanes. |
| WP8 · Owner decision | Codex / Kimi | Reconcile regression results, independent review and remaining risks against one candidate. The owner records the disposition and any release decision. |

The [review history](wp8-evidence.md#review-lineage) explains the change to the original WP1 rotation.
The owner records each acceptance separately. Production admission and release remain open.

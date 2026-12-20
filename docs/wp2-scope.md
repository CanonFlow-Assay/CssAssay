# WP2 native source scope

Supply one or more CSS files or directories to `cssassay check`.
Use the actual paths of files and directories. A symbolic link in any component produces a gap.
The CLI checks each component before it resolves an explicit path.
Use a stable checkout. The checks assume that nothing replaces paths during traversal.

## P3 changes during a scan

Use a stable, trusted snapshot for each run. The CLI compares file metadata during selection and before and after a bounded read.
It checks the file type, length and available modification time. On Unix it also checks device, inode and status change time.
It compares the opened file with the inspected file. It rejects a discovered child if resolving the path changes its canonical parent.
An observed mismatch produces a gap. Rejected bytes do not consume the accepted source budget.

Matching metadata cannot establish an atomic snapshot. Changes between checks can escape detection.
The CLI cannot prevent a path substitution during an open or guarantee progress if another process substitutes a blocking device.
Keep concurrent or untrusted writers outside the input tree.

Run `cargo test --locked --offline -p cssassay --bin cssassay scope::changes_after_inspection -- --exact` on Linux.
The test selects a regular file and then edits it, replaces it by rename or substitutes a link before reading.
It checks a stable file and a replaced parent separately. The full gate requires this case and the 44 previous tests.

The [adapter comparison](wp5-core-adapters.md) retains both original messages.
At 524,288 bytes compare the complete receipts. At 524,289 bytes require Inconclusive, no source, no findings and one unlocated gap.
The CLI describes its byte budget. Wasm names the per-file limit. Compare all other fields and keep both reasons visible.

## Source selection

The CLI sorts distinct root arguments by their native string representation.
It walks each directory in sorted path order, depth first.
The same arguments in a different order therefore share the same budgets and results.

- The CLI accepts regular files with the `.css` extension in any combination of uppercase and lowercase letters.
  An explicit file with another extension produces a gap. Directory scans ignore those files.
- The CLI reads each canonical stylesheet path once. Hard links at different paths remain separate sources.
- The CLI skips repeated directories at the same or greater depth.
  A shallower root can reach more descendants.
- The CLI reports a depth gap only if the other roots leave that entry out of reach.
  If another root reaches a symbolic link, the CLI reports the link and skips its target.
  Gaps for other paths, unreadable content and unresolved imports still apply.
- Missing paths, unreadable files, invalid UTF-8 and symbolic links produce gaps.
  The CLI escapes path names that it cannot display as UTF-8.
  Treat these labels as diagnostics.
- A valid `@import` still produces a gap if the scope includes its target.
  The checker analyzes each source separately. Supply bundled CSS to include the import closure.

## Limits

| Resource | Inclusive limit | Behavior beyond the limit |
| --- | --- | --- |
| Depth | 32 levels from each root at depth zero | Check whether another root reaches the entry. |
| Traversal | 10,000 entries, including roots and ignored files | Report a gap when no slots remain. |
| Source | 512 KiB in original UTF-8 bytes | Skip the file and record a gap. |
| Accepted sources | 32 MiB in total | Skip the file that would exceed the remaining bytes. |

The CLI checks whether a directory listing fits the remaining entry budget before visiting its children.
If the listing exceeds that budget, the CLI reports a directory gap and skips the listing.
For each stylesheet, the reader takes at most one byte beyond the smaller remaining limit.
Only accepted sources consume the total byte budget.

A known error still yields Fail with gaps. Gaps alone yield Inconclusive.
See the [receipt contract](wp1-receipt.md) for the full priority order.

## Replay

Use the [WP0 prerequisites](wp0-baseline.md#replay-the-candidate) on Linux.
Allow temporary files, symbolic links and hard links in the system temporary directory.
Run the complete gate from the checkout root.

```sh
RUST_ASSAY_BIN=/path/to/rust-assay eng/qualify-wp0.sh
```

The gate checks the [17 previous tests](../eng/wp1-tests.txt) and [14 scope tests](../eng/wp2-tests.txt) by name.
The overlap tests compare both argument orders with the narrower root alone.
They also check that an unseen sibling and a deeper child keep their gaps.

Use the locked ContractAssay Python environment in the printed evidence directory.
Run both policies separately and retain each receipt.

```sh
python /path/to/contract_assay.pyz verify --policy policy.json
python /path/to/contract_assay.pyz verify --policy scope-policy.json
```

Expect 40 checks for the [WP1 receipt policy](../eng/wp1-contract.json).
The [supplementary WP2 policy](../eng/wp2-contract.json) runs 20 checks on four CLI receipts and four rejection cases.
Both policies use the same schema on each side.

The configured RustAssay scan checks the shared core. Native CLI tests exercise the filesystem boundary.
The CLI adapter reads the filesystem and writes results.
Report any separate RustAssay scan of the adapter with its own verdict and source paths.
The Unix tests cover symbolic links, hard links, invalid path bytes and repeated arguments.
These results do not establish Windows behavior or browser support.

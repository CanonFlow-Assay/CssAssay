# WP8 owner decision

**Production admission and release are both undecided.** The owner records each decision separately.

| Decision subject | Identity |
| --- | --- |
| Integrated CssAssay 0.1.0 | `53caa046406c9713cd6e88f69852284036604381` |
| Git tree | `e355ea703f47ec5fd323f20f62f24b8f8c62fa4c` |
| Linux x86-64 CLI archive | `6c9eaaac9f1b0dcdce302a520b02814e127b691b777336a753e6b7433cf9c31c` |
| Playground archive | `089df27765e2ac7d8c77eec5f946570774d118e80dcdb023fa18761d068cb661` |

The archive identifiers are SHA-256 digests. The [evidence register](wp8-evidence.md) identifies the observations behind each row.
The [index](wp8-evidence.json) binds the records to full revisions, trees and evidence digests.
WP8 adds decision records and documentation. A later build embeds its own revision and tree.
Use the two digests above only for the artifacts built from the stated WP7 revision.

## How to record a decision

1. Record the proposed use, users, supported platforms and delivery channel. Check the revision, tree and artifact digests first.
2. For each open row, record one disposition. Accept the stated limit, exclude the affected use, or require the indicated evidence.
3. Record the rationale, evidence reference, responsible person, date and review trigger for each disposition. Keep the original verifier result visible.
4. Resolve each required check before admitting its affected use. Recheck dependent evidence after a source, policy, build or target change.
5. Record production admission separately from any decision to distribute a specific artifact. A merge of this dossier grants neither permission.

| Decision | Conditions to record | Owner outcome |
| --- | --- | --- |
| Production admission | Identify the exact scope. Close or explicitly bound each applicable row below. Review Kimi's WP8 findings and any changed evidence. | Pending |
| Release | Identify the admitted scope, exact deliverables, target systems, provenance, channel and applicable signing requirements. Resolve distribution restrictions first. | Pending |

An open row leaves the affected claim unresolved. Excluding a platform or feature removes it from the proposed support statement.
If the owner declines a limit, hold the affected use until new evidence addresses it.
Record a new decision if a different commit or archive will ship.

## Source and receipt limits

| ID | Evidence and outstanding question | If the owner accepts this limit | If the owner requires closure | Owner |
| --- | --- | --- | --- | --- |
| R01 | [RustAssay](wp8-evidence.md#rustassay) found eight effects in the CLI. | Confine file access, process state, diagnostics and exit handling to that boundary. | Review each effect and its failure path. Repair misplaced effects and repeat both scans. | Pending |
| R02 | Seven dependency references to file streams remain in the CLI scan. | Document the named versions and file stream uses. Reachability remains unknown. | Trace enabled features and call paths. Review or replace affected dependencies and rescan. | Pending |
| R03 | RustAssay cannot expand the Windows include in `windows-sys`. | Exclude that source from any claim of complete dependency inspection. | Review the expanded code and its digest separately. Exercise the applicable Windows targets. | Pending |
| R04 | Test sources have 37 findings. The behavioral suite passed. | Limit the exception to the recorded test sites. Retain the failing test scan. | Review assertions, indices and version access. Repair unjustified uses and rerun tests and RustAssay. | Pending |
| R05 | [WP2](wp2-scope.md) tested stable paths. Concurrent file replacement remains unobserved. | Require a stable snapshot for each scan. | Test edits, renames and link replacement during traversal. Check receipt paths and byte identity. | Pending |
| R06 | Imports, skipped paths and resource limits can leave gaps. [WP4](wp4-compatibility.md) covers selected features and simple guards. | Limit claims to supplied CSS, recorded targets and observed declarations. Retain every gap even on Fail. | Supply complete inputs and test missing features, cascade interactions or runtime behavior for the proposed use. | Pending |
| R07 | [WP5](wp8-evidence.md#adapter-results) found different text for the same oversized input. | Compare verdict, gap path and structure for this case. Keep the two messages visible. | Agree on one diagnostic contract and retest both adapters at and above the byte limit. | Pending |

## Web and accessibility limits

| ID | Evidence and outstanding question | If the owner accepts this limit | If the owner requires closure | Owner |
| --- | --- | --- | --- | --- |
| R08 | The [strict chain](wp8-evidence.md#static-checks) cannot classify the Wasm policy expression. Deployment headers remain unobserved. | Limit evidence to the local policy and loads exercised by Chromium. | Inspect served headers and effective policy. Test permitted and denied loads on the intended host. | Pending |
| R09 | The HTML checker cannot decide the complete content model for the stylesheet link. | Retain the unresolved link observation alongside the observed local rendering. | Validate the actual head and link context with a suitable conformance checker. | Pending |
| R10 | Two TypeScript stage observations concern catalogue and receipt parsing. | Limit decoder claims to fields used in tested flows. | Review both inputs and exercise malformed, incomplete and contradictory values through the decoders. | Pending |
| R11 | Standalone JavaScriptAssay lacks two npm manifests. | Retain only the declared source and command evidence. Dependency completeness stays open. | Obtain a supported non-npm assessment or verify real package metadata if packaging changes. | Pending |
| R12 | [Browser replay](wp8-evidence.md#browser-and-distribution) used one Linux Chromium build. | Limit browser claims to that environment. | Replay editing, errors, downloads, keyboard navigation and zoom on each additional supported browser and system. | Pending |
| R13 | Keyboard, focus and layout checks lack screen reader observations. | Leave assistive technology usability unverified. | Test announcements, focus changes, findings and downloads with the intended screen readers and browsers. | Pending |
| R14 | Static checks and selected browser tasks leave full WCAG conformance unassessed. | Make no conformance claim. | Define the version, level and scope. Complete manual and automated checks for applicable criteria and retest defects. | Pending |

## Distribution and evidence limits

| ID | Evidence and outstanding question | If the owner accepts this limit | If the owner requires closure | Owner |
| --- | --- | --- | --- | --- |
| R15 | [WP7](wp8-evidence.md#browser-and-distribution) executed one native target. Five targets have compilation checks only. | Limit execution claims to Linux x86-64. | Build, link, extract and run on each proposed target. Check paths, links, receipts, exit codes and installation. | Pending |
| R16 | Four matching builds share one host and toolchain. | Claim repeatability only there. | Rebuild on an independent clean host with pinned inputs. Compare both archives and explain any differences. | Pending |
| R17 | The distribution gate rejected Git replacements. Direct helper use depends on the Git environment. | Use the complete gate with canonical Git reads and a stable checkout. | Challenge the helper with replacements and hidden edits before using it independently. | Pending |
| R18 | The evidence includes no signatures or trust verification. | Treat these as local integrity records. Leave publisher identity unverified. | Establish the channel's signing requirements. Obtain and verify signatures for the exact approved artifacts. | Pending |
| R19 | No macOS notarization or installation result exists. | Exclude notarized macOS delivery. | For a proposed macOS release, obtain the required notarization result and verify installation on the target systems. | Pending |
| R20 | Bash syntax and ShellCheck ran. No shfmt result exists. | Leave shell formatting unverified. | Run the agreed shfmt version and options on the retained scripts. Review the diff and replay affected checks. | Pending |
| R21 | The WP7 documentation check retained four README findings under its baseline. | Keep the four locations visible as documentation debt. | Resolve the terminology and sentence length. Run STEAssay without the baseline on the revised text. | Pending |
| R22 | [Review records](wp8-evidence.md#review-lineage) distinguish named participants from shared account metadata. Some early runs lack separate process exits. | Rely only on identified artifacts, observed ledgers and independent replays. Leave personal authentication open. | Obtain attributable attestations or commission a fresh independent replay with separate identities and process records. | Pending |

## Owner record

Keep the completed record with the exact dossier revision, independent review and evidence archive digest.
Use one line per risk and separate entries for admission and release.

```text
Item (R01 through R22, production admission or release)
Revision, scope and exclusions
Disposition and rationale
Evidence reference or outstanding action
Responsible person and date
Review trigger
```

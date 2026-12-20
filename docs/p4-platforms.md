# Platform and accessibility observations

These checks address risks R12 through R15 in the [owner register](wp8-owner-decision.md).
The additional Linux sessions used the five playground files from the P3 package at `2e0dcb1`.
The P4 change adds browser assertions. It leaves the playground files unchanged.

## Browser coverage

| Linux session | Observed behavior |
| --- | --- |
| Chromium | The WP6 gate checks keyboard navigation, error recovery, stale results, receipt downloads, zoom and selected color pairs. |
| Chrome 159 and Brave 159 | Each WP7 package replay checked five results and matched the download to the displayed receipt. |
| Firefox 162 | The test followed keyboard focus, edited the source, checked the result and downloaded the receipt. |
| WebKitGTK 2.52.6 | The test exercised five examples, both policies and five target choices. It checked editing, selection, download and zoom. |

Firefox and WebKitGTK downloaded identical receipt bytes for `a { display: gird }`.
The WebKitGTK test used an embedded view on a private display. Safari and mobile browsers remain untested.
The additional sessions covered subsets of the Chromium checks.

## Selected WCAG 2.2 checks

| Criterion | Observation and limit |
| --- | --- |
| 1.4.3 | The Chromium gate checks selected text and background pairs in light and dark mode. Other combinations remain open. |
| 1.4.10 | WebKitGTK kept the document within 1280, 640 and 320 CSS pixels at 100, 200 and 400 percent zoom. |
| 2.1.1, 2.4.1 and 2.4.7 | The Chromium gate follows the skip link, checks focus indicators and operates the editor and receipt controls with the keyboard. |
| 4.1.2 | The gate checks seven names and roles, the status role and the reference to visible editor help. |
| 4.1.3 | Orca 46.1 generated the failure message and error count in Firefox and Chromium. The logs also show the selected source after a finding jump. |

The screen reader used a dummy speech output. The check covers generated messages only.
Human listening, braille, other screen readers, target sizes and a complete manual audit remain open.
These observations do not establish WCAG conformance.

## Native coverage

The [WP7 gate](../eng/qualify-wp7.sh) executes the extracted CLI on x86-64 Linux.
It checks package contents, links, receipt bytes and exit codes.
The five other targets have compilation checks only.
They need native linking, installation and execution checks on their respective systems.

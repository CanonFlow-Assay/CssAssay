.schemaVersion == "cssassay-wp7/1" and .status == "Pass"
and .provenance.sourceRevision == $revision and .provenance.sourceTree == $tree
and .browser.platform == "linux" and .browser.playwright == "1.62.1"
and (.browser.version | test("^[0-9]+[.]"))
and (.results | map(.name) == ["initial", "legacy", "button", "shortcut", "repaired"])
and (.downloads | length == 1)
and all(.downloads[]; .shown == .saved and (.saved | test("^[0-9a-f]{64}$")) and .bytes > 0)
and (.assets | length == 5)

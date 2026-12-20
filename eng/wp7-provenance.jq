{
  schemaVersion: "cssassay-distribution-provenance/1",
  artifact: $artifact,
  productVersion: "0.1.0",
  sourceRevision: $revision,
  sourceTree: $tree,
  target: $target,
  rust: "1.98.1",
  compatibilityData: "web-features@3.49.0/cssassay-1",
  compatibilitySha256: $compatibility
}
+ if $artifact == "playground" then {wasmBindgen: "0.2.130"} else {} end

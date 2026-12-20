length == 1 and (.[0] |
  .schemaVersion == "cssassay-distribution-provenance/1"
  and .productVersion == "0.1.0"
  and .sourceRevision == $revision
  and .sourceTree == $tree
  and .artifact == $artifact
  and .target == $target
  and .rust == "1.98.1"
  and .compatibilityData == "web-features@3.49.0/cssassay-1"
  and .compatibilitySha256 == $compatibility
  and if $artifact == "playground"
      then .wasmBindgen == "0.2.130"
      else (has("wasmBindgen") | not)
      end
)

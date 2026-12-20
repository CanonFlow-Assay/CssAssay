def safari: if $lane == "supported" then [16,2,0] else [15,4,0] end;
def verdict: {modern:"Fail", audit:"Inconclusive", supported:"Pass"}[$lane];
def profile: if $lane == "audit" then "audit" else "modern" end;
def diagnostic($rule; $level; $line):
    .rule == $rule and .severity == $level and .path == $path
    and .location == {line:$line, column:3};

length == 1 and (.[0] |
    .schemaVersion == "cssassay-receipt/1" and .toolError == null
    and .compatibilityData == "web-features@3.49.0/cssassay-1"
    and .compatibilitySha256 == $compat
    and .policy == {profile:profile, target:{kind:"browserVersions", versions:{safari:safari}}}
    and .sources == [{path:$path, bytes:($css | utf8bytelength), sha256:$hash, declarations:10}]
    and .verdict == verdict
    and (.findings[0] | diagnostic("shorthand-reset"; "warning"; 9))
    and (if $lane == "supported" then (.findings | length == 1) and .missingEvidence == []
         else (.findings | length == 2)
              and (.findings[1] | diagnostic("browser-target"; (if $lane == "audit" then "warning" else "error" end); 10)
                  and (.message | contains("requires Safari 16.2")))
              and (.missingEvidence | length == 1)
              and (.missingEvidence[0] | .path == $path and .location == {line:17,column:12}
                  and (.reason | startswith("color-mix(): requires Safari 16.2") and contains("No supported base declaration")))
         end))

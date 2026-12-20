# Compare the policy against package/data.json from the pinned WebDX tarball.
def version:
    if type == "string" and test("^[1-9][0-9]*(\\.[0-9]+){0,2}$")
    then (split(".") | map(tonumber) | (. + [0, 0])[:3])
    else error("Unexpected WebDX version: \(.)") end;

def trace($features):
    .key as $id | .value as $row
    | $features[$row.web_features_id] as $feature
    | $row.compat_key as $key
    | (if $key == null then $feature.status
       elif ($feature.compat_features | index($key)) != null then $feature.status.by_compat_key[$key]
       else error("Unlisted compatibility key for \($id)") end) as $status
    | if ($status.support | keys) != ["chrome","chrome_android","edge","firefox","firefox_android","safari","safari_ios"]
         or ($status.support | map_values(version)) != $row.support
         or ($status.baseline_high_date != $row.widely_available_since)
         or (($status.baseline == "high") != ($row.widely_available_since != null))
      then error("WebDX mismatch for \($id)")
      else {id:$id, feature:$row.web_features_id, compat_key:$key,
            baseline:$status.baseline, baseline_high_date:$status.baseline_high_date,
            versions:$status.support, thresholds:$row.support}
      end;

.features as $features
| if ($policy | length) != 1 or ($policy[0] | length) != 26 then error("Unexpected policy membership")
  else $policy[0] | to_entries | map(trace($features)) end

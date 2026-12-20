use cssassay_core::{Location, MissingEvidence, Policy, Profile, Severity, Source, Verdict, check};
use serde_json::json;

const MIXED: Source<'_> = Source {
    path: "é.css",
    css: "\u{feff}/*😀*/@import \"x\";\r\n.😀 { display: -ms-grid; }",
};

#[test]
fn receipt_v1_binds_bytes_and_utf16_positions_to_the_baseline()
-> Result<(), Box<dyn std::error::Error>> {
    let policy = Policy::new(Profile::Modern, &[])?;
    let receipt = check(vec![MIXED], &policy, vec![]);
    assert_eq!(receipt.verdict.exit_code(), 1);
    assert_eq!(receipt.producer_version, env!("CARGO_PKG_VERSION"));
    // A BOM contributes three bytes, but is stripped before parsing. Each emoji
    // occupies four UTF-8 bytes and two UTF-16 code units. CRLF is one break.
    assert_eq!(
        serde_json::to_value(receipt)?,
        json!({
            "schemaVersion": "cssassay-receipt/1",
            "producer": "CssAssay",
            "producerVersion": "0.1.0",
            "ruleset": "modern-css/1",
            "compatibilityData": "web-features@3.49.0/cssassay-1",
            "compatibilitySha256": "803bb61d6468418bcc1622f0783bad7c5fc9b3d5adfe560815edbc4709e65aed",
            "policy": {
                "profile": "modern",
                "target": {"kind": "baselineWidelyAvailable", "as_of": "2026-11-14"}
            },
            "verdict": "Fail",
            "sources": [{
                "path": "é.css", "bytes": 53, "declarations": 1,
                "sha256": "b825c966cade34e92d18839865e14f1b2d1f4b013619ac9f0cb31b8c817b129b"
            }],
            "findings": [{
                "path": "é.css", "location": {"line": 2, "column": 7},
                "rule": "legacy-browser-syntax", "severity": "error",
                "message": "Replace this Internet Explorer syntax with a standard CSS declaration."
            }],
            "missingEvidence": [{
                "path": "é.css", "location": {"line": 1, "column": 7},
                "reason": "Imported CSS was not resolved. Check a bundled stylesheet to observe the import closure."
            }],
            "toolError": null
        })
    );
    Ok(())
}

#[test]
fn explicit_targets_replace_the_snapshot_and_have_canonical_version_tuples()
-> Result<(), Box<dyn std::error::Error>> {
    let targets = ["safari_ios=16.2.1", "firefox=115", "chrome_android=121.3"];
    let policy = Policy::new(Profile::Audit, &targets)?;
    let mut reversed_targets = targets;
    reversed_targets.reverse();
    let reversed = Policy::new(Profile::Audit, &reversed_targets)?;
    let receipt = check(vec![MIXED], &policy, vec![]);
    assert_eq!(
        serde_json::to_value(receipt.policy)?,
        json!({"profile":"audit", "target":{
            "kind":"browserVersions",
            "versions":{"chrome_android":[121,3,0], "firefox":[115,0,0], "safari_ios":[16,2,1]}
        }})
    );
    assert_eq!(
        serde_json::to_vec(&receipt)?,
        serde_json::to_vec(&check(vec![MIXED], &reversed, vec![]))?
    );
    assert_eq!(receipt.verdict, Verdict::Inconclusive);
    assert_eq!(receipt.verdict.exit_code(), 2);
    assert_eq!(
        receipt
            .findings
            .first()
            .ok_or("expected a warning")?
            .severity,
        Severity::Warning
    );
    assert_eq!(receipt.missing_evidence.len(), 1);
    assert_eq!(receipt.tool_error, None);
    Ok(())
}

#[test]
fn invalid_targets_never_select_the_default_snapshot() {
    for target in [
        "",
        "other=1",
        "chrome=0",
        "safari=-1",
        "edge=1.2.3.4",
        "firefox=65536",
        "safari=16.",
    ] {
        assert!(Policy::new(Profile::Modern, &[target]).is_err(), "{target}");
    }
    assert!(Policy::new(Profile::Modern, &["edge=1", "edge=2"]).is_err());
}

#[test]
fn receipt_order_is_stable_for_equal_paths_and_repeated_gaps()
-> Result<(), Box<dyn std::error::Error>> {
    let policy = Policy::new(Profile::Modern, &[])?;
    let a = Source {
        path: "a.css",
        css: ".a { order: 1; display: -ms-grid; }",
    };
    let b = Source {
        path: MIXED.path,
        css: ".b { padding-left: 1px; }",
    };
    let gap = |reason: &str| MissingEvidence {
        path: MIXED.path.to_owned(),
        location: None,
        reason: reason.to_owned(),
    };
    let first = check(
        vec![MIXED, a, b],
        &policy,
        vec![gap("y"), gap("x"), gap("y")],
    );
    let second = check(vec![b, a, MIXED], &policy, vec![gap("x"), gap("y")]);
    assert_eq!(
        serde_json::to_string(&first)?,
        serde_json::to_string(&second)?
    );
    let [leading, left, right] = first.sources.as_slice() else {
        return Err("expected three sources".into());
    };
    assert_eq!(leading.path, "a.css");
    assert!(left.sha256 < right.sha256);
    assert_eq!(
        first
            .findings
            .iter()
            .map(|f| (f.path.as_str(), f.location.line, f.location.column))
            .collect::<Vec<_>>(),
        [
            ("a.css", 1, 6),
            ("a.css", 1, 16),
            ("é.css", 1, 6),
            ("é.css", 2, 7)
        ]
    );
    let [x, y, located] = first.missing_evidence.as_slice() else {
        return Err("expected three distinct gaps".into());
    };
    assert_eq!(x, &gap("x"));
    assert_eq!(y, &gap("y"));
    assert_eq!(located.location, Some(Location { line: 1, column: 7 }));
    Ok(())
}

#[test]
fn warnings_alone_pass_and_an_empty_scope_has_an_unlocated_gap()
-> Result<(), Box<dyn std::error::Error>> {
    let policy = Policy::new(Profile::Audit, &[])?;
    let source = Source {
        path: "single.css",
        css: ".a { display: -ms-grid; }",
    };
    let observed = check(vec![source], &policy, vec![]);
    assert_eq!(observed.verdict, Verdict::Pass);
    assert_eq!(observed.verdict.exit_code(), 0);
    assert_eq!(
        observed
            .findings
            .first()
            .ok_or("expected a warning")?
            .severity,
        Severity::Warning
    );
    assert!(observed.missing_evidence.is_empty());
    let absent = check(vec![], &policy, vec![]);
    assert_eq!(absent.verdict, Verdict::Inconclusive);
    let [gap] = absent.missing_evidence.as_slice() else {
        return Err("expected one gap for the empty scope".into());
    };
    assert_eq!(
        serde_json::to_value(gap)?,
        json!({"path": ".", "location": null, "reason": "Specify at least one readable stylesheet."})
    );
    Ok(())
}

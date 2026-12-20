use std::collections::BTreeSet;

use cssassay_core::{Policy, Profile, Receipt, Severity, Source, Verdict, catalog, check};

#[derive(Clone, Copy)]
enum Evidence {
    Finding { modern: Severity, audit: Severity },
    Gap,
}

struct Case {
    rule: &'static str,
    triggering: &'static str,
    admitted: &'static str,
    evidence: Evidence,
}

const CASES: &[Case] = &[
    Case {
        rule: "legacy-browser-syntax",
        triggering: ".rule { display: -ms-grid; }",
        admitted: ".rule { display: grid; }",
        evidence: Evidence::Finding {
            modern: Severity::Error,
            audit: Severity::Warning,
        },
    },
    Case {
        rule: "invalid-css",
        triggering: ".rule { display: gird; }",
        admitted: ".rule { display: block; }",
        evidence: Evidence::Finding {
            modern: Severity::Error,
            audit: Severity::Error,
        },
    },
    Case {
        rule: "import-position",
        triggering: ".rule { color: red; } @import 'late.css';",
        admitted: "@import 'early.css'; .rule { color: red; }",
        evidence: Evidence::Finding {
            modern: Severity::Error,
            audit: Severity::Error,
        },
    },
    Case {
        rule: "browser-target",
        triggering: "@scope (.rule) { .rule { color: red; } }",
        admitted: "@layer base { .rule { color: red; } }",
        evidence: Evidence::Finding {
            modern: Severity::Error,
            audit: Severity::Warning,
        },
    },
    Case {
        rule: "fallback",
        triggering: "@supports (color: color-mix(in srgb, red, white)) { .rule { color: color-mix(in srgb, red, white); } }",
        admitted: ".rule { color: #123; } @supports (color: color-mix(in srgb, red, white)) { .rule { color: color-mix(in srgb, red, white); } }",
        evidence: Evidence::Gap,
    },
    Case {
        rule: "logical-edges",
        triggering: ".rule { margin-left: 1rem; }",
        admitted: ".rule { margin-inline-start: 1rem; }",
        evidence: Evidence::Finding {
            modern: Severity::Warning,
            audit: Severity::Warning,
        },
    },
    Case {
        rule: "float-columns",
        triggering: ".rule { float: left; width: 50%; }",
        admitted: ".rule { display: grid; width: 50%; }",
        evidence: Evidence::Finding {
            modern: Severity::Warning,
            audit: Severity::Warning,
        },
    },
    Case {
        rule: "box-sizing",
        triggering: ".rule { box-sizing: content-box; width: 20rem; padding: 1rem; }",
        admitted: ".rule { box-sizing: border-box; width: 20rem; padding: 1rem; }",
        evidence: Evidence::Finding {
            modern: Severity::Warning,
            audit: Severity::Warning,
        },
    },
    Case {
        rule: "fixed-height-clipping",
        triggering: ".rule { height: 10rem; overflow: hidden; }",
        admitted: ".rule { min-height: 10rem; overflow: visible; }",
        evidence: Evidence::Finding {
            modern: Severity::Warning,
            audit: Severity::Warning,
        },
    },
    Case {
        rule: "viewport-height",
        triggering: ".rule { height: 100vh; }",
        admitted: ".rule { height: 100%; }",
        evidence: Evidence::Finding {
            modern: Severity::Warning,
            audit: Severity::Warning,
        },
    },
    Case {
        rule: "viewport-font-size",
        triggering: ".rule { font-size: 4vw; }",
        admitted: ".rule { font-size: clamp(1rem, 2vw, 2rem); }",
        evidence: Evidence::Finding {
            modern: Severity::Warning,
            audit: Severity::Warning,
        },
    },
    Case {
        rule: "visual-order",
        triggering: ".rule { order: 1; }",
        admitted: ".rule { order: 0; }",
        evidence: Evidence::Finding {
            modern: Severity::Warning,
            audit: Severity::Warning,
        },
    },
    Case {
        rule: "shorthand-reset",
        triggering: ".rule { background-color: red; background: blue; }",
        admitted: ".rule { background: blue; background-color: red; }",
        evidence: Evidence::Finding {
            modern: Severity::Warning,
            audit: Severity::Warning,
        },
    },
];

fn policy(profile: Profile) -> Result<Policy, String> {
    Policy::new(profile, &["safari=15.4"])
}

fn analyze<'a>(css: &str, policy: &'a Policy) -> Receipt<'a> {
    check(
        vec![Source {
            path: "coverage.css",
            css,
        }],
        policy,
        Vec::new(),
    )
}

#[test]
fn every_catalog_rule_has_isolated_triggering_and_admitted_pairs_in_both_profiles()
-> Result<(), String> {
    let catalog_rules = catalog()
        .iter()
        .map(|rule| rule.id)
        .collect::<BTreeSet<_>>();
    let case_rules = CASES.iter().map(|case| case.rule).collect::<BTreeSet<_>>();
    assert_eq!(case_rules.len(), CASES.len(), "duplicate rule case");
    assert_eq!(case_rules, catalog_rules);

    for case in CASES {
        let catalog_level = catalog()
            .iter()
            .find(|rule| rule.id == case.rule)
            .map(|rule| rule.modern_level);
        let expected_level = match case.evidence {
            Evidence::Finding {
                modern: Severity::Error,
                ..
            } => "error",
            Evidence::Finding { .. } => "warning",
            Evidence::Gap => "inconclusive",
        };
        assert_eq!(catalog_level, Some(expected_level), "{}", case.rule);

        for profile in [Profile::Modern, Profile::Audit] {
            let policy = policy(profile)?;
            let triggered = analyze(case.triggering, &policy);
            match case.evidence {
                Evidence::Finding { modern, audit } => {
                    assert_eq!(triggered.findings.len(), 1, "{}: {triggered:?}", case.rule);
                    let severity = match profile {
                        Profile::Modern => modern,
                        Profile::Audit => audit,
                    };
                    assert!(
                        triggered.findings.iter().all(
                            |finding| finding.rule == case.rule && finding.severity == severity
                        ),
                        "{}: {triggered:?}",
                        case.rule
                    );
                    assert_eq!(
                        triggered.verdict,
                        if severity == Severity::Error {
                            Verdict::Fail
                        } else {
                            Verdict::Pass
                        },
                        "{}: {triggered:?}",
                        case.rule
                    );
                    assert!(triggered.missing_evidence.is_empty(), "{}", case.rule);
                }
                Evidence::Gap => {
                    assert!(triggered.findings.is_empty(), "{}", case.rule);
                    assert_eq!(triggered.verdict, Verdict::Inconclusive, "{}", case.rule);
                    assert_eq!(triggered.missing_evidence.len(), 1, "{}", case.rule);
                    assert!(
                        triggered
                            .missing_evidence
                            .iter()
                            .all(|gap| gap.reason.contains("No supported base declaration")),
                        "{}: {triggered:?}",
                        case.rule
                    );
                }
            }

            let admitted = analyze(case.admitted, &policy);
            assert!(
                admitted.findings.is_empty(),
                "{} admitted case: {admitted:?}",
                case.rule
            );
            if case.rule == "import-position" {
                assert_eq!(admitted.verdict, Verdict::Inconclusive);
                assert_eq!(admitted.missing_evidence.len(), 1);
                assert!(
                    admitted
                        .missing_evidence
                        .iter()
                        .all(|gap| gap.reason.starts_with("Imported CSS was not resolved."))
                );
            } else {
                assert_eq!(
                    admitted.verdict,
                    Verdict::Pass,
                    "{}: {admitted:?}",
                    case.rule
                );
                assert!(admitted.findings.is_empty(), "{}", case.rule);
                assert!(admitted.missing_evidence.is_empty(), "{}", case.rule);
            }
        }
    }
    Ok(())
}

#[test]
fn comments_strings_custom_properties_and_escaped_text_do_not_trigger_rules() -> Result<(), String>
{
    let css = r#"
        /* .rule { display: -ms-grid; margin-left: 1rem; height: 100vh; } */
        .rule {
            content: "expression(); margin-left: 1rem; \36 0vw";
            --legacy: expression();
            --layout: 100vh;
            color: red;
        }
    "#;
    for profile in [Profile::Modern, Profile::Audit] {
        let policy = policy(profile)?;
        let receipt = analyze(css, &policy);
        assert_eq!(receipt.verdict, Verdict::Pass, "{receipt:?}");
        assert!(receipt.findings.is_empty());
        assert!(receipt.missing_evidence.is_empty());
    }
    Ok(())
}

#[test]
fn escaped_legacy_functions_and_star_hacks_remain_policy_controlled() -> Result<(), String> {
    let css = r#".rule { width: exp\72 ession(20); *zoom: 1; }"#;
    let modern_policy = policy(Profile::Modern)?;
    let audit_policy = policy(Profile::Audit)?;
    let modern = analyze(css, &modern_policy);
    let audit = analyze(css, &audit_policy);
    assert_eq!(modern.verdict, Verdict::Fail);
    assert_eq!(audit.verdict, Verdict::Pass);
    assert_eq!(modern.findings.len(), 2);
    assert_eq!(audit.findings.len(), 2);
    for receipt in [&modern, &audit] {
        let locations = receipt
            .findings
            .iter()
            .map(|finding| (finding.location.line, finding.location.column))
            .collect::<Vec<_>>();
        assert_eq!(locations, [(1, 9), (1, 35)]);
    }
    for finding in modern.findings.iter().chain(&audit.findings) {
        assert_eq!(finding.rule, "legacy-browser-syntax");
    }
    assert!(
        modern
            .findings
            .iter()
            .all(|finding| finding.severity == Severity::Error)
    );
    assert!(
        audit
            .findings
            .iter()
            .all(|finding| finding.severity == Severity::Warning)
    );
    Ok(())
}

#[test]
fn malformed_syntax_fails_in_both_profiles_while_valid_empty_custom_properties_pass()
-> Result<(), String> {
    let malformed = [
        ".rule { display: gird; }",
        ".rule { padding: ; }",
        ".rule { padding 1rem; }",
        ".rule { @media (width > 10rem) { padding: 0; }",
        ".rule { content: \"unfinished",
        ".rule { color: red; } /*/",
        ".rule { background: url(unclosed",
    ];
    for profile in [Profile::Modern, Profile::Audit] {
        let policy = policy(profile)?;
        for css in malformed {
            let receipt = analyze(css, &policy);
            assert_eq!(receipt.verdict, Verdict::Fail, "{css}: {receipt:?}");
            assert!(
                receipt
                    .findings
                    .iter()
                    .any(|finding| finding.rule == "invalid-css"
                        && finding.severity == Severity::Error),
                "{css}: {receipt:?}"
            );
        }
        let admitted = analyze(".rule { --empty: ; content: \";\"; }", &policy);
        assert_eq!(admitted.verdict, Verdict::Pass, "{admitted:?}");
        assert!(admitted.findings.is_empty());
    }
    Ok(())
}

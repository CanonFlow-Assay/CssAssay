use cssassay_core::{Policy, Profile, Receipt, Severity, Source, Verdict, check};

fn analyze<'a>(css: &str, policy: &'a Policy) -> Receipt<'a> {
    check(
        vec![Source {
            path: "card.css",
            css,
        }],
        policy,
        Vec::new(),
    )
}

fn modern() -> Result<Policy, String> {
    Policy::new(Profile::Modern, &[])
}

fn rules(receipt: &Receipt<'_>) -> Vec<&'static str> {
    receipt
        .findings
        .iter()
        .map(|finding| finding.rule)
        .collect()
}

#[test]
fn current_layout_and_interoperable_prefixes_are_admitted() -> Result<(), String> {
    let policy = modern()?;
    let receipt = analyze(
        r#"
        @layer components {
            .catalog { container-type: inline-size; }
            .card { display: grid; gap: 1rem; padding-inline: 1rem; }
            .card > img { float: inline-start; inline-size: 10rem; }
            .title { display: -webkit-box; -webkit-line-clamp: 2; }
            .card:has(> img):focus-visible { outline: 3px solid blue; }
            @container (min-width: 30rem) { .card { grid-template-columns: repeat(2, 1fr); } }
        }
        "#,
        &policy,
    );
    assert_eq!(receipt.verdict, Verdict::Pass);
    assert!(receipt.findings.is_empty());
    Ok(())
}

#[test]
fn legacy_tokens_are_distinguished_from_text_and_custom_properties() -> Result<(), String> {
    let css = r#".card {
        /* display: -ms-grid; */
        content: "expression()";
        --note: expression();
        DISPLAY: -MS-GRID;
        *zoom: 1;
        width: exp\72 ession(20);
        _height: 3rem;
    }"#;
    let strict = modern()?;
    let migration = Policy::new(Profile::Audit, &[])?;
    let blocked = analyze(css, &strict);
    let advisory = analyze(css, &migration);
    assert_eq!(blocked.verdict, Verdict::Fail);
    assert_eq!(rules(&blocked), vec!["legacy-browser-syntax"; 4]);
    assert_eq!(advisory.verdict, Verdict::Pass);
    assert_eq!(rules(&advisory), rules(&blocked));
    assert!(
        advisory
            .findings
            .iter()
            .all(|finding| finding.severity == Severity::Warning)
    );
    Ok(())
}

#[test]
fn malformed_input_and_invalid_display_fail_even_in_audit_mode() -> Result<(), String> {
    let audit = Policy::new(Profile::Audit, &[])?;
    for css in [
        ".card { display: gird; }",
        ".card { padding: ; }",
        ".card { padding 1rem; }",
        ".card { @media (width > 10rem) { padding: 0; }",
        ".card { content: \"unfinished",
        ".card { color: red } /*/",
        ".card { background: url(unclosed",
    ] {
        let receipt = analyze(css, &audit);
        assert_eq!(receipt.verdict, Verdict::Fail, "{css}: {receipt:?}");
        assert!(rules(&receipt).contains(&"invalid-css"), "{css}");
    }
    assert_eq!(
        analyze(".card { --empty: ; content: \";\"; }", &audit).verdict,
        Verdict::Pass
    );
    Ok(())
}

#[test]
fn imports_preserve_missing_scope_and_known_violations() -> Result<(), String> {
    let policy = modern()?;
    let correct = analyze(
        "@charset \"UTF-8\"; @layer base; @import url(\"base.css\") layer(base); .card { color: red; }",
        &policy,
    );
    assert_eq!(correct.verdict, Verdict::Inconclusive);
    assert_eq!(correct.missing_evidence.len(), 1);
    let incorrect = analyze(".card {} @import 'late.css';", &policy);
    assert_eq!(incorrect.verdict, Verdict::Fail);
    assert_eq!(rules(&incorrect), ["import-position"]);
    let mixed = analyze(
        "@import 'outside.css'; .card { display: -ms-grid; }",
        &policy,
    );
    assert_eq!(mixed.verdict, Verdict::Fail);
    assert_eq!(mixed.missing_evidence.len(), 1);
    Ok(())
}

#[test]
fn browser_versions_and_baseline_use_pinned_observations() -> Result<(), String> {
    let css = ".card { color: color-mix(in srgb, red, white); }";
    let older = Policy::new(Profile::Modern, &["safari=15.4", "firefox=129"])?;
    let modern_safari = Policy::new(Profile::Modern, &["safari=16.2"])?;
    assert_eq!(rules(&analyze(css, &older)), ["browser-target"]);
    assert_eq!(analyze(css, &modern_safari).verdict, Verdict::Pass);
    assert_eq!(analyze(css, &modern()?).verdict, Verdict::Pass);
    assert_eq!(
        rules(&analyze("@scope (.card) { p { color: red; } }", &modern()?)),
        ["browser-target"]
    );
    Ok(())
}

#[test]
fn fallback_requires_a_supported_value_at_the_same_property_and_priority() -> Result<(), String> {
    let policy = Policy::new(Profile::Modern, &["safari=15.4"])?;
    let cases = [
        (
            ".card { color: #123; color: color-mix(in srgb, red, white); }",
            Verdict::Pass,
        ),
        (
            ".card { color: #123 !important; color: color-mix(in srgb, red, white) !important; }",
            Verdict::Pass,
        ),
        (
            ".card { color: #123; color: color-mix(in srgb, red, white) !important; }",
            Verdict::Fail,
        ),
        (
            ".card { background-color: #123; color: color-mix(in srgb, red, white); }",
            Verdict::Fail,
        ),
        (
            ".card { color: #123; all: unset; color: color-mix(in srgb, red, white); }",
            Verdict::Fail,
        ),
        (
            ".card { color: made-up; color: color-mix(in srgb, red, white); }",
            Verdict::Fail,
        ),
    ];
    for (css, expected) in cases {
        let receipt = analyze(css, &policy);
        assert_eq!(receipt.verdict, expected, "{css}: {receipt:?}");
    }
    Ok(())
}

#[test]
fn guarded_style_requires_a_matching_base_rule() -> Result<(), String> {
    let policy = Policy::new(Profile::Modern, &["safari=15.4"])?;
    let enhancement = "@supports (color: color-mix(in srgb, red, white)) { .card { color: color-mix(in srgb, red, white); } }";
    let base = ".card { color: #123; }";
    let with_base = analyze(&format!("{base} {enhancement}"), &policy);
    assert_eq!(with_base.verdict, Verdict::Pass, "{with_base:?}");
    assert_eq!(analyze(enhancement, &policy).verdict, Verdict::Inconclusive);
    let nested = format!("{base} @media print {{ {enhancement} }}");
    assert_eq!(analyze(&nested, &policy).verdict, Verdict::Inconclusive);
    let unproved = ".card { color: black; } @supports (display: grid) { .card { color: color-mix(in srgb, red, white); } }";
    assert_eq!(analyze(unproved, &policy).verdict, Verdict::Inconclusive);
    Ok(())
}

#[test]
fn layout_reviews_are_advisory_and_property_scoped() -> Result<(), String> {
    let css = ".card { float: left; width: 50%; height: 32px; overflow: hidden; padding-left: 8px;
        font-size: 4vw; order: 2; background-color: white; background: blue; }
        .box { box-sizing: content-box; width: 320px; padding: 16px; }
        .screen { min-height: 100vh; }";
    let policy = modern()?;
    let receipt = analyze(css, &policy);
    assert_eq!(receipt.verdict, Verdict::Pass);
    let findings = rules(&receipt);
    for name in [
        "logical-edges",
        "float-columns",
        "box-sizing",
        "fixed-height-clipping",
        "viewport-height",
        "viewport-font-size",
        "visual-order",
        "shorthand-reset",
    ] {
        assert!(
            findings.contains(&name),
            "Missing rule {name}: {findings:?}"
        );
    }
    let valid =
        ".image { float: left; width: 6rem; } .title { font-size: clamp(1rem, 3vw, 2rem); }";
    assert!(analyze(valid, &policy).findings.is_empty());
    Ok(())
}

#[test]
fn empty_and_unobserved_scope_remains_inconclusive() -> Result<(), String> {
    let policy = modern()?;
    assert_eq!(
        check(Vec::new(), &policy, Vec::new()).verdict,
        Verdict::Inconclusive
    );
    assert_eq!(
        analyze("/* just a comment */", &policy).verdict,
        Verdict::Inconclusive
    );
    assert_eq!(
        analyze(&" ".repeat(cssassay_core::MAX_SOURCE_BYTES + 1), &policy).verdict,
        Verdict::Inconclusive
    );
    let deep = format!("{}{}", ".rule{".repeat(55), "}".repeat(55));
    assert_eq!(analyze(&deep, &policy).verdict, Verdict::Inconclusive);
    Ok(())
}

#[test]
fn receipts_are_order_independent_and_bind_names_and_content()
-> Result<(), Box<dyn std::error::Error>> {
    let policy = modern()?;
    let a = Source {
        path: "a.css",
        css: ".a { color: blue; }",
    };
    let b = Source {
        path: "b.css",
        css: ".b { color: red; }",
    };
    let original = check(vec![a, b], &policy, Vec::new());
    let reordered = check(vec![b, a], &policy, Vec::new());
    assert_eq!(
        serde_json::to_string(&original)?,
        serde_json::to_string(&reordered)?
    );
    let [left, right] = original.sources.as_slice() else {
        return Err("expected two distinct sources".into());
    };
    assert_ne!(left.sha256, right.sha256);
    Ok(())
}

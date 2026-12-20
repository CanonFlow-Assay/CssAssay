use std::collections::BTreeMap;

use cssassay_core::{Policy, Profile, Receipt, Severity, Source, Verdict, check};
use serde::Deserialize;

const CASES: &[(&str, &str)] = &[
    ("anchor-name", ".x { anchor-name: --card }"),
    ("aspect-ratio", ".x { aspect-ratio: 1 }"),
    ("color-mix", ".x { color: color-mix(in srgb, red, white) }"),
    (
        "container",
        "@container (width > 5px) { .x { color: red } }",
    ),
    ("container-type", ".x { container-type: inline-size }"),
    ("content-visibility", ".x { content-visibility: auto }"),
    ("flex", ".x { display: flex }"),
    ("flow-root", ".x { display: flow-root }"),
    ("focus-visible", ".x:focus-visible { color: red }"),
    ("grid", ".x { display: grid }"),
    ("has", ".x:has(a) { color: red }"),
    ("inline-flex", ".x { display: inline-flex }"),
    ("inline-grid", ".x { display: inline-grid }"),
    ("layer", "@layer base { .x { color: red } }"),
    ("light-dark", ".x { color: light-dark(black, white) }"),
    ("nesting", ".x { & .y { color: red } }"),
    ("oklab", ".x { color: oklab(50% 0 0) }"),
    ("oklch", ".x { color: oklch(50% 0 0) }"),
    ("scope", "@scope (.x) { a { color: red } }"),
    ("scroll-timeline", ".x { animation-timeline: scroll() }"),
    ("starting-style", "@starting-style { .x { color: red } }"),
    ("subgrid-columns", ".x { grid-template-columns: subgrid }"),
    ("subgrid-rows", ".x { grid-template-rows: subgrid }"),
    ("text-wrap-balance", ".x { text-wrap: balance }"),
    ("view-timeline", ".x { animation-timeline: view() }"),
    ("viewport-units", ".x { height: 90dvh }"),
];

#[derive(Deserialize)]
struct Record {
    name: String,
    widely_available_since: Option<String>,
    support: BTreeMap<String, [u16; 3]>,
}

fn evaluate<'a>(css: &str, policy: &'a Policy) -> Receipt<'a> {
    check(
        vec![Source {
            path: "case.css",
            css,
        }],
        policy,
        vec![],
    )
}

fn threshold(css: &str, policy: &Policy, name: &str, supported: bool) {
    let result = evaluate(css, policy);
    assert_eq!(
        result.verdict,
        if supported {
            Verdict::Pass
        } else {
            Verdict::Fail
        },
        "{css}: {result:?}"
    );
    assert!(result.missing_evidence.is_empty(), "{css}: {result:?}");
    if supported {
        assert!(result.findings.is_empty(), "{css}: {result:?}");
    } else {
        assert!(
            matches!(result.findings.as_slice(), [finding]
            if finding.rule == "browser-target" && finding.severity == Severity::Error
            && finding.message.starts_with(&format!("{name} is "))),
            "{css}: {result:?}"
        );
    }
}

#[test]
fn every_webdx_threshold_is_inclusive_and_rejects_its_predecessor() -> Result<(), String> {
    let records: BTreeMap<String, Record> =
        serde_json::from_str(include_str!("../data/browser-support.json"))
            .map_err(|error| error.to_string())?;
    assert_eq!(records.len(), 26);
    assert!(
        records
            .keys()
            .map(String::as_str)
            .eq(CASES.iter().map(|(id, _)| *id))
    );
    let baseline = Policy::new(Profile::Modern, &[])?;
    for (&(_, css), record) in CASES.iter().zip(records.values()) {
        threshold(
            css,
            &baseline,
            &record.name,
            record
                .widely_available_since
                .as_deref()
                .is_some_and(|date| date <= "2026-11-14"),
        );
        assert_eq!(record.support.len(), 7);
        for (browser, &[major, minor, patch]) in &record.support {
            let before = match (major, minor, patch) {
                (0, _, _) => return Err(format!("Invalid version for {browser}")),
                (m, 0, 0) => format!("{}.65535.65535", m - 1),
                (m, n, 0) => format!("{m}.{}.65535", n - 1),
                (m, n, p) => format!("{m}.{n}.{}", p - 1),
            };
            for (version, supported) in
                [(before, false), (format!("{major}.{minor}.{patch}"), true)]
            {
                let policy = Policy::new(Profile::Modern, &[&format!("{browser}={version}")])?;
                threshold(css, &policy, &record.name, supported);
            }
        }
    }
    Ok(())
}

#[test]
fn explicit_targets_require_every_browser_and_replace_the_snapshot() -> Result<(), String> {
    let grid = ".x { display: grid }";
    for targets in [
        ["safari=10.1", "safari_ios=10.2.99"],
        ["safari_ios=10.2.99", "safari=10.1"],
    ] {
        let policy = Policy::new(Profile::Modern, &targets)?;
        threshold(grid, &policy, "display: grid", false);
        assert!(
            evaluate(grid, &policy)
                .findings
                .iter()
                .all(|f| f.message.contains("Safari for iOS 10.3"))
        );
    }
    let policy = Policy::new(Profile::Modern, &["safari=10.1", "safari_ios=10.3"])?;
    threshold(grid, &policy, "display: grid", true);
    Ok(())
}

#[derive(Clone, Copy)]
enum Expected {
    Accepted,
    Target,
    Gap,
}

fn assert_case(css: &str, target: &str, expected: Expected) -> Result<(), String> {
    for profile in [Profile::Modern, Profile::Audit] {
        let policy = Policy::new(profile, &[target])?;
        let result = evaluate(css, &policy);
        let modern = profile == Profile::Modern;
        let targets: Vec<_> = result
            .findings
            .iter()
            .filter(|f| f.rule == "browser-target")
            .collect();
        let verdict = match expected {
            Expected::Target if modern => Verdict::Fail,
            Expected::Gap => Verdict::Inconclusive,
            _ => Verdict::Pass,
        };
        assert_eq!(result.verdict, verdict, "{css}: {result:?}");
        assert_eq!(
            targets.len(),
            usize::from(matches!(expected, Expected::Target)),
            "{css}: {result:?}"
        );
        for finding in targets {
            assert_eq!(
                finding.severity,
                if modern {
                    Severity::Error
                } else {
                    Severity::Warning
                }
            );
        }
        assert!(
            result.findings.iter().all(|f| f.rule == "browser-target"
                || (f.rule == "shorthand-reset" && f.severity == Severity::Warning)),
            "{css}: {result:?}"
        );
        assert_eq!(
            result.missing_evidence.len(),
            usize::from(matches!(expected, Expected::Gap)),
            "{css}: {result:?}"
        );
        for gap in &result.missing_evidence {
            assert!(
                gap.reason.contains("No supported base declaration"),
                "{css}: {result:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn fallback_needs_an_earlier_supported_literal_for_the_same_property() -> Result<(), String> {
    use Expected::{Accepted, Target};
    for (body, outcome) in [
        (
            "color: #123; color: color-mix(in srgb, red, white)",
            Accepted,
        ),
        ("color: color-mix(in srgb, red, white); color: #123", Target),
        (
            "background-color: red; color: color-mix(in srgb, red, white)",
            Target,
        ),
        (
            "color: #123; color: var(--x); color: color-mix(in srgb, red, white)",
            Target,
        ),
        ("color: #xyz; color: color-mix(in srgb, red, white)", Target),
        ("height: 30px; height: 90dvh", Accepted),
        ("height: -1px; height: 90dvh", Target),
    ] {
        assert_case(&format!(".x {{ {body} }}"), "safari=15.3", outcome)?;
    }
    assert_case(".x { display: flex; display: grid }", "safari=9", Accepted)?;
    // A supported fallback for flex does not make flex a supported base for grid.
    let css = ".x { display: block; display: flex; display: grid }";
    assert_case(css, "safari=8", Target)?;
    let policy = Policy::new(Profile::Modern, &["safari=8"])?;
    threshold(css, &policy, "display: grid", false);
    Ok(())
}

#[test]
fn fallback_uses_the_winning_priority_before_comparing_priorities() -> Result<(), String> {
    use Expected::{Accepted, Target};
    for (base, priority, outcome) in [
        ("color: red !important", "", Target),
        ("color: red", "!important", Target),
        (
            "color: red !IMPORTANT; color: var(--x)",
            "!important",
            Accepted,
        ),
        ("color: var(--x) !important; color: red", "", Target),
        ("all: unset !important; color: red", "", Target),
        ("color: red !important; all: unset", "!important", Accepted),
        (
            "color: red !important; all: unset !important",
            "!important",
            Target,
        ),
    ] {
        assert_case(
            &format!(".x {{ {base}; color: color-mix(in srgb, red, white) {priority} }}"),
            "safari=15.4",
            outcome,
        )?;
    }
    Ok(())
}

#[test]
fn fallback_tracks_shorthand_resets_and_later_restoration() -> Result<(), String> {
    use Expected::{Accepted, Target};
    for (property, intervening, outcome) in [
        ("background-color", "background: none", Target),
        (
            "background-color",
            "background: none; background-color: #fff",
            Accepted,
        ),
        ("background-color", "background-image: none", Accepted),
        ("border-color", "border: none", Target),
        ("border-color", "border-top: none", Target),
        ("border-color", "border-inline-end: none", Target),
        ("border-color", "border-right-color: var(--edge)", Target),
        ("border-color", "border-style: solid", Accepted),
        ("color", "background: none", Accepted),
    ] {
        assert_case(
            &format!(
                ".x {{ {property}: #123; {intervening}; {property}: color-mix(in srgb, red, white) }}"
            ),
            "safari=15.4",
            outcome,
        )?;
    }
    let policy = Policy::new(Profile::Modern, &[])?;
    for (base, reset, warns) in [
        ("", "", true),
        ("", "!important", true),
        ("!important", "", false),
        ("!important", "!important", true),
    ] {
        let css = format!(".x {{ background-color: red {base}; background: none {reset} }}");
        let result = evaluate(&css, &policy);
        assert_eq!(result.verdict, Verdict::Pass);
        assert_eq!(
            result.findings.len(),
            usize::from(warns),
            "{css}: {result:?}"
        );
        assert!(
            result
                .findings
                .iter()
                .all(|f| f.rule == "shorthand-reset" && f.severity == Severity::Warning)
        );
    }
    Ok(())
}

#[test]
fn guarded_base_is_scoped_to_exact_positive_queries_and_selectors() -> Result<(), String> {
    use Expected::{Accepted, Gap};
    let declaration = "color: color-mix(in srgb, red, white)";
    let base = ".x { color: red }";
    for (condition, selector, outcome) in [
        ("(color: color-mix(in srgb, red, white))", ".x", Accepted),
        ("(COLOR: color-mix(in srgb, red, white))", ".x", Accepted),
        ("(color: color-mix(in srgb, red, white))", ".X", Gap),
        (
            "(background-color: color-mix(in srgb, red, white))",
            ".x",
            Gap,
        ),
        ("(color: color-mix(in srgb, blue, white))", ".x", Gap),
        ("not (color: color-mix(in srgb, red, white))", ".x", Gap),
        (
            "(color: color-mix(in srgb, red, white)) or (display: grid)",
            ".x",
            Gap,
        ),
        (
            "(color: color-mix(in srgb, red, white)) and (display: block)",
            ".x",
            Gap,
        ),
    ] {
        assert_case(
            &format!("{base} @supports {condition} {{ {selector} {{ {declaration} }} }}"),
            "safari=15.4",
            outcome,
        )?;
    }
    Ok(())
}

#[test]
fn guarded_base_considers_relevant_declarations_across_matching_rules() -> Result<(), String> {
    use Expected::{Accepted, Gap};
    let query = "@supports (background-color: color-mix(in srgb, red, white))";
    let rule = ".x { background-color: color-mix(in srgb, red, white) }";
    let base = ".x { background-color: red }";
    for (prefix, outcome) in [
        (".x { color: red }", Accepted),
        (".y { background: none }", Accepted),
        (".x { background: none }", Gap),
        (
            ".x { background: none } .x { background-color: blue }",
            Accepted,
        ),
        (".x { background-color: var(--color) }", Gap),
        (
            ".x { background-color: blue !important } .x { background-color: red }",
            Gap,
        ),
    ] {
        assert_case(
            &format!("{base} {prefix} {query} {{ {rule} }}"),
            "safari=15.4",
            outcome,
        )?;
    }
    assert_case(&format!("{query} {{ {rule} }} {base}"), "safari=15.4", Gap)?;
    let important = ".x { background-color: color-mix(in srgb, red, white) !important }";
    assert_case(
        &format!("{base} {query} {{ {important} }}"),
        "safari=15.4",
        Gap,
    )?;
    assert_case(
        &format!(".x {{ background-color: #123 !important }} {query} {{ {important} }}"),
        "safari=15.4",
        Accepted,
    )?;
    Ok(())
}

#[test]
fn nested_rules_cannot_borrow_a_top_level_guarded_base() -> Result<(), String> {
    let base = ".x { color: red }";
    let query = "@supports (color: light-dark(black, white))";
    let rule = ".x { color: light-dark(black, white) }";
    for css in [
        format!("{base} {query} {{ .parent {{ {rule} }} }}"),
        format!("{base} {query} {{ @media print {{ {rule} }} }}"),
        format!("{base} @media print {{ {query} {{ {rule} }} }}"),
        format!("{base} {query} {{ {query} {{ {rule} }} }}"),
    ] {
        assert_case(&css, "safari=17.2", Expected::Gap)?;
    }
    assert_case(
        &format!("@media print {{ {base} {query} {{ {rule} }} }}"),
        "safari=17.2",
        Expected::Accepted,
    )
}

use std::{
    ffi::OsStr,
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

use serde_json::{Value, json};

const CLEAN: &[u8] = include_bytes!("../../../examples/wp0/clean.css");
const ERROR: &[u8] = include_bytes!("../../../examples/wp0/violating.css");
const IMPORT: &[u8] = include_bytes!("../../../examples/wp0/incomplete.css");
const SOURCE_LIMIT: usize = 512 * 1024;

struct Scope(PathBuf);

impl Scope {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "cssassay scope {}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn write(&self, name: &str, bytes: &[u8]) {
        fs::write(self.0.join(name), bytes).unwrap();
    }

    fn check(&self, paths: impl IntoIterator<Item = impl AsRef<OsStr>>, exit: i32) -> Value {
        let output = Command::new(env!("CARGO_BIN_EXE_cssassay"))
            .current_dir(&self.0)
            .args(["check", "--json"])
            .args(paths)
            .output()
            .unwrap();
        assert!(
            output.stderr.is_empty(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let receipt: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(output.status.code(), Some(exit), "{receipt}");
        assert_eq!(
            receipt["verdict"],
            ["Pass", "Fail", "Inconclusive"][exit as usize]
        );
        assert_eq!(receipt["toolError"], Value::Null);
        receipt
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            assert!(
                std::thread::panicking(),
                "Cannot remove {:?}: {error}",
                self.0
            );
        }
    }
}

#[test]
fn cli_scope_deduplicates_canonical_files_and_distinguishes_explicit_non_css() {
    let scope = Scope::new();
    fs::create_dir(scope.0.join("sub")).unwrap();
    scope.write("sub/été.CSS", CLEAN);
    scope.write("notes.txt", ERROR);
    let once = scope.check(["sub/été.CSS"], 0);
    assert_eq!(once["sources"][0]["path"], "sub/été.CSS");
    assert_eq!(once["sources"].as_array().unwrap().len(), 1);
    assert_eq!(
        scope.check([".", "sub", "./sub/été.CSS", "sub/../sub/été.CSS"], 0),
        once
    );
    let explicit = scope.check(["notes.txt", "."], 2);
    assert_eq!(explicit["sources"], once["sources"]);
    assert_eq!(explicit["missingEvidence"][0]["path"], "notes.txt");
    assert_eq!(explicit["findings"], json!([]));
}

#[cfg(unix)]
#[test]
fn cli_scope_keeps_distinct_non_utf8_names_and_hard_links() {
    use std::os::unix::ffi::OsStrExt;

    let scope = Scope::new();
    scope.write("valid.css", CLEAN);
    fs::hard_link(scope.0.join("valid.css"), scope.0.join("hard.css")).unwrap();
    for name in [b"bad-\xff.css", b"bad-\xfe.css"] {
        fs::write(scope.0.join(OsStr::from_bytes(name)), ERROR).unwrap();
    }
    let receipt = scope.check(["."], 2);
    let sources = receipt["sources"].as_array().unwrap();
    assert_eq!(sources.len(), 2);
    assert_eq!(sources[0]["path"], "hard.css");
    assert_eq!(sources[1]["path"], "valid.css");
    assert_eq!(sources[0]["sha256"], sources[1]["sha256"]);
    let gaps = receipt["missingEvidence"].as_array().unwrap();
    assert_eq!(gaps.len(), 2);
    assert_ne!(gaps[0]["path"], gaps[1]["path"]);
    for gap in gaps {
        assert!(gap["reason"].as_str().unwrap().contains("UTF-8"));
        assert!(!gap["path"].as_str().unwrap().contains('\u{fffd}'));
    }
}

#[cfg(unix)]
#[test]
fn cli_scope_rejects_links_in_roots_components_and_directory_entries() {
    use std::os::unix::fs::symlink;

    let scope = Scope::new();
    fs::create_dir(scope.0.join("real")).unwrap();
    scope.write("real/item.css", ERROR);
    symlink("real", scope.0.join("alias")).unwrap();
    symlink("real/item.css", scope.0.join("leaf.css")).unwrap();
    symlink("gone", scope.0.join("dangling.css")).unwrap();
    symlink(".", scope.0.join("cycle")).unwrap();
    for path in [
        "leaf.css",
        "dangling.css",
        "alias",
        "alias/",
        "alias/.",
        "alias/item.css",
        "alias/../real/item.css",
        "cycle/item.css",
    ] {
        let receipt = scope.check([path], 2);
        assert_eq!(receipt["sources"], json!([]), "{path}");
        let gaps = receipt["missingEvidence"].as_array().unwrap();
        assert_eq!(gaps.len(), 1, "{path}");
        assert_eq!(gaps[0]["path"], path);
        assert!(
            gaps[0]["reason"]
                .as_str()
                .unwrap()
                .contains("symbolic link")
        );
    }
    let tree = scope.check(["."], 1);
    assert_eq!(tree["missingEvidence"].as_array().unwrap().len(), 4);
    assert_eq!(tree["sources"].as_array().unwrap().len(), 1);
    assert_eq!(tree["findings"][0]["path"], "real/item.css");
}

#[test]
fn cli_scope_preserves_known_errors_with_unreadable_and_non_utf8_sources() {
    let scope = Scope::new();
    let empty = scope.check(["."], 2);
    assert_eq!(empty["sources"], json!([]));
    assert_eq!(empty["missingEvidence"][0]["path"], ".");
    scope.write("bad.css", &[0xf0, 0x9f]);
    let gaps = scope.check(["bad.css", "absent.css", "./bad.css"], 2);
    assert_eq!(gaps["sources"], json!([]));
    let missing = gaps["missingEvidence"].as_array().unwrap();
    assert_eq!(missing.len(), 2);
    assert_eq!(missing[0]["path"], "absent.css");
    assert_eq!(
        missing[1],
        json!({"path":"bad.css","location":null,"reason":"The stylesheet is not valid UTF-8."})
    );
    scope.write("error.css", ERROR);
    let mixed = scope.check(["absent.css", "."], 1);
    assert_eq!(mixed["missingEvidence"], gaps["missingEvidence"]);
    assert_eq!(mixed["findings"][0]["rule"], "legacy-browser-syntax");
}

#[test]
fn cli_scope_observes_depth_32_and_reports_the_next_level() {
    let scope = Scope::new();
    let parent = "d/".repeat(31);
    fs::create_dir_all(scope.0.join(format!("{parent}d"))).unwrap();
    let inside = format!("{parent}a.css");
    let outside = format!("{parent}d/b.css");
    scope.write(&inside, CLEAN);
    scope.write(&outside, ERROR);
    let receipt = scope.check(["."], 2);
    assert_eq!(receipt["sources"].as_array().unwrap().len(), 1);
    assert_eq!(receipt["sources"][0]["path"], inside);
    assert_eq!(receipt["missingEvidence"][0]["path"], outside);
    assert_eq!(scope.check([&outside], 1)["findings"][0]["path"], outside);
}

#[test]
fn cli_scope_overlapping_roots_reconcile_depth_in_both_orders() {
    let scope = Scope::new();
    let parent = format!("a/{}", "d/".repeat(31));
    fs::create_dir_all(scope.0.join(&parent)).unwrap();
    let file = format!("{parent}item.css");
    scope.write(&file, CLEAN);

    let narrow = scope.check(["a"], 0);
    assert_eq!(narrow["sources"].as_array().unwrap().len(), 1);
    assert_eq!(narrow["sources"][0]["path"], file);
    assert_eq!(narrow["missingEvidence"], json!([]));
    let broad = scope.check(["."], 2);
    assert_eq!(broad["sources"], json!([]));
    assert_eq!(broad["missingEvidence"][0]["path"], file);

    assert_eq!(scope.check([".", "a"], 0), narrow);
    assert_eq!(scope.check(["a", "."], 0), narrow);
    assert_eq!(scope.check([".", &file], 0), narrow);
    // A relative file can sort before the absolute directory that hits the cutoff.
    let direct = PathBuf::from(".").join(&file);
    assert_eq!(scope.check([&direct, &scope.0], 0), narrow);
}

#[cfg(unix)]
#[test]
fn cli_scope_overlapping_roots_keep_link_rejection_without_a_depth_gap() {
    use std::os::unix::fs::symlink;

    let scope = Scope::new();
    let parent = format!("a/{}", "d/".repeat(31));
    fs::create_dir_all(scope.0.join(&parent)).unwrap();
    let link = format!("{parent}link.css");
    symlink("unavailable.css", scope.0.join(&link)).unwrap();
    scope.write(&format!("{parent}bad.css"), &[0xff]);

    let narrow = scope.check(["a"], 2);
    let gaps = narrow["missingEvidence"].as_array().unwrap();
    assert_eq!(gaps.len(), 2);
    assert!(gaps[0]["reason"].as_str().unwrap().contains("UTF-8"));
    assert_eq!(gaps[1]["path"], link);
    assert!(
        gaps[1]["reason"]
            .as_str()
            .unwrap()
            .contains("symbolic link")
    );
    assert_eq!(narrow["sources"], json!([]));
    assert_eq!(scope.check([".", "a"], 2), narrow);
    assert_eq!(scope.check(["a", "."], 2), narrow);

    // An explicit link can sort before or after the root that reaches the cutoff.
    let direct = PathBuf::from(".").join(&link);
    let early = scope.check([&direct, &scope.0], 2);
    let late = scope.check([&PathBuf::from("."), &direct], 2);
    assert_eq!(early, late);
    let direct_gaps = late["missingEvidence"].as_array().unwrap();
    assert_eq!(direct_gaps.len(), 2);
    assert!(
        direct_gaps
            .iter()
            .any(|gap| gap["reason"] == gaps[1]["reason"])
    );
    assert!(
        direct_gaps
            .iter()
            .any(|gap| gap["reason"].as_str().unwrap().contains("traversal limit"))
    );
}

#[test]
fn cli_scope_overlapping_roots_retain_unreached_siblings_and_real_gaps() {
    let scope = Scope::new();
    let parent = format!("a/{}", "d/".repeat(31));
    fs::create_dir_all(scope.0.join(&parent)).unwrap();
    let import = format!("{parent}main.css");
    let other = format!("{parent}other.css");
    scope.write(&import, IMPORT);
    scope.write(&other, ERROR);

    let partial = scope.check([".", &import], 2);
    let gaps = partial["missingEvidence"].as_array().unwrap();
    assert_eq!(gaps.len(), 2);
    assert_eq!(gaps[0]["path"], import);
    assert_eq!(gaps[0]["location"], json!({"line":1,"column":1}));
    assert_eq!(gaps[1]["path"], other);
    assert_eq!(gaps[1]["location"], Value::Null);

    let both = scope.check([".", "a"], 1);
    assert_eq!(both, scope.check(["a"], 1));
    assert_eq!(both["findings"][0]["path"], other);
    assert_eq!(both["missingEvidence"], json!([gaps[0]]));
}

#[test]
fn cli_scope_overlapping_roots_move_the_cutoff_to_unseen_children() {
    let scope = Scope::new();
    let parent = format!("a/{}", "d/".repeat(31));
    let dir = format!("{parent}sub");
    fs::create_dir_all(scope.0.join(&dir)).unwrap();
    let file = format!("{dir}/item.css");
    scope.write(&file, CLEAN);
    scope.write(&format!("{parent}notes.txt"), ERROR);
    scope.write(&format!("{parent}bad.css"), &[0xff]);

    let partial = scope.check([".", "a"], 2);
    assert_eq!(partial, scope.check(["a"], 2));
    let gaps = partial["missingEvidence"].as_array().unwrap();
    assert_eq!(gaps.len(), 2);
    assert!(gaps[0]["reason"].as_str().unwrap().contains("UTF-8"));
    assert_eq!(gaps[1]["path"], file);
    let deeper = scope.check([".", "a", &dir], 2);
    assert_eq!(deeper["sources"][0]["path"], file);
    assert_eq!(deeper["missingEvidence"], json!([gaps[0]]));
}

#[test]
fn cli_scope_source_limit_counts_original_bytes() {
    let scope = Scope::new();
    let mut bytes = CLEAN.to_vec();
    bytes.resize(SOURCE_LIMIT, b' ');
    scope.write("exact.css", &bytes);
    bytes.push(b' ');
    scope.write("over.css", &bytes);
    let accepted = scope.check(["exact.css"], 0);
    assert_eq!(accepted["sources"][0]["bytes"], SOURCE_LIMIT);
    let partial = scope.check(["."], 2);
    assert_eq!(partial["sources"], accepted["sources"]);
    assert_eq!(partial["missingEvidence"][0]["path"], "over.css");
}

#[test]
fn cli_scope_total_limit_is_independent_of_argument_order() {
    let scope = Scope::new();
    fs::create_dir(scope.0.join("a")).unwrap();
    let mut full = CLEAN.to_vec();
    full.resize(SOURCE_LIMIT, b' ');
    for i in 0..64 {
        scope.write(&format!("a/{i:02}.css"), &full);
    }
    scope.write("z.css", b" ");
    let first = scope.check(["a", "a/00.css", "z.css"], 2);
    assert_eq!(first["sources"].as_array().unwrap().len(), 64);
    assert_eq!(first["missingEvidence"].as_array().unwrap().len(), 1);
    assert_eq!(first["missingEvidence"][0]["path"], "z.css");
    assert!(
        first["missingEvidence"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("byte budget")
    );
    assert_eq!(scope.check(["z.css", "a/00.css", "a"], 2), first);
}

#[test]
fn cli_scope_imports_remain_unresolved_even_with_a_matching_sibling() {
    let scope = Scope::new();
    scope.write("main.css", IMPORT);
    scope.write("missing.css", ERROR);
    let only = scope.check(["main.css"], 2);
    assert_eq!(only["sources"].as_array().unwrap().len(), 1);
    let gap = &only["missingEvidence"][0];
    assert_eq!(gap["path"], "main.css");
    assert_eq!(gap["location"], json!({"line":1,"column":1}));
    assert!(
        gap["reason"]
            .as_str()
            .unwrap()
            .starts_with("Imported CSS was not resolved.")
    );
    let both = scope.check(["."], 1);
    assert_eq!(both["missingEvidence"], only["missingEvidence"]);
    assert_eq!(both["findings"][0]["path"], "missing.css");
}

#[cfg(unix)]
#[test]
fn cli_scope_duplicate_roots_do_not_consume_the_entry_budget() {
    let scope = Scope::new();
    scope.write("a.css", CLEAN);
    let once = scope.check(["."], 0);
    assert_eq!(scope.check(std::iter::repeat_n(".", 10_001), 0), once);
}

#[test]
fn cli_scope_entry_limit_reports_a_directory_instead_of_an_arbitrary_subset() {
    let scope = Scope::new();
    scope.write("a.css", CLEAN);
    for i in 0..9_998 {
        scope.write(&format!("{i}.txt"), &[]);
    }
    let exact = scope.check(["."], 0);
    assert_eq!(exact["sources"].as_array().unwrap().len(), 1);
    assert_eq!(scope.check([".", "./", "a.css"], 0), exact);
    scope.write("extra.txt", &[]);
    let over = scope.check(["."], 2);
    assert_eq!(over["sources"], json!([]));
    assert_eq!(over["missingEvidence"][0]["path"], ".");
    assert!(
        over["missingEvidence"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("traversal budget")
    );
}

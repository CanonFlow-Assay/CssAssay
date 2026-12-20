use std::{
    fs, io,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn cli_scopes_sources_and_keeps_known_failures_with_unreadable_input() {
    let name = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let scope = std::env::temp_dir().join(format!("cssassay-native-{}-{name}", std::process::id()));
    fs::create_dir(&scope).unwrap();
    fs::write(
        scope.join("été.css"),
        ".card {\r\n  display: -ms-grid;\r\n}\r\n",
    )
    .unwrap();
    fs::write(scope.join("broken.css"), [0xff]).unwrap();
    fs::write(scope.join("ignore.txt"), "ignored").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_cssassay"))
        .current_dir(&scope)
        .args(["check", ".", "./été.css", "--json"])
        .output()
        .unwrap();
    fs::remove_dir_all(&scope).unwrap();

    assert_eq!(output.status.code(), Some(1));
    let receipt: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(receipt["verdict"], "Fail");
    assert_eq!(receipt["sources"].as_array().unwrap().len(), 1);
    assert_eq!(receipt["sources"][0]["path"], "été.css");
    assert_eq!(receipt["findings"][0]["location"]["line"], 2);
    assert_eq!(receipt["missingEvidence"].as_array().unwrap().len(), 1);
}

#[test]
fn cli_catalogue_and_invalid_target_have_distinct_exits() {
    let binary = env!("CARGO_BIN_EXE_cssassay");
    let catalog = Command::new(binary)
        .args(["catalog", "--json"])
        .output()
        .unwrap();
    assert!(catalog.status.success());
    let entries: Vec<serde_json::Value> = serde_json::from_slice(&catalog.stdout).unwrap();
    assert_eq!(entries.len(), 13);
    let invalid = Command::new(binary)
        .args(["check", ".", "--target", "safari=0"])
        .output()
        .unwrap();
    assert_eq!(invalid.status.code(), Some(64));
}

#[test]
fn cli_broken_diagnostic_pipe_preserves_the_exit_code() -> io::Result<()> {
    let broken_pipe = || -> io::Result<io::PipeWriter> {
        let (reader, writer) = io::pipe()?;
        drop(reader);
        Ok(writer)
    };
    let binary = env!("CARGO_BIN_EXE_cssassay");
    for args in [
        &["check", ".", "--target", "safari=0", "--json"][..],
        &["explain", "unknown-rule"],
    ] {
        let output = Command::new(binary)
            .args(args)
            .stderr(broken_pipe()?)
            .output()?;
        assert_eq!(output.status.code(), Some(64), "{args:?}");
        assert!(output.stdout.is_empty());
    }
    let status = Command::new(binary)
        .arg("doctor")
        .stdout(broken_pipe()?)
        .stderr(broken_pipe()?)
        .status()?;
    assert_eq!(status.code(), Some(3));
    Ok(())
}

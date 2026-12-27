use std::process::Command;

#[test]
fn readme_example_is_valid_turch() {
    // Normalize line endings: a Windows checkout may convert README.md to
    // CRLF, which would hide the "```turch\n" fence from the search below.
    let readme = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"))
        .expect("README should be readable")
        .replace("\r\n", "\n");
    let start = readme
        .find("```turch\n")
        .expect("README should contain a turch block")
        + "```turch\n".len();
    let end = readme[start..]
        .find("```")
        .expect("README turch block should be closed");
    let source = &readme[start..start + end];

    let mut output = Vec::new();
    turch::run_source(source, &mut output).expect("README example should run");
    assert_eq!(String::from_utf8(output).unwrap(), "Hello, TURCH\n720\n9\n");
}

#[test]
fn changelog_declares_the_current_version() {
    let changelog = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/CHANGELOG.md"))
        .expect("CHANGELOG should be readable");
    let expected = format!("## {} — ", turch::VERSION);
    assert!(
        changelog.contains(&expected),
        "CHANGELOG must contain a heading for version {}",
        turch::VERSION
    );
}

#[test]
fn release_binary_reports_matching_version() {
    // Only meaningful when the release binary has been built; the debug test
    // binary is covered by tests/cli.rs.
    let release = concat!(env!("CARGO_MANIFEST_DIR"), "/target/release/turch");
    let release_exe = format!("{release}.exe");
    let binary = if std::path::Path::new(&release_exe).exists() {
        release_exe
    } else if std::path::Path::new(release).exists() {
        release.to_string()
    } else {
        return;
    };

    let output = Command::new(binary)
        .arg("version")
        .output()
        .expect("release binary should run");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        format!("turch {}", turch::VERSION)
    );
}

//! Runs the end-to-end combination programs in
//! `tests/integration/language_combinations/`.
//!
//! Each `*.main.turch` file is a complete program (it may import sibling
//! modules). Its expected output is written as trailing `// expect: <line>`
//! comments, which are ordinary TURCH comments and do not affect execution.

use std::fs;
use std::path::{Path, PathBuf};

use turch::run_file;

fn combinations_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/integration/language_combinations")
}

/// Execute one program and return its output lines.
fn execute(path: &Path) -> Vec<String> {
    let mut output = Vec::new();
    run_file(path, &mut output).unwrap_or_else(|diagnostics| {
        let source = fs::read_to_string(path).unwrap();
        let rendered: String = diagnostics
            .iter()
            .map(|diagnostic| diagnostic.render(&path.display().to_string(), &source))
            .collect();
        panic!("{} failed:\n{rendered}", path.display());
    });
    String::from_utf8(output)
        .unwrap()
        .replace("\r\n", "\n")
        .lines()
        .map(str::to_owned)
        .collect()
}

/// Expected lines from trailing `// expect: ...` comments.
fn expected(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter_map(|line| line.trim().strip_prefix("// expect: "))
        .map(str::to_owned)
        .collect()
}

#[test]
fn combination_programs_run_with_expected_output() {
    let mut files: Vec<PathBuf> = fs::read_dir(combinations_dir())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().ends_with(".main.turch"))
                .unwrap_or(false)
        })
        .collect();
    files.sort();
    assert!(files.len() >= 6, "expected several combination programs");

    for path in files {
        let actual = execute(&path);
        let expected = expected(&path);
        assert!(
            !expected.is_empty(),
            "{} has no expectations",
            path.display()
        );
        assert_eq!(actual, expected, "output mismatch in {}", path.display());
    }
}

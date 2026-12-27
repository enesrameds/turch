use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

struct TempSource {
    path: PathBuf,
}

impl TempSource {
    fn new(contents: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "turch_cli_test_{}_{}.turch",
            std::process::id(),
            id
        ));
        fs::write(&path, contents).expect("temporary source should be writable");
        Self { path }
    }
}

impl Drop for TempSource {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn turch(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_turch"))
        .args(args)
        .output()
        .expect("turch binary should run")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).replace("\r\n", "\n")
}

#[test]
fn no_arguments_prints_help_successfully() {
    let output = turch(&[]);
    assert_eq!(output.status.code(), Some(0));
    assert!(stdout(&output).contains("Usage:"));
    assert!(stdout(&output).contains("run [--vm] <file>"));
}

#[test]
fn help_and_version_commands_work() {
    let help = turch(&["help"]);
    assert_eq!(help.status.code(), Some(0));
    assert!(stdout(&help).contains(&format!("TURCH {}", turch::VERSION)));

    let version = turch(&["version"]);
    assert_eq!(version.status.code(), Some(0));
    assert_eq!(stdout(&version), format!("turch {}\n", turch::VERSION));

    let flag = turch(&["--version"]);
    assert_eq!(flag.status.code(), Some(0));
    assert_eq!(stdout(&flag), format!("turch {}\n", turch::VERSION));
}

#[test]
fn run_executes_a_source_file() {
    let source = TempSource::new("fn square(n: Int) -> Int { return n * n }\nprint(square(9))\n");
    let output = turch(&["run", source.path.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "81\n");
    assert_eq!(stderr(&output), "");
}

#[test]
fn check_validates_without_executing() {
    let source = TempSource::new("print(\"should not run\")\n");
    let output = turch(&["check", source.path.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0));
    let text = stdout(&output);
    assert!(text.contains("no issues found"));
    assert!(!text.contains("should not run"));
}

#[test]
fn check_reports_type_errors_with_exit_code_one() {
    let source = TempSource::new("let x: Int = \"no\"\n");
    let output = turch(&["check", source.path.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("error[E0202]"));
    assert!(stderr(&output).contains("-->"));
    assert!(stdout(&output).is_empty());
}

#[test]
fn run_reports_source_errors_with_exit_code_one() {
    let source = TempSource::new("print(missing)\n");
    let output = turch(&["run", source.path.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("error[E0201]: Undefined variable `missing`"));
    assert!(stderr(&output).contains("print(missing)"));
}

#[test]
fn run_reports_runtime_errors_with_exit_code_one() {
    let source = TempSource::new("print(\"before\")\nprint(1 / 0)\n");
    let output = turch(&["run", source.path.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "before\n");
    assert!(stderr(&output).contains("error[E0301]: Division by zero"));
}

#[test]
fn missing_file_is_an_operational_error() {
    let output = turch(&["run", "definitely-missing-turch-file.turch"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("could not read"));
}

#[test]
fn invalid_commands_and_arguments_exit_with_two() {
    let unknown = turch(&["compile"]);
    assert_eq!(unknown.status.code(), Some(2));
    assert!(stderr(&unknown).contains("Unknown command `compile`"));
    // The message points at help instead of a list that can go stale
    // (Lab finding LAB-LIVE-011).
    assert!(
        stderr(&unknown).contains("turch help"),
        "{}",
        stderr(&unknown)
    );

    let missing_file = turch(&["run"]);
    assert_eq!(missing_file.status.code(), Some(2));
    assert!(stderr(&missing_file).contains("requires a source file"));

    let extra = turch(&["version", "extra"]);
    assert_eq!(extra.status.code(), Some(2));
    assert!(stderr(&extra).contains("does not take arguments"));
}

#[test]
fn deep_recursion_is_a_diagnostic_not_a_stack_overflow() {
    // Lab finding LAB50-002: the CLI must report E0303, not crash.
    let source =
        TempSource::new("fn down(n: Int) -> Int {\n    return down(n + 1)\n}\nprint(down(0))\n");
    let output = turch(&["run", &source.path.to_string_lossy()]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(stderr(&output).contains("E0303"), "{}", stderr(&output));
}

#[test]
fn help_lists_every_command() {
    // Lab finding LAB50-011: eight supported commands were missing.
    let output = turch(&["help"]);
    assert_eq!(output.status.code(), Some(0));
    let text = stdout(&output);
    for command in [
        "run", "check", "build", "test", "fmt", "lint", "native", "repl", "lsp", "debug",
        "polyglot", "bridge", "deps", "clean", "doc", "backends", "version", "help",
    ] {
        assert!(text.contains(command), "help omits `{command}`:\n{text}");
    }
}

#[test]
fn every_listed_command_is_dispatched() {
    // Safe commands (no stdin use) must not be "Unknown command".
    for command in [
        "run", "check", "build", "test", "fmt", "lint", "native", "debug", "polyglot", "deps",
        "clean", "doc", "backends", "version",
    ] {
        let output = turch(&[command]);
        let errors = stderr(&output);
        assert!(
            !errors.contains("Unknown command"),
            "`{command}` is listed but not dispatched: {errors}"
        );
    }
}

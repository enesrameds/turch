//! Makes skipped runtime layers visible (Lab finding LAB50-009).
//!
//! Many integration tests return early when Node, Python, tsc, or gcc is not
//! installed; a harness records that as `ok`. This test reports the missing
//! toolchains loudly and, when `TURCH_REQUIRE_TOOLCHAINS` is set (CI), fails
//! instead of skipping so a layer cannot silently disappear.

use std::process::Command;

fn available(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

#[test]
fn required_toolchains_are_available() {
    let mut missing = Vec::new();
    if !available("node", &["--version"]) {
        missing.push("node");
    }
    // Windows has no spawnable `python` in some setups; `PYTHON` is honored.
    let python = std::env::var("PYTHON").unwrap_or_else(|_| "python".to_owned());
    if !available(&python, &["--version"]) {
        missing.push("python");
    }
    if !available("gcc", &["--version"]) {
        missing.push("gcc");
    }
    // `tsc` is a .cmd shim on Windows.
    let tsc = if cfg!(windows) {
        available("cmd", &["/C", "tsc", "--version"])
    } else {
        available("tsc", &["--version"])
    };
    if !tsc {
        missing.push("tsc");
    }

    if missing.is_empty() {
        return;
    }
    let message = format!("missing toolchains: {}", missing.join(", "));
    if std::env::var("TURCH_REQUIRE_TOOLCHAINS").is_ok() {
        panic!("{message} (TURCH_REQUIRE_TOOLCHAINS is set)");
    }
    eprintln!("SKIP: {message} - layers gated on them reported ok without running");
}

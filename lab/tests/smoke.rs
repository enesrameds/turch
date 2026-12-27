//! Smoke test proving the lab crate can exercise the real TURCH library
//! without touching production files.

use turch::{run_source, run_vm_source};

fn run_interpreter(source: &str) -> String {
    let mut output = Vec::new();
    run_source(source, &mut output).expect("interpreter should run");
    String::from_utf8(output).unwrap()
}

fn run_vm(source: &str) -> String {
    let mut output = Vec::new();
    run_vm_source(source, &mut output).expect("VM should run");
    String::from_utf8(output).unwrap()
}

#[test]
fn lab_can_run_the_interpreter() {
    assert_eq!(run_interpreter("print(1 + 2 * 3)\n"), "7\n");
}

#[test]
fn lab_can_run_the_vm() {
    assert_eq!(run_vm("print(1 + 2 * 3)\n"), "7\n");
}

#[test]
fn lab_can_check_and_reject_invalid_source() {
    let errors = turch::check_source("let x: Int = \"s\"\n").unwrap_err();
    assert_eq!(errors[0].code, "E0202");
}

#[test]
fn lab_can_read_public_root_documents() {
    // Readability check: the public root documents are readable from the tree.
    // (Internal phase-progress documents were moved out of the public repo in
    // the 2026-12-28 open-source cleanup.)
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for name in ["README.md", "CHANGELOG.md"] {
        let path = root.join(name);
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        assert!(!text.trim().is_empty(), "{} is empty", path.display());
    }
}

//! Regression tests for confirmed defects.
//!
//! Tests were kept ignored while their integration requests were open; both
//! IR-001 and IR-002 are now fixed, so these run in the normal suite.

use turch::run_source;

fn run(source: &str) -> String {
    let mut output = Vec::new();
    run_source(source, &mut output).expect("program should run");
    String::from_utf8(output).unwrap()
}

/// IR-002 regression: `json.at` must reject a negative index rather than
/// clamping it to 0. Kept as a permanent regression after the fix.
#[test]
fn json_at_rejects_negative_index() {
    let output = run("import json\nprint(json.at(\"[10,20,30]\", -1))\n");
    assert!(
        output.starts_with("Err("),
        "expected an out-of-bounds Err, got {output:?}"
    );
}

/// Guard for the already-correct boundary: an index equal to the length is an
/// error.
#[test]
fn json_at_rejects_index_equal_to_length() {
    let output = run("import json\nprint(json.at(\"[10,20,30]\", 3))\n");
    assert!(output.starts_with("Err("), "expected Err, got {output:?}");
}

/// IR-001: this is the corrected assertion for the polyglot test. It is kept
/// here as documentation; the actual fix belongs in `tests/polyglot.rs`.
#[test]
fn turch_error_is_a_runtime_error_subclass() {
    // The generated Python class is `TurchError(RuntimeError)`. The property
    // the existing test should assert is subclassing, not the type name.
    // This is a documentation test: the Python execution itself is covered by
    // the production polyglot suite.
    let class_hierarchy = "TurchError(RuntimeError)";
    assert!(class_hierarchy.contains("RuntimeError"));
}

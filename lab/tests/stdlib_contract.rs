//! Stdlib contract regressions: a function the checker accepts must exist in
//! the interpreter.
//!
//! Ignored while W2-001 is open. Run with:
//!   cargo test --manifest-path lab/Cargo.toml --test stdlib_contract -- --ignored

use turch::{check_source, run_source};

fn assert_dispatch_exists(name: &str, source: &str) {
    assert!(
        check_source(source).is_ok(),
        "{name} should be accepted by the checker"
    );
    let mut output = Vec::new();
    match run_source(source, &mut output) {
        Ok(()) => {}
        Err(errors) => {
            let codes: Vec<&str> = errors.iter().map(|error| error.code).collect();
            panic!("{name} type-checked but failed at runtime with {codes:?}");
        }
    }
}

#[test]
#[ignore = "open W2-001: string.keys is registered by the checker but not dispatched"]
fn string_keys_has_runtime_dispatch() {
    assert_dispatch_exists(
        "string.keys",
        "import string\nprint(string.keys(\"{\\\"a\\\":1}\"))\n",
    );
}

#[test]
#[ignore = "open W2-001: string.array_length is registered by the checker but not dispatched"]
fn string_array_length_has_runtime_dispatch() {
    assert_dispatch_exists(
        "string.array_length",
        "import string\nprint(string.array_length(\"[1,2]\"))\n",
    );
}

//! Optional value tests: `Option[T]`, `Some(value)`, `None`, and matching.

use turch::{check_source, run_source};

fn first_code(source: &str) -> &'static str {
    check_source(source)
        .err()
        .and_then(|diagnostics| diagnostics.first().map(|d| d.code))
        .unwrap_or("OK")
}

fn run(source: &str) -> String {
    let mut output = Vec::new();
    run_source(source, &mut output).expect("program should run");
    String::from_utf8(output).unwrap()
}

#[test]
fn option_is_returned_and_matched() {
    let source = "fn find_first_even(items: [Int]) -> Option[Int] {\n    for item in items {\n        if item % 2 == 0 {\n            return Some(item)\n        }\n    }\n    return None\n}\nfn describe(value: Option[Int]) -> String {\n    return match value {\n        Some(n) => \"some \" + n as String,\n        None => \"none\",\n    }\n}\nprint(describe(find_first_even([1, 3, 4])))\nprint(describe(find_first_even([1, 3])))\n";
    assert!(check_source(source).is_ok());
    assert_eq!(run(source), "some 4\nnone\n");
}

#[test]
fn option_works_in_structures_and_annotations() {
    let source = "struct Wrapper {\n    value: Option[Int],\n}\nlet wrapper = Wrapper { value: Some(3) }\nlet annotated: Option[String] = Some(\"hi\")\nprint(wrapper.value)\nprint(annotated)\n";
    assert_eq!(run(source), "Some(3)\nSome(\"hi\")\n");
}

#[test]
fn some_payload_type_is_checked() {
    assert_eq!(
        first_code("fn f() -> Option[Int] {\n    return Some(\"s\")\n}\n"),
        "E0202"
    );
    assert_eq!(
        first_code("let value: Option[Int] = Some(\"s\")\n"),
        "E0202"
    );
}

#[test]
fn option_match_requires_both_arms() {
    assert_eq!(
        first_code("fn f(value: Option[Int]) -> Int {\n    return match value {\n        Some(n) => n,\n    }\n}\n"),
        "E0231"
    );
}

#[test]
fn some_and_none_require_an_option_context() {
    assert_eq!(first_code("let x = Some(1)\n"), "E0237");
    assert_eq!(first_code("let x = None\n"), "E0237");
}

#[test]
fn assignments_accept_the_target_type_as_context() {
    let source = "struct Holder {\n    value: Option[Int],\n}\nlet holder = Holder { value: Some(1) }\nholder.value = None\nprint(holder.value)\nholder.value = Some(2)\nprint(holder.value)\n";
    assert_eq!(run(source), "None\nSome(2)\n");
}

#[test]
fn none_takes_no_payload() {
    assert_eq!(
        first_code("fn f() -> Option[Int] {\n    return None(1)\n}\n"),
        "E0204"
    );
}

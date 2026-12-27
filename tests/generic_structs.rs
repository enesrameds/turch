//! Generic structure tests: `struct Box[T]`, instantiation, inference at
//! construction, nested instances, and diagnostics.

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
fn generic_struct_is_declared_and_constructed() {
    let source = "struct Box[T] {\n    value: T,\n}\nlet number = Box { value: 42 }\nprint(number.value)\nlet text = Box { value: \"hello\" }\nprint(text.value)\n";
    assert!(check_source(source).is_ok());
    assert_eq!(run(source), "42\nhello\n");
}

#[test]
fn two_type_parameters() {
    let source = "struct Pair[A, B] {\n    first: A,\n    second: B,\n}\nlet pair = Pair { first: 1, second: \"a\" }\nprint(pair.first)\nprint(pair.second)\n";
    assert_eq!(run(source), "1\na\n");
}

#[test]
fn annotated_instantiation() {
    let source = "struct Box[T] {\n    value: T,\n}\nlet annotated: Box[Int] = Box { value: 7 }\nprint(annotated.value)\n";
    assert_eq!(run(source), "7\n");
}

#[test]
fn nested_instances() {
    let source = "struct Box[T] {\n    value: T,\n}\nlet nested = Box { value: Box { value: 5 } }\nprint(nested.value.value)\n";
    assert_eq!(run(source), "5\n");
}

#[test]
fn generic_functions_can_take_and_return_instances() {
    let source = "struct Box[T] {\n    value: T,\n}\nfn unbox[T](box: Box[T]) -> T {\n    return box.value\n}\nfn wrap[T](value: T) -> Box[T] {\n    return Box { value: value }\n}\nlet number = Box { value: 42 }\nprint(unbox(number))\nprint(wrap(\"made\").value)\n";
    assert_eq!(run(source), "42\nmade\n");
}

#[test]
fn instances_of_different_arguments_are_different_types() {
    assert_eq!(
        first_code(
            "struct Box[T] {\n    value: T,\n}\nlet boxed: Box[Int] = Box { value: \"s\" }\n"
        ),
        "E0202"
    );
    assert_eq!(
        first_code("struct Box[T] {\n    value: T,\n}\nfn wants_int(box: Box[Int]) -> Int { return box.value }\nlet text = Box { value: \"s\" }\nprint(wants_int(text))\n"),
        "E0202"
    );
}

#[test]
fn field_access_mismatch_is_caught() {
    assert_eq!(
        first_code("struct Box[T] {\n    value: T,\n}\nlet b = Box { value: 1 }\nlet s: String = b.value\n"),
        "E0202"
    );
}

#[test]
fn bare_struct_name_needs_type_arguments() {
    assert_eq!(
        first_code("struct Box[T] {\n    value: T,\n}\nlet b: Box = Box { value: 1 }\n"),
        "E0254"
    );
}

#[test]
fn wrong_type_argument_count_is_reported() {
    assert_eq!(
        first_code(
            "struct Box[T] {\n    value: T,\n}\nlet b: Box[Int, String] = Box { value: 1 }\n"
        ),
        "E0255"
    );
}

#[test]
fn unknown_generic_type_is_reported() {
    assert_eq!(first_code("let b: Missing[Int] = 1\n"), "E0219");
}

#[test]
fn uninferable_struct_parameter_is_reported() {
    // A field that does not mention T cannot determine it.
    assert_eq!(
        first_code("struct Holder[T] {\n    count: Int,\n}\nlet h = Holder { count: 1 }\n"),
        "E0243"
    );
}

#[test]
fn generic_struct_methods_are_not_supported_yet() {
    // `impl` on a generic structure cannot name its type parameters, so the
    // bare `self` type is rejected.
    let source = "struct Box[T] {\n    value: T,\n}\ntrait Show {\n    fn show(self) -> Int\n}\nimpl Show for Box {\n    fn show(self) -> Int { return 1 }\n}\n";
    assert_ne!(first_code(source), "OK");
}

#[test]
fn nested_generic_argument_mismatch() {
    assert_eq!(
        first_code("struct Box[T] {\n    value: T,\n}\nlet b: Box[Box[Int]] = Box { value: Box { value: \"s\" } }\n"),
        "E0202"
    );
}

#[test]
fn duplicate_structure_type_parameters_are_rejected() {
    // Lab finding LAB-LIVE-010: functions rejected `[T, T]`, structures did not.
    assert_eq!(
        first_code("struct Box[T, T] {\n    value: T,\n}\n"),
        "E0209"
    );
}

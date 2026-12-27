//! Generic function tests: declaration, inference at call sites, diagnostics,
//! and interpreter/VM parity.

use turch::{check_source, run_source, run_vm_source};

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
fn identity_instantiates_per_call_site() {
    let source = "fn identity[T](value: T) -> T {\n    return value\n}\nprint(identity(42))\nprint(identity(\"text\"))\nprint(identity(true))\n";
    assert!(check_source(source).is_ok());
    assert_eq!(run(source), "42\ntext\ntrue\n");
}

#[test]
fn multiple_type_parameters() {
    let source = "fn first[A, B](a: A, b: B) -> A {\n    return a\n}\nprint(first(1, \"x\"))\nprint(first(\"y\", 2.5))\n";
    assert!(check_source(source).is_ok());
    assert_eq!(run(source), "1\ny\n");
}

#[test]
fn generic_parameter_accepts_a_structure() {
    let source = "struct P { x: Int }\nfn unwrap[T](value: T) -> T { return value }\nlet p = P { x: 7 }\nlet q = unwrap(p)\nprint(q.x)\n";
    assert!(check_source(source).is_ok());
    assert_eq!(run(source), "7\n");
}

#[test]
fn array_element_type_is_unified() {
    let source = "fn head[T](items: [T]) -> T { return items[0] }\nprint(head([1, 2, 3]))\nprint(head([\"a\", \"b\"]))\n";
    assert!(check_source(source).is_ok());
    assert_eq!(run(source), "1\na\n");
}

#[test]
fn inconsistent_parameter_is_rejected() {
    let source = "fn same[T](a: T, b: T) -> T { return a }\nprint(same(1, \"x\"))\n";
    assert_eq!(first_code(source), "E0202");
}

#[test]
fn body_cannot_operate_on_a_type_parameter() {
    let source = "fn bad[T](value: T) -> T {\n    return value + 1\n}\n";
    assert_eq!(first_code(source), "E0214");
}

#[test]
fn uninferable_type_parameter_is_reported() {
    let source = "fn make[T]() -> T {\n    return 1\n}\nprint(make())\n";
    let errors = check_source(source).unwrap_err();
    assert!(errors.iter().any(|error| error.code == "E0243"));
}

#[test]
fn duplicate_type_parameters_are_rejected() {
    let source = "fn f[T, T](a: T) -> T { return a }\n";
    assert_eq!(first_code(source), "E0209");
}

#[test]
fn generic_functions_run_in_the_vm() {
    let source = "fn identity[T](value: T) -> T {\n    return value\n}\nprint(identity(42))\n";
    let mut output = Vec::new();
    run_vm_source(source, &mut output).expect("VM should run generic functions");
    assert_eq!(String::from_utf8(output).unwrap(), "42\n");
}

#[test]
fn generic_function_as_a_value_is_limited() {
    // Documented limitation: the function-value call path does not instantiate
    // type parameters.
    let source = "fn identity[T](value: T) -> T { return value }\nlet f = identity\nprint(f(1))\n";
    assert_eq!(first_code(source), "E0202");
}

#[test]
fn generic_tuple_swap() {
    let source = "fn swap[A, B](pair: (A, B)) -> (B, A) {\n    return (pair.1, pair.0)\n}\nlet p = swap((1, \"a\"))\nprint(p.0)\nprint(p.1)\n";
    assert!(check_source(source).is_ok());
    assert_eq!(run(source), "a\n1\n");
}

#[test]
fn generic_parameter_used_in_result_and_fallback() {
    let source = "fn unwrap_or[T](r: Result[T, String], fallback: T) -> T {\n    return match r {\n        Ok(v) => v,\n        Err(e) => fallback,\n    }\n}\nfn good() -> Result[Int, String] { return Ok(5) }\nprint(unwrap_or(good(), 0))\n";
    assert!(check_source(source).is_ok());
    assert_eq!(run(source), "5\n");
}

#[test]
fn generic_arguments_must_agree_across_parameters() {
    let source =
        "fn pick[T](a: T, b: T) -> T { return b }\nprint(pick(1, 2))\nprint(pick(\"x\", \"y\"))\n";
    assert_eq!(run(source), "2\ny\n");
    assert_eq!(
        first_code("fn pick[T](a: T, b: T) -> T { return b }\nprint(pick(1, \"x\"))\n"),
        "E0202"
    );
}

#[test]
fn generic_mismatch_names_the_resolved_type_parameter() {
    let errors = check_source("fn same[T](a: T, b: T) -> T { return a }\nprint(same(1, \"x\"))\n")
        .unwrap_err();
    let message = &errors[0].message;
    assert!(message.contains("`T`"), "{message}");
    assert!(message.contains("`Int`"), "{message}");
    assert!(message.contains("`String`"), "{message}");
}

#[test]
fn mutually_recursive_functions_are_supported() {
    let source = "fn even(n: Int) -> Bool {\n    if n == 0 { return true }\n    return odd(n - 1)\n}\nfn odd(n: Int) -> Bool {\n    if n == 0 { return false }\n    return even(n - 1)\n}\nprint(even(4))\nprint(odd(4))\n";
    assert_eq!(run(source), "true\nfalse\n");
}

#[test]
fn trait_constraints_and_explicit_type_arguments_are_not_supported() {
    // Documented limits of the generic subset.
    assert_eq!(
        first_code("trait Show { fn show(self) -> String }\nfn render[T](value: T) -> String { return value.show() }\n"),
        "E0249"
    );
    assert_eq!(
        first_code("fn id[T](x: T) -> T { return x }\nprint(id[Int](1))\n"),
        "E0101"
    );
}

#[test]
fn type_parameter_shadows_a_structure_name() {
    // The type parameter wins inside the generic function.
    let source = "struct T { x: Int }\nfn id[T](value: T) -> T { return value }\nprint(id(5))\n";
    assert!(check_source(source).is_ok());
    assert_eq!(run(source), "5\n");
}

#[test]
fn constructors_infer_generic_arguments_from_the_expected_type() {
    // F-15873ddfc0 / Lab LAB-LIVE-025: Ok/Err/Some used to be rejected in
    // argument position before T was known.
    let source = "fn unwrap_or[T](r: Result[T, String], fallback: T) -> T {\n    return match r {\n        Ok(v) => v,\n        Err(e) => fallback,\n    }\n}\nfn option_or[T](o: Option[T], fallback: T) -> T {\n    return match o {\n        Some(v) => v,\n        None => fallback,\n    }\n}\nprint(unwrap_or(Ok(1), 0))\nprint(option_or(Some(2), 0))\nprint(option_or(None, 3))\n";
    assert!(
        check_source(source).is_ok(),
        "{:?}",
        check_source(source).err()
    );
    assert_eq!(run(source), "1\n2\n3\n");
}

#[test]
fn a_constructor_payload_that_disagrees_is_rejected() {
    let source = "fn same[T](r: Result[T, String], fallback: T) -> T {\n    return match r {\n        Ok(v) => v,\n        Err(e) => fallback,\n    }\n}\nprint(same(Ok(\"s\"), 0))\n";
    assert_eq!(first_code(source), "E0202");
}

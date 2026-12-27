//! Error-model tests: Result, `?` propagation, runtime diagnostics, and the
//! documented differences between the interpreter and the VM.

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
fn question_mark_propagates_through_nested_calls() {
    let source = "fn inner(x: Int) -> Result[Int, String] {\n    if x < 0 { return Err(\"negative\") }\n    return Ok(x * 2)\n}\nfn outer(x: Int) -> Result[Int, String] {\n    let doubled = inner(x)?\n    return Ok(doubled + 1)\n}\nprint(outer(5))\nprint(outer(-1))\n";
    assert_eq!(run(source), "Ok(11)\nErr(\"negative\")\n");
}

#[test]
fn question_mark_error_type_must_match() {
    let source = "fn f() -> Result[Int, Int] {\n    let x = g()?\n    return Ok(x)\n}\nfn g() -> Result[Int, String] { return Err(\"e\") }\n";
    assert_eq!(first_code(source), "E0238");
}

#[test]
fn question_mark_requires_a_result_context() {
    assert_eq!(first_code("let x = 1?\n"), "E0238");
    assert_eq!(first_code("let x = Err(\"e\")?\n"), "E0237");
}

#[test]
fn ok_and_err_require_a_result_return() {
    assert_eq!(first_code("fn f() -> Int { return Ok(1) }\n"), "E0237");
}

#[test]
fn question_mark_works_inside_a_result_closure() {
    let source = "fn make() -> fn() -> Result[Int, String] {\n    return fn() -> Result[Int, String] {\n        let x = Err(\"e\")?\n        return Ok(x)\n    }\n}\nlet f = make()\nprint(f())\n";
    assert_eq!(run(source), "Err(\"e\")\n");
}

#[test]
fn runtime_errors_keep_their_span() {
    let mut output = Vec::new();
    let errors = run_source("print(10 / 0)\n", &mut output).unwrap_err();
    assert_eq!(errors[0].code, "E0301");
    assert!(errors[0].span.is_some());
}

#[test]
fn arithmetic_runtime_errors_have_stable_codes() {
    let mut output = Vec::new();
    let errors = run_source("let x = 9223372036854775807 + 1\n", &mut output).unwrap_err();
    assert_eq!(errors[0].code, "E0302");

    let mut output = Vec::new();
    let errors = run_source("let x = 1 / 0\n", &mut output).unwrap_err();
    assert_eq!(errors[0].code, "E0301");
}

#[test]
fn io_errors_are_result_values_not_diagnostics() {
    let source = "import io\nfn read() -> Result[String, String] {\n    let content = io.read_file(\"definitely/not/a/real/file.txt\")?\n    return Ok(content)\n}\nprint(read())\n";
    let mut output = Vec::new();
    run_source(source, &mut output).expect("a missing file must not abort");
    let text = String::from_utf8(output).unwrap();
    assert!(text.starts_with("Err("), "{text}");
}

#[test]
fn annotated_arrays_provide_element_context() {
    let source = "let results: [Result[Int, String]] = [Ok(1), Err(\"bad\"), Ok(3)]\nfor r in results {\n    match r {\n        Ok(v) => print(v),\n        Err(e) => print(e),\n    }\n}\nlet options: [Option[Int]] = [Some(1), None]\nfor o in options {\n    match o {\n        Some(v) => print(v),\n        None => print(0),\n    }\n}\n";
    assert_eq!(run(source), "1\nbad\n3\n1\n0\n");

    // The element is checked against `Int`; `Ok` has no Result context there.
    assert!(
        matches!(
            first_code("let numbers: [Int] = [Ok(1)]\n"),
            "E0202" | "E0237"
        ),
        "the annotated element type must reject `Ok`"
    );
}

#[test]
fn error_context_values_keep_the_cause() {
    let source = "import error\nimport io\nimport string\n\nfn describe(path: String) -> String {\n    let file = io.read_file(path)\n    return match file {\n        Ok(text) => text,\n        Err(cause) => error.render(error.context(\"reading config\", cause)),\n    }\n}\n\nlet inner = error.context(\"inner\", \"file missing\")\nlet outer = error.context(\"outer\", error.message(inner))\nprint(error.render(inner))\nprint(error.render(outer))\nprint(error.cause(inner))\nlet described = describe(\"definitely/missing.txt\")\nprint(string.starts_with(described, \"reading config: \"))\n";
    let output = run(source);
    let mut lines = output.lines();
    assert_eq!(lines.next(), Some("inner: file missing"));
    assert_eq!(lines.next(), Some("outer: inner"));
    assert_eq!(lines.next(), Some("file missing"));
    assert_eq!(lines.next(), Some("true"));
}

#[test]
fn vm_rejects_result_values_explicitly() {
    let source = "fn f() -> Result[Int, String] { return Ok(1) }\nprint(f())\n";
    let mut output = Vec::new();
    let errors = run_vm_source(source, &mut output).unwrap_err();
    assert!(errors.iter().any(|error| error.code == "E0400"));
}

#[test]
fn vm_runtime_errors_use_the_vm_code() {
    // Documented engine difference: the interpreter reports E0302 for
    // integer overflow, the VM reports E0401.
    let mut output = Vec::new();
    let errors = run_vm_source("let x = 9223372036854775807 + 1\n", &mut output).unwrap_err();
    assert_eq!(errors[0].code, "E0401");
}

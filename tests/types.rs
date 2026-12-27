//! Type-system regression tests: inference, compatibility, signatures,
//! returns, structures, enums, collections, closures, and module boundaries.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use turch::{check_file, check_source, run_source};

fn codes(source: &str) -> Vec<&'static str> {
    check_source(source)
        .err()
        .map(|diagnostics| diagnostics.iter().map(|d| d.code).collect())
        .unwrap_or_default()
}

fn first_code(source: &str) -> &'static str {
    *codes(source).first().unwrap_or(&"OK")
}

#[test]
fn annotation_mismatch() {
    assert_eq!(first_code("let x: Int = \"s\"\n"), "E0202");
}

#[test]
fn array_element_mismatch() {
    assert_eq!(first_code("let a = [1, \"x\"]\n"), "E0202");
}

#[test]
fn tuple_element_mismatch() {
    assert_eq!(first_code("let t: (Int, String) = (1, 2)\n"), "E0202");
}

#[test]
fn map_key_mismatch() {
    assert_eq!(
        first_code("let m: Map[Int, Int] = Map[\"a\": 1]\n"),
        "E0202"
    );
}

#[test]
fn assignment_keeps_binding_type() {
    assert_eq!(first_code("let x = 1\nx = \"s\"\n"), "E0206");
}

#[test]
fn function_arity_is_checked() {
    assert_eq!(
        first_code("fn f(a: Int) -> Int { return a }\nprint(f(1, 2))\n"),
        "E0204"
    );
}

#[test]
fn return_type_mismatch() {
    assert_eq!(first_code("fn f() -> Int { return \"s\" }\n"), "E0202");
}

#[test]
fn missing_return_path() {
    assert_eq!(
        first_code("fn f(b: Bool) -> Int { if b { return 1 } }\n"),
        "E0213"
    );
}

#[test]
fn return_without_value() {
    assert_eq!(first_code("fn f() -> Int { return }\n"), "E0212");
}

#[test]
fn condition_must_be_bool() {
    assert_eq!(first_code("if 1 { print(1) }\n"), "E0215");
}

#[test]
fn struct_missing_field() {
    assert_eq!(
        first_code("struct P { x: Int, y: Int }\nlet p = P { x: 1 }\n"),
        "E0225"
    );
}

#[test]
fn struct_unknown_field() {
    assert_eq!(
        first_code("struct P { x: Int }\nlet p = P { x: 1, z: 2 }\n"),
        "E0224"
    );
}

#[test]
fn duplicate_struct() {
    assert_eq!(
        first_code("struct P { x: Int }\nstruct P { y: Int }\n"),
        "E0220"
    );
}

#[test]
fn duplicate_field() {
    assert_eq!(first_code("struct P { x: Int, x: Int }\n"), "E0221");
}

#[test]
fn unknown_enum_variant() {
    assert_eq!(first_code("enum C { Red }\nlet c = C.Blue\n"), "E0235");
}

#[test]
fn void_parameter_is_rejected() {
    assert_eq!(first_code("fn f(a: Void) -> Void { }\n"), "E0205");
}

#[test]
fn undefined_function_and_variable() {
    assert_eq!(first_code("print(nope(1))\n"), "E0203");
    assert_eq!(first_code("print(x)\n"), "E0201");
}

#[test]
fn reserved_names_cannot_be_bound() {
    assert_eq!(first_code("let print = 1\n"), "E0207");
    assert_eq!(first_code("let Ok = 1\n"), "E0207");
    assert_eq!(first_code("let Err = 1\n"), "E0207");
}

#[test]
fn closure_return_path_is_checked() {
    assert_eq!(
        first_code("let f = fn(x: Int) -> Int { if x > 0 { return 1 } }\n"),
        "E0213"
    );
}

#[test]
fn question_mark_placement_is_checked() {
    assert_eq!(first_code("let x = 1?\n"), "E0238");
}

#[test]
fn a_local_may_shadow_a_function() {
    let source = "fn f() -> Int { return 1 }\nlet f = 10\nprint(f)\n";
    assert!(check_source(source).is_ok());
    let mut output = Vec::new();
    run_source(source, &mut output).unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), "10\n");
}

#[test]
fn collection_index_type_is_checked() {
    assert_eq!(
        first_code("let a = [1, 2]\nlet b: String = a[0]\n"),
        "E0202"
    );
}

#[test]
fn ok_and_err_infer_from_the_expected_context() {
    let source = "fn consume(r: Result[Int, String]) -> Int {\n    return match r {\n        Ok(v) => v,\n        Err(e) => 0,\n    }\n}\nlet annotated: Result[Int, String] = Ok(5)\nprint(consume(annotated))\nprint(consume(Ok(7)))\nprint(consume(Err(\"x\")))\n";
    assert!(check_source(source).is_ok());
    let mut output = Vec::new();
    run_source(source, &mut output).unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), "5\n7\n0\n");

    assert_eq!(
        first_code("let bad: Result[Int, String] = Ok(\"s\")\n"),
        "E0202"
    );
    assert_eq!(
        first_code(
            "fn consume(r: Result[Int, String]) -> Int { return 1 }\nprint(consume(Ok(true)))\n"
        ),
        "E0202"
    );
}

#[test]
fn generic_function_types_are_checked() {
    let source = "fn keep[T](f: fn(T) -> T) -> fn(T) -> T { return f }\nlet inc = fn(x: Int) -> Int { return x + 1 }\nlet g = keep(inc)\nprint(g(1))\n";
    assert!(check_source(source).is_ok());
    let mut output = Vec::new();
    run_source(source, &mut output).unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), "2\n");

    assert_eq!(
        first_code("fn keep[T](f: fn(T) -> T) -> fn(T) -> T { return f }\nlet bad = fn(x: Int) -> String { return \"s\" }\nlet g = keep(bad)\n"),
        "E0202"
    );
}

#[test]
fn enum_payloads_support_composite_types() {
    let source = "enum E { A([Int]), B }\nlet e = E.A([1, 2])\nmatch e {\n    A(values) => print(values[1]),\n    B => print(0),\n}\n";
    assert!(check_source(source).is_ok());
    assert_eq!(
        first_code("enum E { A([Int]) }\nlet e = E.A([\"x\"])\n"),
        "E0202"
    );
}

#[test]
fn map_of_arrays_is_checked() {
    assert!(check_source("let m = Map[\"a\": [1, 2]]\nprint(m[\"a\"][1])\n").is_ok());
    assert_eq!(
        first_code("let m: Map[String, [Int]] = Map[\"a\": [\"x\"]]\n"),
        "E0202"
    );
}

#[test]
fn trait_method_argument_types_are_checked() {
    let source = "trait T { fn m(self, n: Int) -> Int }\nstruct S { x: Int }\nimpl T for S { fn m(self, n: Int) -> Int { return n } }\nlet s = S { x: 1 }\nprint(s.m(\"bad\"))\n";
    assert_eq!(first_code(source), "E0202");
}

#[test]
fn function_typed_struct_fields_must_be_extracted_before_calling() {
    // Grammar limitation: `h.f(2)` is parsed as a method call on `h`.
    assert_eq!(
        first_code("struct H { f: fn(Int) -> Int }\nlet h = H { f: fn(x: Int) -> Int { return x } }\nprint(h.f(2))\n"),
        "E0250"
    );
    let source = "struct H { f: fn(Int) -> Int }\nlet h = H { f: fn(x: Int) -> Int { return x } }\nlet extracted = h.f\nprint(extracted(2))\n";
    assert!(check_source(source).is_ok());
}

#[test]
fn result_match_binding_types_come_from_the_result() {
    assert_eq!(
        first_code("fn f(r: Result[Int, String]) -> Int {\n    return match r {\n        Ok(v) => v,\n        Err(e) => e,\n    }\n}\n"),
        "E0202"
    );
}

#[test]
fn module_struct_fields_are_type_checked() {
    let project = Project::new();
    project.write(
        "shapes.turch",
        "struct Circle {\n    radius: Int,\n}\n\nfn circle(r: Int) -> Circle {\n    return Circle { radius: r }\n}\n",
    );
    let good = project.write(
        "good.turch",
        "import shapes\n\nlet c = shapes.circle(2)\nlet r: Int = c.radius\nprint(r)\n",
    );
    assert!(check_file(&good).is_ok());

    // This used to pass checking (field type silently unknown) and fail at
    // runtime inside `string.length`.
    let bad = project.write(
        "bad.turch",
        "import shapes\nimport string\n\nlet c = shapes.circle(2)\nlet s: String = c.radius\nprint(string.length(s))\n",
    );
    let errors = check_file(&bad).unwrap_err();
    assert_eq!(errors[0].code, "E0202");
}

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct Project {
    root: PathBuf,
}

impl Project {
    fn new() -> Self {
        let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("turch_types_{}_{}", std::process::id(), id));
        fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn write(&self, name: &str, contents: &str) -> PathBuf {
        let path = self.root.join(name);
        fs::write(&path, contents).unwrap();
        path
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn module_boundaries_are_checked() {
    let project = Project::new();
    project.write(
        "helper.turch",
        "fn double(x: Int) -> Int { return x * 2 }\n",
    );
    let good = project.write("good.turch", "import helper\nprint(helper.double(21))\n");
    assert!(check_file(&good).is_ok());
    let bad = project.write("bad.turch", "import helper\nprint(helper.double(\"s\"))\n");
    let errors = check_file(&bad).unwrap_err();
    assert_eq!(errors[0].code, "E0202");
}

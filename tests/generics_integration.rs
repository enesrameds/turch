//! Integration tests for generics with traits, modules, closures, and
//! collections. Documents the intentional limits of the generic subset.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use turch::{check_file, check_source, run_file, run_source};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct Project {
    root: PathBuf,
}

impl Project {
    fn new() -> Self {
        let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("turch_g3_{}_{}", std::process::id(), id));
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
fn generic_functions_are_imported_from_modules() {
    let project = Project::new();
    project.write(
        "helper.turch",
        "fn identity[T](value: T) -> T {\n    return value\n}\n\nfn pair_first[A, B](a: A, b: B) -> A {\n    return a\n}\n",
    );
    let main = project.write(
        "main.turch",
        "import helper\nprint(helper.identity(5))\nprint(helper.identity(\"s\"))\nprint(helper.pair_first(1, \"x\"))\n",
    );
    let mut output = Vec::new();
    run_file(&main, &mut output).unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), "5\ns\n1\n");
    assert!(check_file(&main).is_ok());
}

#[test]
fn generic_function_works_with_trait_methods() {
    let source = "trait Show {\n    fn show(self) -> String\n}\nstruct P {\n    n: Int,\n}\nimpl Show for P {\n    fn show(self) -> String { return self.n as String }\n}\nfn reveal[T](value: T) -> T { return value }\nlet p = P { n: 9 }\nlet q = reveal(p)\nprint(q.show())\n";
    assert_eq!(run(source), "9\n");
}

#[test]
fn generic_function_accepts_a_closure_argument() {
    let source = "fn apply[T](f: fn(T) -> T, value: T) -> T {\n    return f(value)\n}\nlet inc = fn(x: Int) -> Int { return x + 1 }\nprint(apply(inc, 1))\n";
    assert_eq!(run(source), "2\n");
}

#[test]
fn recursive_generic_function() {
    let source = "fn countdown[T](value: T, n: Int) -> T {\n    if n <= 0 { return value }\n    return countdown(value, n - 1)\n}\nprint(countdown(7, 3))\n";
    assert_eq!(run(source), "7\n");
}

#[test]
fn nested_generic_calls() {
    let source = "fn identity[T](value: T) -> T { return value }\nfn twice[T](value: T) -> T { return identity(identity(value)) }\nprint(twice(\"ab\"))\n";
    assert_eq!(run(source), "ab\n");
}

#[test]
fn generic_function_with_collections() {
    let source = "import collections\n\nfn head[T](items: [T]) -> T {\n    return items[0]\n}\n\nfn count[T](items: [T]) -> Int {\n    return collections.len(items)\n}\n\nprint(head([10, 20]))\nprint(count([\"a\", \"b\", \"c\"]))\n";
    assert_eq!(run(source), "10\n3\n");
}

#[test]
fn inconsistent_generic_argument_is_rejected() {
    let source = "fn same[T](a: T, b: T) -> T { return a }\nprint(same(1, \"x\"))\n";
    assert_eq!(first_code(source), "E0202");
}

#[test]
fn a_type_parameter_is_opaque_in_the_body() {
    // `T` cannot be cast or used in arithmetic without a concrete type.
    assert_eq!(
        first_code("fn bad[T](value: T) -> Int { return value as Int }\n"),
        "E0214"
    );
    assert_eq!(
        first_code("fn bad[T](value: T) -> T { return value + 1 }\n"),
        "E0214"
    );
}

#[test]
fn ambiguous_inference_is_reported() {
    let errors = check_source("fn make[T]() -> T {\n    return 1\n}\nprint(make())\n").unwrap_err();
    assert!(errors.iter().any(|error| error.code == "E0243"));
}

#[test]
fn generic_structs_are_now_supported() {
    // Phase 14 of the 100-phase mission lifted the old limit: type parameters
    // exist on structures too. The case is kept to pin the new behavior.
    assert!(check_source("struct Box[T] {\n    value: T,\n}\nlet b = Box { value: 1 }\n").is_ok());
}

#[test]
fn a_generic_function_cannot_place_t_into_a_concrete_field() {
    // There are no generic structs, so a T value cannot be stored in a field
    // typed by T; a concrete field rejects the opaque T.
    let source = "struct Box {\n    value: Int,\n}\nfn wrap[T](value: T) -> Box {\n    return Box { value: value }\n}\n";
    assert_eq!(first_code(source), "E0202");
}

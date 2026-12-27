//! Limits, collections, generics, and long-running programs (phases 16-20).

use turch::{check_source, run_source, run_vm_source};
use turch_lab::with_large_stack;

fn run(source: &str) -> String {
    let mut output = Vec::new();
    run_source(source, &mut output).expect("program should run");
    String::from_utf8(output).unwrap()
}

fn run_vm(source: &str) -> String {
    let mut output = Vec::new();
    run_vm_source(source, &mut output).expect("VM should run");
    String::from_utf8(output).unwrap()
}

fn nested_parens(depth: usize) -> String {
    format!("print({}1{})\n", "(".repeat(depth), ")".repeat(depth))
}

#[test]
fn shallow_nesting_is_accepted_and_the_documented_limit_is_enforced() {
    assert_eq!(run(&nested_parens(10)), "1\n");
    let errors = check_source(&nested_parens(40)).unwrap_err();
    assert!(
        errors.iter().any(|error| error.code == "E0106"),
        "expected E0106, got {:?}",
        errors.iter().map(|error| error.code).collect::<Vec<_>>()
    );
}

#[test]
fn deeply_nested_blocks_hit_the_parser_limit_instead_of_the_stack() {
    let depth = 40;
    let source = format!(
        "{}print(1)\n{}",
        "if true {\n".repeat(depth),
        "}\n".repeat(depth)
    );
    let errors = check_source(&source).unwrap_err();
    assert!(errors.iter().any(|error| error.code == "E0106"));
}

#[test]
fn recursion_below_the_limit_works_and_the_limit_is_a_diagnostic() {
    with_large_stack(16 * 1024 * 1024, || {
        assert_eq!(
            run("fn down(n: Int) -> Int {\n    if n == 0 { return 0 }\n    return down(n - 1)\n}\nprint(down(30))\n"),
            "0\n"
        );
        let errors = run_source(
            "fn down(n: Int) -> Int {\n    return down(n + 1)\n}\nprint(down(0))\n",
            &mut Vec::new(),
        )
        .unwrap_err();
        assert_eq!(errors[0].code, "E0303");
        assert!(errors[0].span.is_some());
    });
}

#[test]
fn collection_edge_cases() {
    assert_eq!(
        run("let a: [[Int]] = [[1, 2], [3]]\nprint(a[0][1])\nprint(a[1][0])\n"),
        "2\n3\n"
    );
    assert_eq!(
        run("let m = Map[\"a\": 1]\nm[\"a\"] = m[\"a\"] + 1\nprint(m[\"a\"])\n"),
        "2\n"
    );
    let errors = run_source(
        "let a = [1]\nprint(a[9223372036854775807])\n",
        &mut Vec::new(),
    )
    .unwrap_err();
    assert_eq!(errors[0].code, "E0320");
    let errors = check_source("let m = Map[\"a\": 1]\nprint(m[2])\n").unwrap_err();
    assert_eq!(errors[0].code, "E0202");
    let errors = check_source("let t = (1, 2)\nprint(t.2)\n").unwrap_err();
    assert!(!errors.is_empty());
}

#[test]
fn generic_combinations() {
    assert_eq!(
        run("struct Box[T] {\n    value: T,\n}\nlet b = Box { value: Box { value: 5 } }\nprint(b.value.value)\n"),
        "5\n"
    );
    assert_eq!(
        run(
            "fn first[A, B](pair: (A, B)) -> A {\n    return pair.0\n}\nprint(first((1, \"x\")))\n"
        ),
        "1\n"
    );
    assert_eq!(
        run("fn wrap[T](value: T) -> Result[T, String] {\n    return Ok(value)\n}\nprint(wrap(3))\n"),
        "Ok(3)\n"
    );
    assert_eq!(
        run("trait Show {\n    fn show(self) -> String\n}\nstruct S {\n    n: Int,\n}\nimpl Show for S {\n    fn show(self) -> String { return self.n as String }\n}\nfn render[T: Show](value: T) -> String {\n    return value.show()\n}\nprint(render(S { n: 4 }))\n"),
        "4\n"
    );
    let errors = check_source(
        "struct Box[T] {\n    value: T,\n}\nlet b: Box[Int, Int] = Box { value: 1 }\n",
    )
    .unwrap_err();
    assert!(errors.iter().any(|error| error.code == "E0255"));
}

#[test]
fn long_running_loop_is_deterministic() {
    let iterations = 100_000i64;
    let expected: i64 = (0..iterations).map(|i| i % 7).sum();
    let source = format!(
        "let total = 0\nfor i in 0..{iterations} {{\n    total = total + i % 7\n}}\nprint(total)\n"
    );
    assert_eq!(run(&source), format!("{expected}\n"));
    assert_eq!(run_vm(&source), format!("{expected}\n"));
}

#[test]
fn repeated_string_growth_is_bounded_and_exact() {
    let source = "import string\nlet text = \"ab\"\nfor i in 0..16 {\n    text = text + text\n}\nprint(string.length(text))\n";
    assert_eq!(run(source), "131072\n");
}

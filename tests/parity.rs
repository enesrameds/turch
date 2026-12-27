//! Reusable interpreter-vs-VM differential harness.
//!
//! For every corpus program:
//! - interpreter: `Ok(output)` or `Err(codes)`
//! - VM: `Ok(output)` or `Err(codes)`
//!
//! Rules:
//! - A VM error consisting only of `E0400` means the construct is explicitly
//!   unsupported (documented in `TURCH_VM_COMPATIBILITY.md`); it is recorded,
//!   not a divergence.
//! - If the interpreter succeeds, the VM must succeed with identical output.
//! - If the interpreter fails, the VM must fail too. Error codes are compared
//!   except for the documented `E0302` (interpreter overflow) vs `E0401` (VM)
//!   split.
//! - Anything else is a divergence and fails the test.

use turch::{run_source, run_vm_source};

/// One corpus program and the feature category it exercises.
struct Case {
    name: &'static str,
    category: &'static str,
    source: &'static str,
}

#[derive(Debug, Default, PartialEq)]
struct Report {
    identical: usize,
    rejected: Vec<&'static str>,
    both_failed: usize,
    divergences: Vec<String>,
}

fn is_explicit_rejection(codes: &[&'static str]) -> bool {
    !codes.is_empty() && codes.iter().all(|code| *code == "E0400")
}

fn known_error_code_difference(interpreter: &[&'static str], vm: &[&'static str]) -> bool {
    let normalize = |codes: &[&'static str]| -> Vec<&'static str> {
        codes
            .iter()
            .map(|code| if *code == "E0401" { "E0302" } else { *code })
            .collect()
    };
    normalize(interpreter) == normalize(vm)
}

fn run_case(case: &Case, report: &mut Report) {
    let mut interpreter_output = Vec::new();
    let interpreter = run_source(case.source, &mut interpreter_output);
    let mut vm_output = Vec::new();
    let vm = run_vm_source(case.source, &mut vm_output);

    match (interpreter, vm) {
        (Ok(()), Ok(())) => {
            if interpreter_output == vm_output {
                report.identical += 1;
            } else {
                report.divergences.push(format!(
                    "{}: output differs: interpreter {interpreter_output:?} vs VM {vm_output:?}",
                    case.name
                ));
            }
        }
        (Ok(()), Err(errors)) => {
            let codes: Vec<&'static str> = errors.iter().map(|error| error.code).collect();
            if is_explicit_rejection(&codes) {
                report.rejected.push(case.name);
            } else {
                report.divergences.push(format!(
                    "{}: interpreter ran but the VM failed with {codes:?}",
                    case.name
                ));
            }
        }
        (Err(errors), Ok(())) => {
            let codes: Vec<&'static str> = errors.iter().map(|error| error.code).collect();
            report.divergences.push(format!(
                "{}: interpreter failed with {codes:?} but the VM succeeded",
                case.name
            ));
        }
        (Err(interpreter_errors), Err(vm_errors)) => {
            let interpreter_codes: Vec<&'static str> =
                interpreter_errors.iter().map(|error| error.code).collect();
            let vm_codes: Vec<&'static str> = vm_errors.iter().map(|error| error.code).collect();
            if is_explicit_rejection(&vm_codes)
                || known_error_code_difference(&interpreter_codes, &vm_codes)
            {
                report.both_failed += 1;
            } else {
                report.divergences.push(format!(
                    "{}: both failed but codes differ: interpreter {interpreter_codes:?} vs VM {vm_codes:?}",
                    case.name
                ));
            }
        }
    }
    let _ = case.category;
}

fn corpus() -> Vec<Case> {
    vec![
        // Primitives and literals
        Case { name: "int_literal", category: "primitive", source: "print(42)\n" },
        Case { name: "float_literal", category: "primitive", source: "print(2.5)\n" },
        Case { name: "string_literal", category: "primitive", source: "print(\"hi\")\n" },
        Case { name: "bool_literal", category: "primitive", source: "print(true)\nprint(false)\n" },
        // Arithmetic and checked errors
        Case { name: "arithmetic", category: "arithmetic", source: "print(1 + 2 * 3 - 4 / 2)\nprint(7 % 4)\n" },
        Case { name: "float_arithmetic", category: "arithmetic", source: "print(1.5 + 2.5)\n" },
        Case { name: "division_by_zero", category: "arithmetic", source: "print(1 / 0)\n" },
        Case { name: "int_overflow", category: "arithmetic", source: "print(9223372036854775807 + 1)\n" },
        // Booleans
        Case { name: "boolean_logic", category: "boolean", source: "print(true && false || true)\nprint(!false)\n" },
        Case { name: "short_circuit", category: "boolean", source: "fn side() -> Bool {\n    print(\"side\")\n    return true\n}\nprint(false && side())\nprint(true || side())\n" },
        // Variables and scope
        Case { name: "variables", category: "variables", source: "let x = 1\nx = x + 1\nprint(x)\n" },
        Case { name: "shadowing", category: "scope", source: "let x = 1\nif true {\n    let x = 2\n    print(x)\n}\nprint(x)\n" },
        // Functions and recursion
        Case { name: "functions", category: "functions", source: "fn add(a: Int, b: Int) -> Int {\n    return a + b\n}\nprint(add(2, 3))\n" },
        Case { name: "recursion", category: "functions", source: "fn fact(n: Int) -> Int {\n    if n <= 1 { return 1 }\n    return n * fact(n - 1)\n}\nprint(fact(6))\n" },
        // Generic functions
        Case { name: "generic_function", category: "generics", source: "fn identity[T](value: T) -> T {\n    return value\n}\nprint(identity(7))\nprint(identity(\"s\"))\n" },
        // Casts
        Case { name: "casts", category: "conversions", source: "print(2.9 as Int)\nprint(3 as Float)\nprint(\"42\" as Int)\n" },
        // Control flow
        Case { name: "while_loop", category: "control", source: "let i = 0\nwhile i < 3 {\n    i = i + 1\n}\nprint(i)\n" },
        Case { name: "range_for", category: "control", source: "let total = 0\nfor i in 0..5 {\n    total = total + i\n}\nprint(total)\n" },
        Case { name: "break_continue", category: "control", source: "for i in 0..6 {\n    if i == 1 { continue }\n    if i == 4 { break }\n    print(i)\n}\n" },
        // Composites (VM rejects explicitly)
        Case { name: "struct", category: "structs", source: "struct P {\n    x: Int,\n}\nlet p = P { x: 1 }\nprint(p.x)\n" },
        Case { name: "array", category: "arrays", source: "let a = [1, 2, 3]\nprint(a[1])\n" },
        Case { name: "map", category: "maps", source: "let m = Map[\"a\": 1]\nprint(m[\"a\"])\n" },
        Case { name: "tuple", category: "tuples", source: "let t = (1, \"a\")\nprint(t.0)\n" },
        Case { name: "iteration", category: "iteration", source: "let values = [1, 2, 3]\nlet total = 0\nfor v in values {\n    total = total + v\n}\nprint(total)\n" },
        // Enums, match, guards, payloads
        Case { name: "enum_match", category: "enums", source: "enum C {\n    Red,\n    Green,\n}\nlet c = C.Green\nmatch c {\n    Red => print(1),\n    Green => print(2),\n}\n" },
        Case { name: "payload_match_guard", category: "matching", source: "enum Shape {\n    Rect(Int, Int),\n    Empty,\n}\nfn area(s: Shape) -> Int {\n    return match s {\n        Rect(w, h) if w > h => w * h,\n        Rect(w, h) => w + h,\n        Empty => 0,\n    }\n}\nprint(area(Shape.Rect(4, 2)))\nprint(area(Shape.Rect(2, 4)))\n" },
        // Error propagation
        Case { name: "result_propagation", category: "errors", source: "fn parse(x: Int) -> Result[Int, String] {\n    if x < 0 { return Err(\"negative\") }\n    return Ok(x)\n}\nfn run(x: Int) -> Result[Int, String] {\n    let value = parse(x)?\n    return Ok(value + 1)\n}\nprint(run(1))\nprint(run(-1))\n" },
        // Standard library (needs an import: VM rejects)
        Case { name: "stdlib_math", category: "stdlib", source: "import math\nprint(math.abs(-5))\n" },
        // Traits
        Case { name: "trait_method", category: "traits", source: "trait Show {\n    fn show(self) -> Int\n}\nstruct S {\n    n: Int,\n}\nimpl Show for S {\n    fn show(self) -> Int {\n        return self.n\n    }\n}\nlet s = S { n: 4 }\nprint(s.show())\n" },
        // Extended accepted cases
        Case { name: "casts_to_string", category: "conversions", source: "print(1 as String)\nprint(2.5 as String)\nprint(true as String)\n" },
        Case { name: "string_to_bool", category: "conversions", source: "print(\"true\" as Bool)\nprint(\"false\" as Bool)\n" },
        Case { name: "nested_calls", category: "functions", source: "fn inc(x: Int) -> Int { return x + 1 }\nfn twice(x: Int) -> Int { return inc(inc(x)) }\nprint(twice(1))\n" },
        Case { name: "early_return_in_loop", category: "functions", source: "fn first_even(n: Int) -> Int {\n    for i in 0..n {\n        if i % 2 == 0 { return i }\n    }\n    return -1\n}\nprint(first_even(5))\n" },
        Case { name: "while_continue", category: "control", source: "let i = 0\nlet total = 0\nwhile i < 5 {\n    i = i + 1\n    if i == 2 { continue }\n    total = total + i\n}\nprint(total)\n" },
        Case { name: "mutual_recursion", category: "functions", source: "fn even(n: Int) -> Bool {\n    if n == 0 { return true }\n    return odd(n - 1)\n}\nfn odd(n: Int) -> Bool {\n    if n == 0 { return false }\n    return even(n - 1)\n}\nprint(even(10))\nprint(odd(10))\n" },
        Case { name: "float_compare", category: "arithmetic", source: "print(1.5 < 2.5)\nprint(1.0 == 1.0)\nprint(2.5 >= 2.5)\n" },
        Case { name: "string_equality", category: "primitive", source: "print(\"a\" == \"a\")\nprint(\"a\" != \"b\")\n" },
        Case { name: "nested_if_in_while", category: "control", source: "let i = 0\nlet a = 0\nlet b = 0\nwhile i < 4 {\n    if i < 2 {\n        a = a + 1\n    } else {\n        b = b + 1\n    }\n    i = i + 1\n}\nprint(a)\nprint(b)\n" },
        Case { name: "unary_chains", category: "arithmetic", source: "print(-(-5))\nprint(!!false)\n" },
        // Loop variable semantics (Lab finding LAB50-001)
        Case { name: "for_body_assignment", category: "control", source: "for i in 0..2 {\n    print(i)\n    i = 99\n}\n" },
        Case { name: "for_body_increment", category: "control", source: "for i in 0..4 {\n    print(i)\n    i = i + 1\n}\n" },
        Case { name: "for_continue", category: "control", source: "for i in 0..4 {\n    if i == 2 { continue }\n    print(i)\n}\n" },
        // Extended rejected cases (VM must reject explicitly or both must fail)
        Case { name: "array_index_out_of_bounds", category: "arrays", source: "let a = [1]\nprint(a[3])\n" },
        Case { name: "map_missing_key", category: "maps", source: "let m = Map[\"a\": 1]\nprint(m[\"b\"])\n" },
        Case { name: "question_propagation", category: "errors", source: "fn p(x: Int) -> Result[Int, String] {\n    if x < 0 { return Err(\"neg\") }\n    return Ok(x)\n}\nfn run(x: Int) -> Result[Int, String] {\n    let v = p(x)?\n    return Ok(v)\n}\nprint(run(1))\n" },
        Case { name: "wrong_argument_type", category: "functions", source: "fn f(x: Int) -> Int { return x }\nprint(f(\"s\"))\n" },
        Case { name: "type_mismatch_let", category: "variables", source: "let x: Int = \"s\"\n" },
        // Newer language features: the VM must reject them explicitly (E0400),
        // never run them with different semantics.
        Case { name: "option_value", category: "option", source: "fn f() -> Option[Int] { return Some(1) }\nprint(f())\n" },
        Case { name: "dyn_trait_object", category: "traits", source: "trait Show {\n    fn show(self) -> String\n}\nstruct S {\n    n: Int,\n}\nimpl Show for S {\n    fn show(self) -> String { return self.n as String }\n}\nlet s = S { n: 1 }\nlet item: dyn Show = s\nprint(item.show())\n" },
        Case { name: "trait_default_method", category: "traits", source: "trait T {\n    fn m(self) -> Int {\n        return 1\n    }\n}\nstruct S {\n    x: Int,\n}\nimpl T for S {\n}\nlet s = S { x: 0 }\nprint(s.m())\n" },
        Case { name: "generic_structure", category: "generics", source: "struct Box[T] {\n    value: T,\n}\nlet b = Box { value: 1 }\nprint(b.value)\n" },
        Case { name: "associated_function", category: "traits", source: "struct S {\n    x: Int,\n}\nimpl S {\n    fn new() -> S {\n        return S { x: 1 }\n    }\n}\nlet s = S.new()\nprint(s.x)\n" },
        Case { name: "result_match", category: "errors", source: "fn f(r: Result[Int, String]) -> Int {\n    return match r {\n        Ok(v) => v,\n        Err(e) => 0,\n    }\n}\nfn one() -> Result[Int, String] { return Ok(1) }\nprint(f(one()))\n" },
    ]
}

#[test]
fn interpreter_and_vm_agree_or_vm_rejects_explicitly() {
    let mut report = Report::default();
    for case in &corpus() {
        run_case(case, &mut report);
    }
    eprintln!(
        "parity corpus: {} identical, {} explicit E0400 rejections, {} both-failed (known code differences allowed), {} divergences",
        report.identical,
        report.rejected.len(),
        report.both_failed,
        report.divergences.len()
    );
    assert!(
        report.divergences.is_empty(),
        "semantic divergences: {:#?}",
        report.divergences
    );
    // Sanity: the harness must actually compare something.
    assert!(report.identical >= 10);
    assert!(!report.rejected.is_empty());
}

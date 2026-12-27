//! Closure and function-system regression tests: capture semantics, escaping
//! and nested closures, function values in structures and arrays, and VM
//! boundaries.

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
fn scalars_are_captured_by_value() {
    // Documented semantics: the closure keeps the value from creation time, so
    // each call starts from count = 0.
    let source = "fn make_counter() -> fn() -> Int {\n    let count = 0\n    return fn() -> Int {\n        count = count + 1\n        return count\n    }\n}\nlet counter = make_counter()\nprint(counter())\nprint(counter())\n";
    assert_eq!(run(source), "1\n1\n");
}

#[test]
fn later_reassignment_is_not_observed() {
    let source = "let value = 1\nlet read = fn() -> Int { return value }\nvalue = 2\nprint(read())\nprint(value)\n";
    assert_eq!(run(source), "1\n2\n");
}

#[test]
fn composite_captures_are_shared() {
    let source = "struct Box { value: Int }\nlet b = Box { value: 1 }\nlet bump = fn() -> Int {\n    b.value = b.value + 1\n    return b.value\n}\nprint(bump())\nprint(b.value)\n";
    assert_eq!(run(source), "2\n2\n");
}

#[test]
fn nested_closures_capture_outer_captures() {
    let source = "let outer = 10\nlet f = fn() -> fn() -> Int {\n    return fn() -> Int { return outer + 1 }\n}\nlet g = f()\nprint(g())\n";
    assert_eq!(run(source), "11\n");
}

#[test]
fn closures_escape_their_defining_function() {
    let source = "fn adder(base: Int) -> fn(Int) -> Int {\n    return fn(x: Int) -> Int { return base + x }\n}\nlet add_five = adder(5)\nprint(add_five(3))\nprint(add_five(10))\n";
    assert_eq!(run(source), "8\n15\n");
}

#[test]
fn higher_order_composition_works() {
    let source = "fn compose(f: fn(Int) -> Int, g: fn(Int) -> Int) -> fn(Int) -> Int {\n    return fn(x: Int) -> Int { return f(g(x)) }\n}\nlet add_one = fn(x: Int) -> Int { return x + 1 }\nlet times_two = fn(x: Int) -> Int { return x * 2 }\nlet both = compose(add_one, times_two)\nprint(both(5))\n";
    assert_eq!(run(source), "11\n");
}

#[test]
fn closures_can_live_in_structures_and_arrays() {
    let source = "struct Holder { f: fn(Int) -> Int }\nlet triple = fn(x: Int) -> Int { return x * 3 }\nlet holder = Holder { f: triple }\nlet extracted = holder.f\nprint(extracted(7))\nlet functions = [triple, fn(x: Int) -> Int { return x + 1 }]\nlet second = functions[1]\nprint(second(4))\n";
    assert_eq!(run(source), "21\n5\n");
}

#[test]
fn calling_an_indexed_closure_directly_is_a_parse_error() {
    // Grammar limitation: calls are only `name(...)`, so a function value must
    // be bound to a name first.
    let source = "let functions = [fn(x: Int) -> Int { return x }]\nprint(functions[0](1))\n";
    assert_eq!(first_code(source), "E0101");
}

#[test]
fn a_closure_cannot_refer_to_itself() {
    let source = "let f = fn(n: Int) -> Int { if n == 0 { return 0 } return f(n - 1) }\n";
    // The name is still being initialized, so the call resolves to nothing.
    assert_eq!(first_code(source), "E0203");
}

#[test]
fn named_functions_can_recurse() {
    let source = "fn fact(n: Int) -> Int {\n    if n <= 1 { return 1 }\n    return n * fact(n - 1)\n}\nprint(fact(5))\n";
    assert_eq!(run(source), "120\n");
}

#[test]
fn closures_capture_per_loop_iteration() {
    let source = "for i in 0..3 {\n    let f = fn() -> Int { return i }\n    print(f())\n}\n";
    assert_eq!(run(source), "0\n1\n2\n");
}

#[test]
fn shadowing_after_capture_does_not_change_the_closure() {
    let source = "let value = 1\nlet read = fn() -> Int { return value }\nif true {\n    let value = 99\n    print(read())\n    print(value)\n}\nprint(value)\n";
    assert_eq!(run(source), "1\n99\n1\n");
}

#[test]
fn closures_sharing_a_composite_see_each_other_s_mutations() {
    let source = "struct Counter {\n    n: Int,\n}\nlet counter = Counter { n: 0 }\nlet bump = fn() -> Int {\n    counter.n = counter.n + 1\n    return counter.n\n}\nlet read_counter = fn() -> Int { return counter.n }\nprint(bump())\nprint(read_counter())\nprint(counter.n)\n";
    assert_eq!(run(source), "1\n1\n1\n");
}

#[test]
fn named_functions_are_first_class_values() {
    let source = "fn double(x: Int) -> Int { return x * 2 }\nfn apply(f: fn(Int) -> Int, value: Int) -> Int { return f(value) }\nfn make() -> fn(Int) -> Int { return double }\nlet named = double\nprint(named(3))\nprint(apply(double, 4))\nlet made = make()\nprint(made(5))\nlet annotated: fn(Int) -> Int = double\nprint(annotated(6))\n";
    assert_eq!(run(source), "6\n8\n10\n12\n");
}

#[test]
fn function_values_can_live_in_maps() {
    let source = "fn double(x: Int) -> Int { return x * 2 }\nlet functions = Map[\"double\": double]\nlet extracted = functions[\"double\"]\nprint(extracted(7))\n";
    assert_eq!(run(source), "14\n");
}

#[test]
fn function_equality_is_identity() {
    let source = "fn double(x: Int) -> Int { return x * 2 }\nlet a = fn(x: Int) -> Int { return x }\nlet b = fn(x: Int) -> Int { return x }\nprint(a == a)\nprint(a == b)\nprint(double == double)\n";
    assert_eq!(run(source), "true\nfalse\ntrue\n");
}

#[test]
fn function_types_must_match_exactly() {
    assert_eq!(
        first_code(
            "fn double(x: Int) -> Int { return x * 2 }\nlet f: fn(String) -> Int = double\n"
        ),
        "E0202"
    );
    assert_eq!(
        first_code(
            "fn double(x: Int) -> Int { return x * 2 }\nlet f: fn(Int) -> String = double\n"
        ),
        "E0202"
    );
    assert_eq!(
        first_code(
            "fn double(x: Int) -> Int { return x * 2 }\nlet f: fn(Int, Int) -> Int = double\n"
        ),
        "E0202"
    );
}

#[test]
fn a_call_result_cannot_be_called_directly() {
    // Grammar limitation: calls are `name(...)` only.
    assert_eq!(
        first_code("fn make() -> fn(Int) -> Int { return fn(x: Int) -> Int { return x } }\nprint(make()(1))\n"),
        "E0101"
    );
}

#[test]
fn vm_rejects_closures_explicitly() {
    let source = "let f = fn(x: Int) -> Int { return x }\nprint(f(1))\n";
    let mut output = Vec::new();
    let errors = run_vm_source(source, &mut output).unwrap_err();
    assert!(errors.iter().any(|error| error.code == "E0400"));
}

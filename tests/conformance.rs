//! Language conformance suite derived from `TURCH_LANGUAGE_SPECIFICATION.md`.
//!
//! Each case names the specification section it pins and states exactly what
//! the implementation must do: produce output, fail static checking with a
//! code, or fail at runtime with a code. This is a permanent regression suite:
//! a behavior change must update the case deliberately.

use turch::{check_source, run_source};

enum Expect {
    /// Successful execution with this exact output.
    Output(&'static str),
    /// Rejected by the checker with this diagnostic code.
    CheckError(&'static str),
    /// Checked but fails at runtime with this diagnostic code.
    RuntimeError(&'static str),
}

struct Case {
    section: &'static str,
    name: &'static str,
    source: &'static str,
    expect: Expect,
}

fn cases() -> Vec<Case> {
    use Expect::*;
    vec![
        // 1. Lexical structure
        Case { section: "1", name: "unicode_identifier", source: "let sayı = 5\nprint(sayı)\n", expect: Output("5\n") },
        Case { section: "1", name: "semicolon_rejected", source: "let x = 1;\n", expect: CheckError("E0105") },
        Case { section: "1", name: "invalid_escape", source: "print(\"\\q\")\n", expect: CheckError("E0003") },
        Case { section: "1", name: "unterminated_block_comment", source: "/* a\n", expect: CheckError("E0005") },
        Case { section: "1", name: "nested_block_comment", source: "/* a /* b */ c */ print(1)\n", expect: Output("1\n") },
        // 2-3. Types and declarations
        Case { section: "3.1", name: "let_inference", source: "let x = 2\nprint(x * 3)\n", expect: Output("6\n") },
        Case { section: "3.1", name: "reassignment", source: "let x = 1\nx = 2\nprint(x)\n", expect: Output("2\n") },
        Case { section: "3.1", name: "duplicate_let", source: "let x = 1\nlet x = 2\n", expect: CheckError("E0208") },
        Case { section: "3.1", name: "shadowing_in_block", source: "let x = 1\nif true {\n    let x = 2\n    print(x)\n}\nprint(x)\n", expect: Output("2\n1\n") },
        Case { section: "3.1", name: "annotation_mismatch", source: "let x: Int = \"s\"\n", expect: CheckError("E0202") },
        Case { section: "3.1", name: "reserved_name", source: "let print = 1\n", expect: CheckError("E0207") },
        // 3.2 Functions and generics
        Case { section: "3.2", name: "function_call", source: "fn add(a: Int, b: Int) -> Int {\n    return a + b\n}\nprint(add(2, 3))\n", expect: Output("5\n") },
        Case { section: "3.2", name: "call_before_declaration", source: "print(later())\nfn later() -> Int { return 1 }\n", expect: Output("1\n") },
        Case { section: "3.2", name: "recursion", source: "fn fact(n: Int) -> Int {\n    if n <= 1 { return 1 }\n    return n * fact(n - 1)\n}\nprint(fact(5))\n", expect: Output("120\n") },
        Case { section: "3.2", name: "call_depth_limit", source: "fn down(n: Int) -> Int {\n    return down(n + 1)\n}\nprint(down(0))\n", expect: RuntimeError("E0303") },
        Case { section: "3.2.1", name: "generic_identity", source: "fn identity[T](value: T) -> T {\n    return value\n}\nprint(identity(42))\nprint(identity(\"s\"))\n", expect: Output("42\ns\n") },
        Case { section: "3.2.1", name: "generic_inconsistent", source: "fn same[T](a: T, b: T) -> T { return a }\nprint(same(1, \"x\"))\n", expect: CheckError("E0202") },
        // 3.3-3.4 Structures and enums
        Case { section: "3.3", name: "struct_fields", source: "struct P {\n    x: Int,\n    y: Int,\n}\nlet p = P { x: 1, y: 2 }\np.x = 3\nprint(p.x + p.y)\n", expect: Output("5\n") },
        Case { section: "3.3", name: "struct_missing_field", source: "struct P {\n    x: Int,\n    y: Int,\n}\nlet p = P { x: 1 }\n", expect: CheckError("E0225") },
        Case { section: "3.3", name: "struct_unknown_field", source: "struct P {\n    x: Int,\n}\nlet p = P { x: 1, z: 2 }\n", expect: CheckError("E0224") },
        Case { section: "3.4", name: "enum_match", source: "enum C {\n    Red,\n    Green,\n}\nlet c = C.Green\nmatch c {\n    Red => print(1),\n    Green => print(2),\n}\n", expect: Output("2\n") },
        Case { section: "3.4", name: "payload_match_guard", source: "enum Shape {\n    Rect(Int, Int),\n    Empty,\n}\nfn area(s: Shape) -> Int {\n    return match s {\n        Rect(w, h) if w > h => w * h,\n        Rect(w, h) => w + h,\n        Empty => 0,\n    }\n}\nprint(area(Shape.Rect(4, 2)))\nprint(area(Shape.Rect(2, 4)))\n", expect: Output("8\n6\n") },
        Case { section: "3.4", name: "non_exhaustive", source: "enum C {\n    A,\n    B,\n}\nmatch C.A {\n    A => print(1),\n}\n", expect: CheckError("E0231") },
        Case { section: "3.4", name: "unreachable_arm", source: "enum C {\n    A,\n}\nmatch C.A {\n    A => print(1),\n    A => print(2),\n}\n", expect: CheckError("E0232") },
        // 4. Statements
        Case { section: "4", name: "if_else", source: "let n = 3\nif n > 2 {\n    print(1)\n} else {\n    print(2)\n}\n", expect: Output("1\n") },
        Case { section: "4", name: "while", source: "let i = 0\nwhile i < 2 {\n    i = i + 1\n}\nprint(i)\n", expect: Output("2\n") },
        Case { section: "4", name: "range_for", source: "let t = 0\nfor i in 1..4 {\n    t = t + i\n}\nprint(t)\n", expect: Output("6\n") },
        Case { section: "4", name: "break_continue", source: "for i in 0..5 {\n    if i == 1 { continue }\n    if i == 3 { break }\n    print(i)\n}\n", expect: Output("0\n2\n") },
        Case { section: "4", name: "break_outside_loop", source: "break\n", expect: CheckError("E0217") },
        // 5. Expressions
        Case { section: "5", name: "precedence", source: "print(1 + 2 * 3)\nprint(10 - 3 - 2)\n", expect: Output("7\n5\n") },
        Case { section: "5", name: "short_circuit", source: "fn side() -> Bool {\n    print(\"side\")\n    return true\n}\nprint(false && side())\nprint(true || side())\n", expect: Output("false\ntrue\n") },
        // 6. Closures
        Case { section: "6", name: "scalar_capture_by_value", source: "let value = 1\nlet read = fn() -> Int { return value }\nvalue = 2\nprint(read())\nprint(value)\n", expect: Output("1\n2\n") },
        Case { section: "6", name: "composite_capture_shared", source: "struct Box {\n    value: Int,\n}\nlet b = Box { value: 1 }\nlet bump = fn() -> Int {\n    b.value = b.value + 1\n    return b.value\n}\nprint(bump())\nprint(b.value)\n", expect: Output("2\n2\n") },
        Case { section: "6", name: "escaping_closure", source: "fn adder(base: Int) -> fn(Int) -> Int {\n    return fn(x: Int) -> Int { return base + x }\n}\nlet add_five = adder(5)\nprint(add_five(3))\n", expect: Output("8\n") },
        // 7. Collections
        Case { section: "7", name: "array_index_assign", source: "let a = [1, 2, 3]\na[1] = 9\nprint(a[0] + a[1])\n", expect: Output("10\n") },
        Case { section: "7", name: "tuple_field", source: "let t = (1, \"a\")\nprint(t.0)\nprint(t.1)\n", expect: Output("1\na\n") },
        Case { section: "7", name: "map_access", source: "let m = Map[\"a\": 1, \"b\": 2]\nprint(m[\"b\"])\nm[\"b\"] = 3\nprint(m[\"b\"])\n", expect: Output("2\n3\n") },
        Case { section: "7", name: "empty_array_needs_annotation", source: "let a = []\n", expect: CheckError("E0227") },
        Case { section: "7", name: "array_index_out_of_bounds", source: "let a = [1]\nprint(a[3])\n", expect: RuntimeError("E0320") },
        Case { section: "7", name: "array_iteration", source: "let values = [1, 2, 3]\nlet total = 0\nfor v in values {\n    total = total + v\n}\nprint(total)\n", expect: Output("6\n") },
        Case { section: "7", name: "map_iteration_is_sorted", source: "let m = Map[\"b\": 1, \"a\": 2]\nfor key in m {\n    print(key)\n}\n", expect: Output("a\nb\n") },
        Case { section: "7", name: "iterate_non_collection", source: "for x in 5 {\n    print(x)\n}\n", expect: CheckError("E0216") },
        // 8. Result and propagation
        Case { section: "8", name: "question_mark", source: "fn parse(x: Int) -> Result[Int, String] {\n    if x < 0 { return Err(\"negative\") }\n    return Ok(x)\n}\nfn run(x: Int) -> Result[Int, String] {\n    let value = parse(x)?\n    return Ok(value + 1)\n}\nprint(run(1))\nprint(run(-1))\n", expect: Output("Ok(2)\nErr(\"negative\")\n") },
        Case { section: "8", name: "result_match", source: "fn f(r: Result[Int, String]) -> Int {\n    return match r {\n        Ok(v) => v,\n        Err(e) => 0,\n    }\n}\nfn one() -> Result[Int, String] { return Ok(1) }\nprint(f(one()))\n", expect: Output("1\n") },
        Case { section: "8", name: "question_mark_outside_result", source: "let x = 1?\n", expect: CheckError("E0238") },
        // 9. Numeric behavior
        Case { section: "9", name: "integer_overflow", source: "print(9223372036854775807 + 1)\n", expect: RuntimeError("E0302") },
        Case { section: "9", name: "division_by_zero", source: "print(1 / 0)\n", expect: RuntimeError("E0301") },
        Case { section: "9", name: "float_division_by_zero", source: "let z = 0.0\nprint(1.0 / z)\n", expect: RuntimeError("E0301") },
        Case { section: "9", name: "mixed_numeric_types", source: "print(1 + 2.0)\n", expect: CheckError("E0214") },
        Case { section: "9", name: "i64_minimum_literal", source: "print(9223372036854775808)\n", expect: CheckError("E0004") },
        Case { section: "9", name: "remainder_sign", source: "print(-7 % 3)\nprint(7 % -3)\n", expect: Output("-1\n1\n") },
        // 10. Strings and conversions
        Case { section: "10", name: "string_concat_compare", source: "print(\"a\" + \"b\")\nprint(\"a\" < \"b\")\n", expect: Output("ab\ntrue\n") },
        Case { section: "5", name: "conversions", source: "print(2.9 as Int)\nprint(3 as Float)\nprint(\"42\" as Int)\nprint(1 as Bool)\n", expect: Output("2\n3.0\n42\ntrue\n") },
        Case { section: "5", name: "invalid_string_conversion", source: "print(\"x\" as Int)\n", expect: RuntimeError("E0330") },
        // 11. Modules and stdlib
        Case { section: "11", name: "stdlib_math", source: "import math\nprint(math.abs(-5))\nprint(math.max(2, 9))\n", expect: Output("5\n9\n") },
        Case { section: "11", name: "stdlib_string", source: "import string\nprint(string.trim(\"  hi \"))\nprint(string.split(\"a,b\", \",\")[0])\n", expect: Output("hi\na\n") },
        Case { section: "11", name: "missing_module", source: "import definitely_missing_module\n", expect: CheckError("E0241") },
        Case { section: "11", name: "unknown_stdlib_function", source: "import math\nprint(math.nope(1))\n", expect: CheckError("E0203") },
        // 12. Traits
        Case { section: "3.2.2", name: "trait_dispatch", source: "trait Label {\n    fn label(self) -> String\n}\nstruct S {\n    n: Int,\n}\nimpl Label for S {\n    fn label(self) -> String { return self.n as String }\n}\nlet s = S { n: 7 }\nprint(s.label())\n", expect: Output("7\n") },
        Case { section: "3.2.2", name: "method_on_non_structure", source: "let x = 1\nprint(x.label())\n", expect: CheckError("E0249") },
        // 13. Runtime model
        Case { section: "13", name: "print_void", source: "fn nothing() -> Void { }\nprint(nothing())\n", expect: CheckError("E0205") },
        Case { section: "13", name: "cyclic_reference_capture_is_allowed", source: "struct S {\n    f: fn() -> Int,\n}\nlet s = S { f: fn() -> Int { return 1 } }\ns.f = fn() -> Int {\n    let t = s\n    return 1\n}\nprint(1)\n", expect: Output("1\n") },
        // 14. Depth limits
        Case { section: "14", name: "parser_depth_limit", source: "print((((((((((((((((((((((((((((((((((1))))))))))))))))))))))))))))))))))\n", expect: CheckError("E0106") },
    ]
}

#[test]
fn specification_cases_conform() {
    // The call-depth case recurses to the 32-frame limit; a debug build needs
    // more than the default 2 MiB test-thread stack for that.
    let handle = std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut failures = Vec::new();
            for case in cases() {
                let mut output = Vec::new();
                let result = run_source(case.source, &mut output);
                let checked = check_source(case.source);
                let actual = match (&case.expect, result, checked) {
                    (Expect::Output(expected), Ok(()), _) => {
                        let actual = String::from_utf8(output.clone()).unwrap();
                        if actual == *expected {
                            None
                        } else {
                            Some(format!("expected output {expected:?}, got {actual:?}"))
                        }
                    }
                    (Expect::Output(expected), Err(errors), _) => Some(format!(
                        "expected output {expected:?}, got errors {:?}",
                        errors.iter().map(|e| e.code).collect::<Vec<_>>()
                    )),
                    (Expect::CheckError(expected), _, Err(errors)) => {
                        let codes: Vec<&str> = errors.iter().map(|e| e.code).collect();
                        if codes.contains(expected) {
                            None
                        } else {
                            Some(format!("expected {expected}, got {codes:?}"))
                        }
                    }
                    (Expect::CheckError(expected), _, Ok(())) => {
                        Some(format!("expected check error {expected}, but it checked"))
                    }
                    (Expect::RuntimeError(expected), Err(errors), _) => {
                        let codes: Vec<&str> = errors.iter().map(|e| e.code).collect();
                        if codes.contains(expected) {
                            None
                        } else {
                            Some(format!("expected runtime {expected}, got {codes:?}"))
                        }
                    }
                    (Expect::RuntimeError(expected), Ok(()), _) => {
                        Some(format!("expected runtime error {expected}, but it ran"))
                    }
                };
                if let Some(reason) = actual {
                    failures.push(format!("[{}] {}: {reason}", case.section, case.name));
                }
            }
            assert!(failures.is_empty(), "conformance failures: {failures:#?}");
        })
        .unwrap();
    handle.join().unwrap();
}

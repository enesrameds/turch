//! Language-wide regression suite (lab phases 3, 4, 7, 8, 9, 10).
//!
//! Data-driven cases derived from the implemented language surface. Each case
//! states exactly what must happen: exact output, a static diagnostic code, or
//! a runtime diagnostic code.

use turch::{check_source, run_source};

enum Expect {
    Output(&'static str),
    Check(&'static str),
    Runtime(&'static str),
}

struct Case {
    name: &'static str,
    source: &'static str,
    expect: Expect,
}

fn cases() -> Vec<Case> {
    use Expect::*;
    vec![
        Case { name: "precedence", source: "print(1 + 2 * 3)\nprint(10 - 3 - 2)\n", expect: Output("7\n5\n") },
        Case { name: "unary", source: "print(-(-5))\nprint(!!false)\n", expect: Output("5\nfalse\n") },
        Case { name: "modulo_sign", source: "print(-7 % 3)\nprint(7 % -3)\n", expect: Output("-1\n1\n") },
        Case { name: "overflow", source: "print(9223372036854775807 + 1)\n", expect: Runtime("E0302") },
        Case { name: "division_by_zero", source: "print(1 / 0)\n", expect: Runtime("E0301") },
        Case { name: "float_arithmetic", source: "print(1.5 + 2.5)\nprint(2.0 * 3.0)\n", expect: Output("4.0\n6.0\n") },
        Case { name: "mixed_numeric", source: "print(1 + 2.0)\n", expect: Check("E0214") },
        Case { name: "string_escapes", source: "print(\"a\\nb\")\nprint(\"tab\\there\")\n", expect: Output("a\nb\ntab\there\n") },
        Case { name: "string_compare", source: "print(\"a\" < \"b\")\nprint(\"a\" == \"a\")\n", expect: Output("true\ntrue\n") },
        Case { name: "short_circuit", source: "fn side() -> Bool {\n    print(\"side\")\n    return true\n}\nprint(false && side())\nprint(true || side())\n", expect: Output("false\ntrue\n") },
        Case { name: "shadowing", source: "let x = 1\nif true {\n    let x = 2\n    print(x)\n}\nprint(x)\n", expect: Output("2\n1\n") },
        Case { name: "duplicate_let", source: "let x = 1\nlet x = 2\n", expect: Check("E0208") },
        Case { name: "while_break_continue", source: "let i = 0\nlet total = 0\nwhile i < 6 {\n    i = i + 1\n    if i == 2 { continue }\n    if i == 5 { break }\n    total = total + i\n}\nprint(total)\n", expect: Output("8\n") },
        Case { name: "nested_loops", source: "let total = 0\nfor i in 0..3 {\n    for j in 0..3 {\n        if j == 1 { continue }\n        total = total + i * 10 + j\n    }\n}\nprint(total)\n", expect: Output("66\n") },
        Case { name: "range_empty", source: "let total = 0\nfor i in 5..0 {\n    total = total + 1\n}\nprint(total)\n", expect: Output("0\n") },
        Case { name: "recursion", source: "fn fact(n: Int) -> Int {\n    if n <= 1 { return 1 }\n    return n * fact(n - 1)\n}\nprint(fact(6))\n", expect: Output("720\n") },
        Case { name: "mutual_recursion", source: "fn even(n: Int) -> Bool {\n    if n == 0 { return true }\n    return odd(n - 1)\n}\nfn odd(n: Int) -> Bool {\n    if n == 0 { return false }\n    return even(n - 1)\n}\nprint(even(10))\nprint(odd(10))\n", expect: Output("true\nfalse\n") },
        Case { name: "generic_identity", source: "fn id[T](value: T) -> T {\n    return value\n}\nprint(id(4))\nprint(id(\"s\"))\n", expect: Output("4\ns\n") },
        Case { name: "generic_struct", source: "struct Box[T] {\n    value: T,\n}\nfn unbox[T](box: Box[T]) -> T {\n    return box.value\n}\nprint(unbox(Box { value: 9 }))\n", expect: Output("9\n") },
        Case { name: "trait_dispatch", source: "trait Show {\n    fn show(self) -> String\n}\nstruct S {\n    n: Int,\n}\nimpl Show for S {\n    fn show(self) -> String {\n        return self.n as String\n    }\n}\nlet s = S { n: 7 }\nprint(s.show())\n", expect: Output("7\n") },
        Case { name: "enum_payload_guard", source: "enum Shape {\n    Rect(Int, Int),\n    Empty,\n}\nfn area(s: Shape) -> Int {\n    return match s {\n        Rect(w, h) if w > h => w * h,\n        Rect(w, h) => w + h,\n        Empty => 0,\n    }\n}\nprint(area(Shape.Rect(4, 2)))\nprint(area(Shape.Rect(2, 4)))\n", expect: Output("8\n6\n") },
        Case { name: "non_exhaustive", source: "enum C {\n    A,\n    B,\n}\nmatch C.A {\n    A => print(1),\n}\n", expect: Check("E0231") },
        Case { name: "option", source: "fn get(flag: Bool) -> Option[Int] {\n    if flag { return Some(1) }\n    return None\n}\nprint(get(true))\nprint(get(false))\n", expect: Output("Some(1)\nNone\n") },
        Case { name: "result_propagation", source: "fn parse(x: Int) -> Result[Int, String] {\n    if x < 0 { return Err(\"negative\") }\n    return Ok(x)\n}\nfn run(x: Int) -> Result[Int, String] {\n    let value = parse(x)?\n    return Ok(value + 1)\n}\nprint(run(1))\nprint(run(-1))\n", expect: Output("Ok(2)\nErr(\"negative\")\n") },
        Case { name: "question_outside_result", source: "let x = 1?\n", expect: Check("E0238") },
        Case { name: "array_index_assign", source: "let a = [1, 2, 3]\na[1] = 9\nprint(a[0] + a[1])\n", expect: Output("10\n") },
        Case { name: "array_bounds", source: "let a = [1]\nprint(a[3])\n", expect: Runtime("E0320") },
        Case { name: "array_negative_index", source: "let a = [1]\nprint(a[-1])\n", expect: Runtime("E0320") },
        Case { name: "empty_array_annotation", source: "let a = []\n", expect: Check("E0227") },
        Case { name: "tuple_fields", source: "let t = (1, \"a\")\nprint(t.0)\nprint(t.1)\n", expect: Output("1\na\n") },
        Case { name: "map", source: "let m = Map[\"a\": 1, \"b\": 2]\nprint(m[\"b\"])\nm[\"b\"] = 3\nprint(m[\"b\"])\n", expect: Output("2\n3\n") },
        Case { name: "map_missing_key", source: "let m = Map[\"a\": 1]\nprint(m[\"b\"])\n", expect: Runtime("E0328") },
        Case { name: "closure_scalar_capture", source: "let value = 1\nlet read = fn() -> Int { return value }\nvalue = 2\nprint(read())\nprint(value)\n", expect: Output("1\n2\n") },
        Case { name: "closure_composite_shared", source: "struct Box {\n    value: Int,\n}\nlet b = Box { value: 1 }\nlet bump = fn() -> Int {\n    b.value = b.value + 1\n    return b.value\n}\nprint(bump())\nprint(b.value)\n", expect: Output("2\n2\n") },
        Case { name: "stdlib_math", source: "import math\nprint(math.abs(-5))\nprint(math.max(2, 9))\nprint(math.clamp(12, 0, 10))\n", expect: Output("5\n9\n10\n") },
        Case { name: "stdlib_math_abs_min", source: "import math\nprint(math.abs(-9223372036854775807 - 1))\n", expect: Runtime("E0302") },
        Case { name: "stdlib_string", source: "import string\nprint(string.trim(\"  hi \"))\nprint(string.split(\"a,b\", \",\")[0])\nprint(string.repeat(\"ab\", 3))\n", expect: Output("hi\na\nababab\n") },
        Case { name: "stdlib_collections", source: "import collections\nlet values = [1, 2, 3]\nprint(collections.sum(values))\nprint(collections.reverse(values)[0])\n", expect: Output("6\n3\n") },
        Case { name: "stdlib_json_roundtrip", source: "import json\nlet text = json.stringify([1, 2])\nprint(text)\nprint(json.is_valid(text))\n", expect: Output("[1,2]\ntrue\n") },
        Case { name: "parser_missing_brace", source: "if true {\n", expect: Check("E0102") },
        Case { name: "parser_semicolon", source: "let x = 1;\n", expect: Check("E0105") },
        Case { name: "parser_depth", source: "print((((((((((((((((((((((((((((((((((1))))))))))))))))))))))))))))))))))\n", expect: Check("E0106") },
        Case { name: "undefined_variable", source: "print(nope)\n", expect: Check("E0201") },
        Case { name: "annotation_mismatch", source: "let x: Int = \"s\"\n", expect: Check("E0202") },
        Case { name: "wrong_arity", source: "fn f(a: Int) -> Int { return a }\nprint(f())\n", expect: Check("E0204") },
        Case { name: "invalid_cast", source: "print(\"x\" as Int)\n", expect: Runtime("E0330") },
    ]
}

#[test]
fn language_regression_cases() {
    let handle = std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut failures = Vec::new();
            for case in cases() {
                let result = match case.expect {
                    Expect::Output(expected) => {
                        let mut output = Vec::new();
                        match run_source(case.source, &mut output) {
                            Ok(()) => {
                                let actual = String::from_utf8(output).unwrap();
                                if actual == expected {
                                    None
                                } else {
                                    Some(format!("expected {expected:?}, got {actual:?}"))
                                }
                            }
                            Err(errors) => Some(format!(
                                "expected output, got {:?}",
                                errors.iter().map(|e| e.code).collect::<Vec<_>>()
                            )),
                        }
                    }
                    Expect::Check(expected) => match check_source(case.source) {
                        Err(errors) => {
                            let codes: Vec<&str> = errors.iter().map(|e| e.code).collect();
                            if codes.contains(&expected) {
                                None
                            } else {
                                Some(format!("expected {expected}, got {codes:?}"))
                            }
                        }
                        Ok(()) => Some(format!("expected {expected}, but it checked")),
                    },
                    Expect::Runtime(expected) => {
                        let mut output = Vec::new();
                        match run_source(case.source, &mut output) {
                            Err(errors) => {
                                let codes: Vec<&str> = errors.iter().map(|e| e.code).collect();
                                if codes.contains(&expected) {
                                    None
                                } else {
                                    Some(format!("expected {expected}, got {codes:?}"))
                                }
                            }
                            Ok(()) => Some(format!("expected {expected}, but it ran")),
                        }
                    }
                };
                if let Some(reason) = result {
                    failures.push(format!("{}: {reason}", case.name));
                }
            }
            assert!(failures.is_empty(), "regression failures: {failures:#?}");
        })
        .unwrap();
    handle.join().unwrap();
}

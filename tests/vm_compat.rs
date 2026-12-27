//! Interpreter vs VM compatibility matrix, pinned as tests.
//!
//! Every accepted program must produce identical output in both engines.
//! Every rejected construct must produce `E0400` at VM compile time.

use turch::{run_source, run_vm_source};

fn vm_accepts(source: &str, expected: &str) {
    let mut vm_output = Vec::new();
    run_vm_source(source, &mut vm_output).expect("VM should run this program");
    let mut interpreter_output = Vec::new();
    run_source(source, &mut interpreter_output).expect("interpreter should run this program");
    assert_eq!(String::from_utf8(vm_output).unwrap(), expected);
    assert_eq!(
        String::from_utf8(interpreter_output).unwrap(),
        expected,
        "engines must agree"
    );
}

fn vm_rejects(source: &str) {
    let mut output = Vec::new();
    let errors = run_vm_source(source, &mut output)
        .expect_err("VM must reject this program at compile time");
    assert!(
        errors.iter().any(|error| error.code == "E0400"),
        "expected E0400, got {:?}",
        errors.iter().map(|error| error.code).collect::<Vec<_>>()
    );
}

#[test]
fn scalar_core_is_accepted() {
    vm_accepts("print(1 + 2 * 3)\n", "7\n");
    vm_accepts("print(\"a\" + \"b\")\n", "ab\n");
    vm_accepts("print(\"a\" < \"b\")\n", "true\n");
    vm_accepts("print(-5)\nprint(!true)\n", "-5\nfalse\n");
    vm_accepts("print(2.9 as Int)\nprint(2 as Float)\n", "2\n2.0\n");
    vm_accepts("print(true as Int)\nprint(1 as Bool)\n", "1\ntrue\n");
    vm_accepts("let i = 0\nwhile i < 3 { i = i + 1 }\nprint(i)\n", "3\n");
    vm_accepts("let t = 0\nfor i in 0..4 { t = t + i }\nprint(t)\n", "6\n");
    vm_accepts(
        "for i in 0..5 { if i == 1 { continue } if i == 3 { break } print(i) }\n",
        "0\n2\n",
    );
    vm_accepts(
        "fn fact(n: Int) -> Int {\n    if n <= 1 { return 1 }\n    return n * fact(n - 1)\n}\nprint(fact(5))\n",
        "120\n",
    );
    vm_accepts("fn id[T](x: T) -> T { return x }\nprint(id(1))\n", "1\n");
    vm_accepts("let x = 1\nx = 2\nprint(x)\n", "2\n");
    vm_accepts(
        "fn f(n: Int) -> Int {\n    if n > 0 { return 1 }\n    return 0\n}\nprint(f(1))\n",
        "1\n",
    );
}

#[test]
fn composite_and_advanced_features_are_rejected() {
    vm_rejects("struct P { x: Int }\nlet p = P { x: 1 }\nprint(p.x)\n");
    vm_rejects("let a = [1, 2]\nprint(a[0])\n");
    vm_rejects("let f = fn(x: Int) -> Int { return x }\nprint(f(1))\n");
    vm_rejects("enum C { A }\nmatch C.A { A => print(1) }\n");
    vm_rejects("let a = [1]\nfor x in a { print(x) }\n");
    vm_rejects("let x = 1\nif true { let x = 2 }\nprint(x)\n");
    vm_rejects("fn f() -> Result[Int, String] { return Ok(1) }\nprint(f())\n");
    vm_rejects(
        "trait T { fn m(self) -> Int }\nstruct S { x: Int }\nimpl T for S { fn m(self) -> Int { return self.x } }\nlet s = S { x: 1 }\nprint(s.m())\n",
    );
    vm_rejects("let m = Map[\"a\": 1]\nprint(m[\"a\"])\n");
    vm_rejects("let t = (1, 2)\nprint(t.0)\n");
}

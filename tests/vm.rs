use turch::{run_source, run_vm_source, vm};

fn both(source: &str) -> (String, String) {
    let mut a = Vec::new();
    let mut b = Vec::new();
    run_source(source, &mut a).expect("interpreter should run");
    run_vm_source(source, &mut b).expect("vm should run");
    (String::from_utf8(a).unwrap(), String::from_utf8(b).unwrap())
}

#[test]
fn vm_integer_overflow_uses_the_interpreter_code() {
    // Phase 25/28 parity: interpreter overflow is E0302; the VM used to
    // report E0401 for the same operations.
    for source in [
        "let a = 9223372036854775807\nprint(a + 1)\n",
        "let a = -9223372036854775807 - 1\nprint(a - 1)\n",
        "let a = 9223372036854775807\nprint(a * 2)\n",
        "let a = -9223372036854775807 - 1\nprint(-a)\n",
        "let a = -9223372036854775807 - 1\nprint(a / -1)\n",
    ] {
        let mut out = Vec::new();
        let interp = run_source(source, &mut out).unwrap_err();
        let mut out = Vec::new();
        let vm = run_vm_source(source, &mut out).unwrap_err();
        assert_eq!(interp[0].code, "E0302", "interpreter: {source}");
        assert_eq!(vm[0].code, "E0302", "vm: {source}");
        assert!(
            vm[0].span.is_some(),
            "vm overflow should carry a span: {source}"
        );
    }
}

#[test]
fn dead_code_after_return_is_not_compiled() {
    let source = "fn f() -> Int {\n    return 1\n    print(\"dead\")\n}\nprint(f())\n";
    let tokens = turch::lexer::lex(source).unwrap();
    let program = turch::parser::parse(&tokens).unwrap();
    let bytecode = turch::vm::compile(&program).unwrap();
    let listing = turch::vm::disassemble(&bytecode);
    assert!(!listing.contains("dead"), "{listing}");
    let mut output = Vec::new();
    turch::run_vm_source(source, &mut output).unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), "1\n");
}

#[test]
fn disassembly_is_deterministic_and_sorted() {
    let source = "fn alpha() -> Int { return 1 }\nfn beta() -> Int { return 2 }\nfn gamma() -> Int { return 3 }\nprint(alpha() + beta() + gamma())\n";
    let render = || {
        let tokens = turch::lexer::lex(source).unwrap();
        let program = turch::parser::parse(&tokens).unwrap();
        let bytecode = turch::vm::compile(&program).unwrap();
        turch::vm::disassemble(&bytecode)
    };
    let first = render();
    for _ in 0..5 {
        assert_eq!(render(), first, "the listing must be reproducible");
    }
    let positions: Vec<usize> = ["alpha", "beta", "gamma"]
        .iter()
        .map(|name| first.find(&format!(".chunk {name}")).unwrap())
        .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "{first}"
    );
}

#[test]
fn constant_expressions_fold_to_single_pushes() {
    let source = "print(1 + 2 * 3)\nprint((10 - 4) / 2)\nprint(2 < 3)\n";
    let tokens = turch::lexer::lex(source).unwrap();
    let program = turch::parser::parse(&tokens).unwrap();
    let bytecode = turch::vm::compile(&program).unwrap();
    let listing = turch::vm::disassemble(&bytecode);
    assert!(listing.contains("PushInt(7)"), "{listing}");
    assert!(listing.contains("PushInt(3)"), "{listing}");
    assert!(listing.contains("PushBool(true)"), "{listing}");
    assert!(!listing.contains("Add"), "{listing}");
    assert!(!listing.contains("Multiply"), "{listing}");
    assert!(!listing.contains("Divide"), "{listing}");
    assert!(!listing.contains("Less"), "{listing}");
}

#[test]
fn folding_never_hides_runtime_errors() {
    // Overflow and division by zero are not folded.
    let source = "print(9223372036854775807 + 1)\n";
    let tokens = turch::lexer::lex(source).unwrap();
    let program = turch::parser::parse(&tokens).unwrap();
    let bytecode = turch::vm::compile(&program).unwrap();
    assert!(turch::vm::disassemble(&bytecode).contains("Add"));
    let mut output = Vec::new();
    let errors = turch::run_vm_source(source, &mut output).unwrap_err();
    // Phase 25/28: VM overflow now matches the interpreter code (E0302).
    assert_eq!(errors[0].code, "E0302");

    let mut output = Vec::new();
    let errors = turch::run_vm_source("print(1 / 0)\n", &mut output).unwrap_err();
    assert_eq!(errors[0].code, "E0301");
}

#[test]
fn vm_runtime_errors_carry_a_source_span() {
    let source = "let x = 1\nprint(1 / 0)\n";
    let mut output = Vec::new();
    let errors = turch::run_vm_source(source, &mut output).unwrap_err();
    assert_eq!(errors[0].code, "E0301");
    let span = errors[0].span.expect("VM errors must carry a source span");
    assert!(span.start >= source.find("1 / 0").unwrap());
    assert!(span.end <= source.len());
}

#[test]
fn vm_matches_interpreter_on_core_programs() {
    let sources = [
        "print(2 + 3 * 4)",
        "let x = 10\nx = x + 5\nprint(x)",
        "if 3 > 2 { print(\"yes\") } else { print(\"no\") }",
        "let total = 0\nfor n in 1..6 { total = total + n }\nprint(total)",
        "let n = 3\nwhile n > 0 { print(n) n = n - 1 }",
        "fn square(x: Int) -> Int { return x * x }\nprint(square(7))",
    ];

    for source in sources {
        let (interpreter, bytecode) = both(source);
        assert_eq!(interpreter, bytecode, "output mismatch for {source}");
    }
}

#[test]
fn vm_supports_break_and_continue() {
    let source = r#"
        for n in 1..8 {
            if n == 2 { continue }
            if n == 5 { break }
            print(n)
        }
    "#;
    let (interpreter, bytecode) = both(source);
    assert_eq!(interpreter, "1\n3\n4\n");
    assert_eq!(bytecode, interpreter);
}

#[test]
fn compile_rejects_unsupported_vm_features() {
    let bytecode = vm::compile(&turch::compile("let values = [1, 2]\nprint(values[0])").unwrap());
    let diagnostics = bytecode.unwrap_err();
    assert_eq!(diagnostics[0].code, "E0400");
}

#[test]
fn disassembly_contains_instruction_names() {
    // Runtime values keep the `Add` instruction; constant arithmetic is
    // folded (see `constant_expressions_fold_to_single_pushes`).
    let bytecode = vm::compile(&turch::compile("let x = 1\nprint(x + 2)").unwrap()).unwrap();
    let listing = vm::disassemble(&bytecode);
    assert!(listing.contains(".chunk main"));
    assert!(listing.contains("PushInt"));
    assert!(listing.contains("Add"));
}

#[test]
fn call_depth_uses_the_interpreter_code() {
    // Lab finding LAB-LIVE-006: the interpreter reports E0303; the VM did not.
    let source = "fn down(n: Int) -> Int {\n    return down(n + 1)\n}\nprint(down(0))\n";
    let mut output = Vec::new();
    let errors = turch::run_vm_source(source, &mut output).unwrap_err();
    assert_eq!(errors[0].code, "E0303", "{:?}", errors);
    assert!(errors[0].span.is_some());
}

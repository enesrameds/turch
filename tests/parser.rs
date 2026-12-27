//! Parser regression tests: precedence, associativity, statement shapes,
//! match patterns and guards, trait/impl declarations, error cases, deep
//! nesting, and Unicode identifiers.

use turch::ast::{BinaryOp, Expr, Item, Pattern, Stmt};
use turch::lexer::lex;
use turch::parser::parse;

fn program(source: &str) -> turch::ast::Program {
    parse(&lex(source).expect("source should lex")).expect("source should parse")
}

fn first_code(source: &str) -> &'static str {
    match lex(source) {
        Err(diagnostics) => diagnostics[0].code,
        Ok(tokens) => match parse(&tokens) {
            Ok(_) => "OK",
            Err(diagnostics) => diagnostics[0].code,
        },
    }
}

/// The expression of the first expression statement.
fn expression(source: &str) -> Expr {
    let program = program(source);
    for item in &program.items {
        if let Item::Statement(Stmt::Expr { expr, .. }) = item {
            return expr.clone();
        }
    }
    panic!("no expression statement");
}

#[test]
fn multiplication_binds_tighter_than_addition() {
    match expression("1 + 2 * 3\n") {
        Expr::Binary {
            op: BinaryOp::Add,
            right,
            ..
        } => {
            assert!(matches!(
                *right,
                Expr::Binary {
                    op: BinaryOp::Multiply,
                    ..
                }
            ));
        }
        other => panic!("unexpected shape: {other:?}"),
    }
}

#[test]
fn subtraction_is_left_associative() {
    match expression("10 - 3 - 2\n") {
        Expr::Binary {
            op: BinaryOp::Subtract,
            left,
            ..
        } => {
            assert!(matches!(
                *left,
                Expr::Binary {
                    op: BinaryOp::Subtract,
                    ..
                }
            ));
        }
        other => panic!("unexpected shape: {other:?}"),
    }
}

#[test]
fn equality_binds_looser_than_comparison() {
    match expression("1 < 2 == true\n") {
        Expr::Binary {
            op: BinaryOp::Equal,
            left,
            ..
        } => {
            assert!(matches!(
                *left,
                Expr::Binary {
                    op: BinaryOp::Less,
                    ..
                }
            ));
        }
        other => panic!("unexpected shape: {other:?}"),
    }
}

#[test]
fn logical_and_binds_tighter_than_or() {
    match expression("true || false && true\n") {
        Expr::Binary {
            op: BinaryOp::Or,
            right,
            ..
        } => {
            assert!(matches!(
                *right,
                Expr::Binary {
                    op: BinaryOp::And,
                    ..
                }
            ));
        }
        other => panic!("unexpected shape: {other:?}"),
    }
}

#[test]
fn cast_binds_tighter_than_arithmetic() {
    match expression("2.9 as Int + 1\n") {
        Expr::Binary {
            op: BinaryOp::Add,
            left,
            ..
        } => {
            assert!(matches!(*left, Expr::Cast { .. }));
        }
        other => panic!("unexpected shape: {other:?}"),
    }
}

#[test]
fn unary_minus_binds_tighter_than_multiplication() {
    match expression("-2 * 3\n") {
        Expr::Binary {
            op: BinaryOp::Multiply,
            left,
            ..
        } => {
            assert!(matches!(*left, Expr::Unary { .. }));
        }
        other => panic!("unexpected shape: {other:?}"),
    }
}

#[test]
fn postfix_chains_parse() {
    // `a[0].x?`-style chains: index then field then try.
    let expr = expression("let a = [1]\nprint(a[0])\n");
    let _ = expr;
    let program = program("let a = [1]\nlet b = a[0]?\n");
    let items = program.items.len();
    assert_eq!(items, 2);
}

#[test]
fn match_patterns_bind_payloads_and_guards() {
    let program = program(
        "enum E { A(Int), B }\nlet e = E.A(1)\nmatch e {\n    A(x) if x > 0 => print(x),\n    A(_) => print(0),\n    _ => print(1),\n}\n",
    );
    let mut arms = None;
    for item in &program.items {
        if let Item::Statement(Stmt::Expr {
            expr: Expr::Match { arms: found, .. },
            ..
        }) = item
        {
            arms = Some(found.clone());
        }
    }
    let arms = arms.expect("match statement");
    assert_eq!(arms.len(), 3);
    assert!(matches!(
        &arms[0].pattern,
        Pattern::Variant { variant, fields }
            if variant == "A" && fields == &vec![Pattern::Binding("x".to_owned())]
    ));
    assert!(arms[0].guard.is_some());
    assert!(matches!(
        &arms[1].pattern,
        Pattern::Variant { fields, .. } if fields == &vec![Pattern::Wildcard]
    ));
    assert!(matches!(&arms[2].pattern, Pattern::Wildcard));
}

#[test]
fn enum_payload_declarations_parse() {
    let program = program("enum Shape {\n    Circle(Int),\n    Rect(Int, Int),\n    Empty,\n}\n");
    let Item::Enum(declaration) = &program.items[0] else {
        panic!("expected an enum");
    };
    assert_eq!(declaration.variants.len(), 3);
    assert_eq!(declaration.variants[0].payload.len(), 1);
    assert_eq!(declaration.variants[1].payload.len(), 2);
    assert!(declaration.variants[2].payload.is_empty());
}

#[test]
fn trait_and_impl_declarations_parse() {
    let program = program(
        "trait Show {\n    fn show(self) -> String\n}\nstruct S { x: Int }\nimpl Show for S {\n    fn show(self) -> String { return \"s\" }\n}\n",
    );
    assert!(program
        .items
        .iter()
        .any(|item| matches!(item, Item::Trait(_))));
    assert!(program
        .items
        .iter()
        .any(|item| matches!(item, Item::Impl(_))));
}

#[test]
fn generic_function_type_parameters_parse() {
    let program = program("fn identity[T, U](value: T, other: U) -> T {\n    return value\n}\n");
    let Item::Function(function) = &program.items[0] else {
        panic!("expected a function");
    };
    assert_eq!(function.type_params.len(), 2);
    assert_eq!(function.type_params[0].name, "T");
}

#[test]
fn unicode_identifiers_parse() {
    let program = program("let sayı = 5\nfn çarp(x: Int) -> Int { return x }\nprint(çarp(sayı))\n");
    assert_eq!(program.items.len(), 3);
}

#[test]
fn malformed_inputs_have_structured_errors() {
    assert_eq!(first_code("let x = \n"), "E0102");
    assert_eq!(first_code("if { print(1) }\n"), "E0101");
    assert_eq!(first_code("print((1 + 2)\n"), "E0102");
    assert_eq!(first_code("print(1 +)\n"), "E0101");
    assert_eq!(first_code("}\n"), "E0101");
    assert_eq!(first_code("let = 1\n"), "E0101");
    assert_eq!(first_code("fn f() -> Int\n"), "E0102");
    assert_eq!(first_code("enum E { A(Int }\n"), "E0101");
}

#[test]
fn deep_nesting_is_a_diagnostic_not_a_crash() {
    // Recursive descent to the depth limit needs more than the default
    // 2 MiB test-thread stack in a debug build.
    let handle = std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let nested = format!("print({}1{})\n", "(".repeat(400), ")".repeat(400));
            assert_eq!(first_code(&nested), "E0106");
        })
        .unwrap();
    handle.join().unwrap();
}

#[test]
fn empty_input_parses_to_an_empty_program() {
    assert!(program("").items.is_empty());
    assert!(program("// comment only\n").items.is_empty());
}

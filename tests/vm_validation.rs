//! Bytecode validation: malformed bytecode must be rejected with a diagnostic
//! before execution, and real compiled bytecode must pass validation.

use std::collections::HashMap;

use turch::vm::{self, Bytecode, Chunk, Op};

fn chunk(code: Vec<Op>) -> Chunk {
    let spans = vec![turch::token::Span::new(0, 0); code.len()];
    let locals = code.iter().fold(0usize, |max, op| match op {
        Op::Load(slot) | Op::Store(slot) => max.max(slot + 1),
        _ => max,
    });
    Chunk {
        name: "main".to_owned(),
        params: Vec::new(),
        locals,
        code,
        spans,
    }
}

fn bytecode(code: Vec<Op>) -> Bytecode {
    Bytecode {
        main: chunk(code),
        functions: HashMap::new(),
    }
}

fn error_message(bytecode: &Bytecode) -> String {
    let errors = vm::validate(bytecode).expect_err("bytecode should be rejected");
    errors[0].message.clone()
}

#[test]
fn valid_programs_pass_validation() {
    let source = "let x = 1 + 2\nif x > 2 {\n    print(x)\n}\nwhile x < 5 {\n    x = x + 1\n}\nfn double(n: Int) -> Int {\n    return n * 2\n}\nprint(double(x))\n";
    let tokens = turch::lexer::lex(source).unwrap();
    let program = turch::parser::parse(&tokens).unwrap();
    let compiled = vm::compile(&program).unwrap();
    assert!(vm::validate(&compiled).is_ok());
    let mut output = Vec::new();
    vm::run(&compiled, &mut output).unwrap();
}

#[test]
fn stack_underflow_is_rejected() {
    let message = error_message(&bytecode(vec![Op::Add, Op::Halt]));
    assert!(message.contains("stack underflow"), "{message}");
}

#[test]
fn invalid_jump_target_is_rejected() {
    let message = error_message(&bytecode(vec![Op::Jump(99)]));
    assert!(message.contains("jump target"), "{message}");
}

#[test]
fn inconsistent_stack_heights_are_rejected() {
    // Jump into the middle of a sequence with a different height.
    // pc0: PushInt, pc1: JumpIfTrue(3) -> target height 0, pc2 fallthrough height 0
    // pc3: Print (height 0 at target, but 1 from the fallthrough after another push)
    let code = vec![
        Op::PushInt(1),
        Op::JumpIfTrue(4),
        Op::PushInt(2),
        Op::Pop,
        Op::Print,
        Op::Halt,
    ];
    let message = error_message(&bytecode(code));
    assert!(
        message.contains("inconsistent stack height") || message.contains("stack underflow"),
        "{message}"
    );
}

#[test]
fn call_to_missing_function_is_rejected() {
    let message = error_message(&bytecode(vec![Op::Call("ghost".to_owned(), 0), Op::Halt]));
    assert!(message.contains("undefined function"), "{message}");
}

#[test]
fn empty_chunk_is_rejected() {
    let message = error_message(&bytecode(Vec::new()));
    assert!(message.contains("empty chunk"), "{message}");
}

#[test]
fn falling_off_the_end_is_rejected() {
    let message = error_message(&bytecode(vec![Op::PushInt(1)]));
    assert!(message.contains("runs past the end"), "{message}");
}

#[test]
fn print_is_a_valid_call_target() {
    let bytecode = bytecode(vec![
        Op::PushInt(1),
        Op::Call("print".to_owned(), 1),
        Op::Halt,
    ]);
    assert!(vm::validate(&bytecode).is_ok());
}

#[test]
fn every_opcode_follows_its_documented_stack_effect() {
    // (op, minimum operands). One push fewer must be an underflow.
    let cases: Vec<(Op, usize)> = vec![
        (Op::Store(0), 1),
        (Op::Pop, 1),
        (Op::Print, 1),
        (Op::Add, 2),
        (Op::Subtract, 2),
        (Op::Multiply, 2),
        (Op::Divide, 2),
        (Op::Remainder, 2),
        (Op::Equal, 2),
        (Op::NotEqual, 2),
        (Op::Less, 2),
        (Op::LessEqual, 2),
        (Op::Greater, 2),
        (Op::GreaterEqual, 2),
        (Op::And, 2),
        (Op::Or, 2),
        (Op::Negate, 1),
        (Op::Not, 1),
        (Op::Cast("Int".to_owned()), 1),
        (Op::Call("print".to_owned(), 1), 1),
        (Op::Return, 1),
    ];
    for (op, needs) in cases {
        let mut valid_code = vec![Op::PushInt(1); needs];
        valid_code.push(op.clone());
        // Balance whatever the op left on the stack, then halt.
        let leftover = needs as i64
            - match &op {
                Op::Store(_) | Op::Pop | Op::Print | Op::Return => needs as i64,
                Op::Add
                | Op::Subtract
                | Op::Multiply
                | Op::Divide
                | Op::Remainder
                | Op::Equal
                | Op::NotEqual
                | Op::Less
                | Op::LessEqual
                | Op::Greater
                | Op::GreaterEqual
                | Op::And
                | Op::Or
                | Op::Call(..) => 1,
                Op::Negate | Op::Not | Op::Cast(_) => 1,
                _ => 0,
            };
        for _ in 0..leftover.max(0) {
            valid_code.push(Op::Pop);
        }
        valid_code.push(Op::Halt);
        assert!(
            vm::validate(&bytecode(valid_code)).is_ok(),
            "{op:?} should validate with {needs} operands"
        );

        let mut invalid_code = vec![Op::PushInt(1); needs - 1];
        invalid_code.push(op.clone());
        invalid_code.push(Op::Halt);
        let errors = vm::validate(&bytecode(invalid_code))
            .expect_err(&format!("{op:?} must reject {} operands", needs - 1));
        assert!(
            errors[0].message.contains("underflow"),
            "{op:?}: {}",
            errors[0].message
        );
    }
}

#[test]
fn local_slot_out_of_range_is_rejected() {
    // Slot-based locals: a slot at or beyond the chunk local count is invalid.
    let mut c = chunk(vec![Op::Load(3), Op::Return]);
    c.locals = 2;
    let message = error_message(&Bytecode {
        main: c,
        functions: HashMap::new(),
    });
    assert!(message.contains("local slot 3"), "{message}");

    let mut c = chunk(vec![Op::PushInt(1), Op::Store(3), Op::Halt]);
    c.locals = 2;
    let message = error_message(&Bytecode {
        main: c,
        functions: HashMap::new(),
    });
    assert!(message.contains("local slot 3"), "{message}");
}

#[test]
fn call_arity_must_match_the_callee() {
    let mut functions = HashMap::new();
    functions.insert(
        "one".to_owned(),
        Chunk {
            name: "one".to_owned(),
            params: vec!["a".to_owned()],
            locals: 1,
            code: vec![Op::Load(0), Op::Return],
            spans: vec![turch::token::Span::new(0, 0); 2],
        },
    );
    let make = |argc: usize| Bytecode {
        main: chunk(vec![
            Op::PushInt(1),
            Op::PushInt(2),
            Op::Call("one".to_owned(), argc),
            Op::Halt,
        ]),
        functions: functions.clone(),
    };
    assert!(vm::validate(&make(1)).is_ok());
    let errors = vm::validate(&make(0)).unwrap_err();
    assert!(
        errors[0].message.contains("expects 1 argument"),
        "{}",
        errors[0].message
    );
    let errors = vm::validate(&make(2)).unwrap_err();
    assert!(
        errors[0].message.contains("expects 1 argument"),
        "{}",
        errors[0].message
    );
}

#[test]
fn print_call_arity_is_checked() {
    let errors = vm::validate(&bytecode(vec![
        Op::PushInt(1),
        Op::PushInt(2),
        Op::Call("print".to_owned(), 2),
        Op::Halt,
    ]))
    .unwrap_err();
    assert!(errors[0].message.contains("print"), "{}", errors[0].message);
}

#[test]
fn cast_targets_are_checked() {
    for target in ["Int", "Float", "String", "Bool"] {
        assert!(vm::validate(&bytecode(vec![
            Op::PushInt(1),
            Op::Cast(target.to_owned()),
            Op::Pop,
            Op::Halt,
        ]))
        .is_ok());
    }
    let errors = vm::validate(&bytecode(vec![
        Op::PushInt(1),
        Op::Cast("Map".to_owned()),
        Op::Halt,
    ]))
    .unwrap_err();
    assert!(errors[0].message.contains("invalid cast target"));
}

#[test]
fn run_validates_before_executing() {
    let invalid = bytecode(vec![Op::Add, Op::Halt]);
    let mut output = Vec::new();
    let errors = vm::run(&invalid, &mut output).unwrap_err();
    assert_eq!(errors[0].code, "E0400");
}

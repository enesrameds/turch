//! Bounded, deterministic fuzzing of the bytecode VM.
//!
//! Random instruction sequences (including jumps out of range, stack
//! underflows, and calls to missing functions) must always produce a
//! diagnostic, never a panic or a hang.

use std::collections::HashMap;

use turch::vm::{self, Bytecode, Chunk, Op};

fn next(seed: &mut u64) -> usize {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    (*seed >> 33) as usize
}

fn random_op(seed: &mut u64, position: usize, code_length: usize) -> Op {
    // Only forward jumps: backward jumps are legal infinite loops, and the VM
    // has no instruction budget, so the fuzz test must terminate by design.
    let forward = position + 1 + next(seed) % (code_length - position + 1);
    match next(seed) % 20 {
        0 => Op::PushInt(next(seed) as i64 - 10),
        1 => Op::PushFloat((next(seed) % 100) as f64),
        2 => Op::PushString(format!("s{}", next(seed) % 3)),
        3 => Op::PushBool(next(seed) % 2 == 0),
        4 => Op::PushVoid,
        5 => Op::Load(next(seed) % 4),
        6 => Op::Store(next(seed) % 4),
        7 => Op::Pop,
        8 => Op::Print,
        9 => Op::Add,
        10 => Op::Subtract,
        11 => Op::Multiply,
        12 => Op::Divide,
        13 => Op::Remainder,
        14 => Op::Equal,
        15 => Op::Negate,
        16 => Op::Not,
        17 => Op::Jump(forward),
        18 => Op::JumpIfFalse(forward),
        _ => Op::Call(format!("f{}", next(seed) % 2), next(seed) % 3),
    }
}

#[test]
fn random_bytecode_never_panics() {
    let mut seed = 0xfeed_face_u64;
    for _ in 0..300 {
        let length = next(&mut seed) % 30;
        let code: Vec<Op> = (0..length)
            .map(|position| random_op(&mut seed, position, length))
            .collect();
        let bytecode = Bytecode {
            main: Chunk {
                name: "main".to_owned(),
                params: Vec::new(),
                locals: 4,
                spans: vec![turch::token::Span::new(0, 0); code.len()],
                code,
            },
            functions: HashMap::new(),
        };
        let mut output: Vec<u8> = Vec::new();
        // Ok or Err are both legal; a panic or hang is not.
        let _ = vm::run(&bytecode, &mut output);
    }
}

#[test]
fn truncated_bytecode_never_panics() {
    // A chunk ending in the middle of an operation: the instruction pointer
    // runs past the end and must be a diagnostic.
    let bytecode = Bytecode {
        main: Chunk {
            name: "main".to_owned(),
            params: Vec::new(),
            locals: 0,
            spans: vec![turch::token::Span::new(0, 0); 2],
            code: vec![Op::PushInt(1), Op::Jump(99)],
        },
        functions: HashMap::new(),
    };
    let mut output: Vec<u8> = Vec::new();
    assert!(vm::run(&bytecode, &mut output).is_err());
}

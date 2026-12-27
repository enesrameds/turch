//! Generated interpreter-vs-VM differential testing (lab phases 5, 6, 39).
//!
//! The generator only emits the scalar subset the VM claims to support. For
//! every generated program:
//! - the interpreter must accept it (the generator emits valid, bounded code);
//! - if the VM accepts it, the outputs must be identical;
//! - an explicit `E0400` rejection is recorded, not treated as a divergence.

use turch_lab::{interpret, run_vm, Outcome, Rng};

const INT_BINARY: [&str; 5] = ["+", "-", "*", "/", "%"];

fn int_expr(rng: &mut Rng, vars: &[&str], depth: usize) -> String {
    if depth == 0 || rng.next() % 3 == 0 {
        if vars.is_empty() || rng.next() % 2 == 0 {
            return format!("{}", rng.range(0, 30));
        }
        return vars[rng.next() % vars.len()].to_owned();
    }
    let op = INT_BINARY[rng.next() % INT_BINARY.len()];
    let left = int_expr(rng, vars, depth - 1);
    let right = int_expr(rng, vars, depth - 1);
    if op == "/" || op == "%" {
        // Never divide by zero: `% 7` is in -6..=6, so `+ 8` is in 2..=14.
        return format!("(({left}) {op} (({right}) % 7 + 8))");
    }
    format!("(({left}) {op} ({right}))")
}

fn bool_expr(rng: &mut Rng, vars: &[&str], depth: usize) -> String {
    if depth == 0 {
        let left = int_expr(rng, vars, 1);
        let right = int_expr(rng, vars, 1);
        let op = ["<", "<=", ">", ">=", "==", "!="][rng.next() % 6];
        return format!("({left}) {op} ({right})");
    }
    match rng.next() % 3 {
        0 => format!("!({})", bool_expr(rng, vars, depth - 1)),
        1 => format!(
            "({}) && ({})",
            bool_expr(rng, vars, depth - 1),
            bool_expr(rng, vars, depth - 1)
        ),
        _ => format!(
            "({}) || ({})",
            bool_expr(rng, vars, depth - 1),
            bool_expr(rng, vars, depth - 1)
        ),
    }
}

fn program(rng: &mut Rng) -> String {
    let combine_body = int_expr(rng, &["a", "b"], 2);
    let adjust_cond = bool_expr(rng, &["x"], 1);
    let adjust_then = int_expr(rng, &["x"], 1);
    let adjust_else = int_expr(rng, &["x"], 1);
    let base = rng.range(0, 20);
    let step = rng.range(1, 9);
    let limit = rng.range(1, 15);
    let while_limit = rng.range(1, 10);
    let threshold = rng.range(0, 100);
    let branch_cond = bool_expr(rng, &["total"], 1);

    format!(
        "fn combine(a: Int, b: Int) -> Int {{\n    return {combine_body}\n}}\n\
         fn adjust(x: Int) -> Int {{\n    if {adjust_cond} {{ return {adjust_then} }}\n    return {adjust_else}\n}}\n\
         let base = {base}\nlet step = {step}\nlet total = 0\n\
         for i in 0..{limit} {{\n    total = total + combine(base, i) % 13\n}}\n\
         let k = 0\nwhile k < {while_limit} {{\n    total = total + adjust(k)\n    k = k + 1\n}}\n\
         if {branch_cond} {{\n    print(total)\n}} else {{\n    print(total + 1)\n}}\n\
         print(combine(total, step))\nprint(adjust(total))\n\
         if total > {threshold} {{ print(\"big\") }} else {{ print(\"small\") }}\n"
    )
}

#[test]
fn generated_scalar_programs_agree_between_interpreter_and_vm() {
    let mut rng = Rng::new(0x71_2026);
    let mut identical = 0;
    let mut rejected = 0;
    let mut divergences = Vec::new();

    for case in 0..300 {
        let source = program(&mut rng);
        let interpreted = interpret(&source);
        let vm = run_vm(&source);

        match (&interpreted, &vm) {
            (Outcome::Ok(expected), Outcome::Ok(actual)) => {
                if expected == actual {
                    identical += 1;
                } else {
                    divergences.push(format!(
                        "case {case}: output differs\n  interpreter: {expected:?}\n  vm: {actual:?}\n  source:\n{source}"
                    ));
                }
            }
            (Outcome::Ok(_), Outcome::Err(codes)) if codes.iter().all(|code| *code == "E0400") => {
                rejected += 1;
            }
            (Outcome::Ok(_), Outcome::Err(codes)) => {
                divergences.push(format!(
                    "case {case}: interpreter ran but VM failed with {codes:?}\n  source:\n{source}"
                ));
            }
            (Outcome::Err(codes), _) => {
                divergences.push(format!(
                    "case {case}: generated program was rejected by the interpreter: {codes:?}\n  source:\n{source}"
                ));
            }
            (Outcome::Panic(message), _) => {
                divergences.push(format!("case {case}: interpreter panicked: {message}"));
            }
            (_, Outcome::Panic(message)) => {
                divergences.push(format!("case {case}: VM panicked: {message}"));
            }
        }
    }

    eprintln!("generated parity: {identical} identical, {rejected} explicit E0400 rejections");
    assert!(divergences.is_empty(), "{}", divergences.join("\n\n"));
}

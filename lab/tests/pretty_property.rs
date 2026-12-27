//! Property-based validation of the AST printer / formatter path.
//!
//! Generates random but type-correct TURCH programs, then checks:
//! 1. the generated source compiles;
//! 2. printing is idempotent (print -> compile -> print);
//! 3. formatting preserves interpreter output exactly.
//!
//! Deterministic seed and bounded sizes keep failures reproducible.

use turch::{pretty, run_source};
use turch_lab::Rng;

struct Generator {
    rng: Rng,
    next_var: usize,
}

impl Generator {
    fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            next_var: 0,
        }
    }

    fn fresh(&mut self, prefix: &str) -> String {
        let name = format!("{prefix}{}", self.next_var);
        self.next_var += 1;
        name
    }

    fn int_expr(&mut self, vars: &[String], depth: usize) -> String {
        if depth == 0 || self.rng.next() % 3 == 0 {
            if vars.is_empty() || self.rng.bool() {
                return (self.rng.range(0, 20)).to_string();
            }
            return vars[self.rng.next() % vars.len()].clone();
        }
        let op = ["+", "-", "*"][self.rng.next() % 3];
        format!(
            "({} {} {})",
            self.int_expr(vars, depth - 1),
            op,
            self.int_expr(vars, depth - 1)
        )
    }

    fn bool_expr(&mut self, vars: &[String], depth: usize) -> String {
        if depth == 0 {
            let op = ["<", "<=", ">", ">=", "==", "!="][self.rng.next() % 6];
            return format!(
                "({} {} {})",
                self.int_expr(vars, 1),
                op,
                self.int_expr(vars, 1)
            );
        }
        match self.rng.next() % 3 {
            0 => format!("!({})", self.bool_expr(vars, depth - 1)),
            1 => format!(
                "({}) && ({})",
                self.bool_expr(vars, depth - 1),
                self.bool_expr(vars, depth - 1)
            ),
            _ => format!(
                "({}) || ({})",
                self.bool_expr(vars, depth - 1),
                self.bool_expr(vars, depth - 1)
            ),
        }
    }

    fn block(&mut self, vars: &mut Vec<String>, depth: usize) -> String {
        let mut out = String::new();
        for _ in 0..self.rng.range(1, 3) {
            match self.rng.next() % 4 {
                0 => {
                    let name = self.fresh("v");
                    let expr = self.int_expr(vars, 2);
                    out.push_str(&format!("let {name} = {expr}\n"));
                    vars.push(name);
                }
                1 if !vars.is_empty() => {
                    let name = vars[self.rng.next() % vars.len()].clone();
                    let expr = self.int_expr(vars, 2);
                    out.push_str(&format!("{name} = {expr}\n"));
                }
                2 => {
                    let expr = self.int_expr(vars, 2);
                    out.push_str(&format!("print({expr})\n"));
                }
                _ if depth > 0 => {
                    let condition = self.bool_expr(vars, 1);
                    let mut then_vars = vars.clone();
                    let then_block = self.block(&mut then_vars, depth - 1);
                    let mut else_vars = vars.clone();
                    let else_block = self.block(&mut else_vars, depth - 1);
                    out.push_str(&format!(
                        "if {condition} {{\n{then_block}}} else {{\n{else_block}}}\n"
                    ));
                }
                _ => {
                    let limit = self.rng.range(1, 6);
                    let loop_var = self.fresh("i");
                    let body = self.int_expr(vars, 2);
                    out.push_str(&format!(
                        "for {loop_var} in 0..{limit} {{\n    print({body} + {loop_var})\n}}\n"
                    ));
                }
            }
        }
        out
    }

    fn program(&mut self) -> String {
        let mut vars = Vec::new();
        let mut out = String::new();
        for function in 0..self.rng.range(0, 3) {
            let name = format!("f{function}");
            let a = self.int_expr(&vars, 1);
            let b = self.int_expr(&vars, 1);
            out.push_str(&format!(
                "fn {name}(p: Int, q: Int) -> Int {{\n    return p + q + {a} + {b}\n}}\n"
            ));
        }
        for _ in 0..self.rng.range(3, 7) {
            let name = self.fresh("v");
            let expr = self.int_expr(&vars, 2);
            out.push_str(&format!("let {name} = {expr}\n"));
            vars.push(name);
        }
        out.push_str(&self.block(&mut vars, 2));
        if let Some(last) = vars.last() {
            out.push_str(&format!("print({last})\n"));
        }
        out
    }
}

fn run(source: &str) -> String {
    let mut output = Vec::new();
    run_source(source, &mut output).unwrap_or_else(|errors| {
        panic!(
            "program should run: {:?}\n{source}",
            errors.iter().map(|e| e.code).collect::<Vec<_>>()
        )
    });
    String::from_utf8(output).unwrap()
}

#[test]
fn random_programs_survive_printing_with_identical_output() {
    let mut generator = Generator::new(0x5052_494e_5421);
    for case in 0..120 {
        let source = generator.program();
        let program = turch::compile(&source).unwrap_or_else(|errors| {
            panic!(
                "case {case}: generated source should compile: {:?}\n{source}",
                errors.iter().map(|e| e.code).collect::<Vec<_>>()
            )
        });
        let printed = pretty::print(&program);
        let reparsed = turch::compile(&printed).unwrap_or_else(|errors| {
            panic!(
                "case {case}: printed source should compile: {:?}\n{printed}",
                errors.iter().map(|e| e.code).collect::<Vec<_>>()
            )
        });
        assert_eq!(
            printed,
            pretty::print(&reparsed),
            "case {case}: printer is not idempotent\n{source}"
        );
        assert_eq!(
            run(&source),
            run(&printed),
            "case {case}: formatting changed behavior\noriginal:\n{source}\nprinted:\n{printed}"
        );
    }
}

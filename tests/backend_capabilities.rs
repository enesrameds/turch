//! Binds the capability matrix (`turch backends`) to actual backend behavior:
//! every feature claimed `Yes` must be accepted by that backend, every `No`
//! must be rejected explicitly.

use turch::backend::{backends, Support};
use turch::ir::IrProgram;
use turch::{run_source, run_vm_source};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Executor {
    Interpreter,
    Vm,
    Ir,
    C,
    Wasm,
}

fn executor(name: &str) -> Option<Executor> {
    match name {
        "interpreter" => Some(Executor::Interpreter),
        "vm" => Some(Executor::Vm),
        "ir" => Some(Executor::Ir),
        "c" => Some(Executor::C),
        "wasm" => Some(Executor::Wasm),
        // The polyglot backends need a host process; covered by their own suites.
        _ => None,
    }
}

fn representative(feature: &str) -> Option<&'static str> {
    Some(match feature {
        "scalars" => "print(1 + 2)\n",
        "functions" => "fn f(x: Int) -> Int {\n    return x\n}\nprint(f(1))\n",
        "closures" => "let f = fn(x: Int) -> Int {\n    return x\n}\nprint(f(1))\n",
        "structures" => "struct P {\n    x: Int,\n}\nlet p = P { x: 1 }\nprint(p.x)\n",
        "collections" => "let a = [1, 2]\nprint(a[0])\n",
        "enums_match" => "enum C {\n    A,\n}\nmatch C.A {\n    A => print(1),\n}\n",
        "result_option" => "fn f() -> Result[Int, String] {\n    return Ok(1)\n}\nprint(f())\n",
        "traits" => "trait T {\n    fn m(self) -> Int\n}\nstruct S {\n    x: Int,\n}\nimpl T for S {\n    fn m(self) -> Int { return self.x }\n}\nlet s = S { x: 1 }\nprint(s.m())\n",
        "modules_stdlib" => "import math\nprint(math.abs(-1))\n",
        // host_bridge is polyglot-only, no TURCH program.
        _ => return None,
    })
}

fn lower(source: &str) -> Result<IrProgram, String> {
    let tokens = turch::lexer::lex(source).map_err(|d| format!("{d:?}"))?;
    let program = turch::parser::parse(&tokens).map_err(|d| format!("{d:?}"))?;
    turch::checker::check(&program).map_err(|d| format!("{d:?}"))?;
    let mut ir = IrProgram::lower(&program)?;
    ir.fold_constants();
    Ok(ir)
}

/// `Ok(())` when accepted, `Err(())` when rejected explicitly.
fn accepted(executor: Executor, source: &str) -> bool {
    match executor {
        Executor::Interpreter => {
            let mut output = Vec::new();
            run_source(source, &mut output).is_ok()
        }
        Executor::Vm => {
            let mut output = Vec::new();
            run_vm_source(source, &mut output).is_ok()
        }
        Executor::Ir => lower(source).is_ok(),
        Executor::C => lower(source).and_then(|ir| ir.emit_c("main")).is_ok(),
        Executor::Wasm => lower(source).and_then(|ir| ir.emit_wasm("main")).is_ok(),
    }
}

#[test]
fn capability_matrix_matches_actual_backend_behavior() {
    let mut mismatches = Vec::new();
    for backend in backends() {
        let Some(executor) = executor(backend.name) else {
            continue;
        };
        for (feature, support) in &backend.features {
            let Some(source) = representative(feature) else {
                continue;
            };
            let works = accepted(executor, source);
            match support {
                Support::Yes if !works => {
                    mismatches.push(format!("{} claims {feature} but rejects it", backend.name))
                }
                Support::No if works => mismatches.push(format!(
                    "{} claims no {feature} but accepts it",
                    backend.name
                )),
                _ => {}
            }
        }
    }
    assert!(mismatches.is_empty(), "{mismatches:#?}");
}

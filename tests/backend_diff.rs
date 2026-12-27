//! Backend differential testing: interpreter, VM, C, and WASM must agree on the
//! shared scalar subset.
//!
//! Recorded known differences (not compared as errors):
//! - C and WASM print `Bool` as `0/1`, the TURCH engines print `true/false`.
//    The corpus below prints numbers only.
//! - C and WASM support straight-line code only, the VM adds functions.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use turch::ir::IrProgram;
use turch::{run_source, run_vm_source};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

const CORPUS: &[&str] = &[
    "print(1 + 2 * 3)\n",
    "let x = 10\nprint(x / 3)\nprint(x % 3)\n",
    "let a = 7\nlet b = 3\nprint(a - b)\nprint(a * b)\n",
    "print(0 - 5)\n",
    "let n = 5\nlet total = 0\nwhile n > 0 {\n    total = total + n\n    n = n - 1\n}\nprint(total)\n",
];

fn interpreter_output(source: &str) -> Vec<String> {
    let mut output = Vec::new();
    run_source(source, &mut output).unwrap();
    lines(output)
}

fn vm_output(source: &str) -> Vec<String> {
    let mut output = Vec::new();
    run_vm_source(source, &mut output).unwrap();
    lines(output)
}

fn lines(output: Vec<u8>) -> Vec<String> {
    String::from_utf8(output)
        .unwrap()
        .replace("\r\n", "\n")
        .lines()
        .map(str::to_owned)
        .collect()
}

fn lower(source: &str) -> IrProgram {
    let tokens = turch::lexer::lex(source).unwrap();
    let program = turch::parser::parse(&tokens).unwrap();
    turch::checker::check(&program).unwrap();
    let mut ir = IrProgram::lower(&program).unwrap();
    ir.fold_constants();
    ir
}

fn temp_dir() -> PathBuf {
    let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir =
        std::env::temp_dir().join(format!("turch_backend_diff_{}_{}", std::process::id(), id));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn gcc_available() -> bool {
    Command::new("gcc").arg("--version").output().is_ok()
}

fn node_available() -> bool {
    Command::new("node").arg("--version").output().is_ok()
}

fn c_output(source: &str) -> Vec<String> {
    let c = lower(source).emit_c("main").unwrap();
    let dir = temp_dir();
    let c_path = dir.join("program.c");
    let exe_path = dir.join(if cfg!(windows) {
        "program.exe"
    } else {
        "program"
    });
    std::fs::write(&c_path, c).unwrap();
    let compile = Command::new("gcc")
        .arg(&c_path)
        .arg("-o")
        .arg(&exe_path)
        .output()
        .unwrap();
    assert!(
        compile.status.success(),
        "gcc failed: {}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let executed = Command::new(&exe_path).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(executed.status.success());
    lines(executed.stdout)
}

fn wasm_output(source: &str) -> Option<Vec<String>> {
    // The WASM prototype has no branches: a program with control flow is an
    // explicit rejection, not a divergence.
    let wasm = lower(source).emit_wasm("main").ok()?;
    let dir = temp_dir();
    let wasm_path = dir.join("program.wasm");
    let harness_path = dir.join("run.mjs");
    std::fs::write(&wasm_path, wasm).unwrap();
    std::fs::write(
        &harness_path,
        r#"import { readFileSync } from "node:fs";
const bytes = readFileSync(process.argv[2]);
const lines = [];
const instance = new WebAssembly.Instance(new WebAssembly.Module(bytes), {
  env: { print: (value) => lines.push(String(value)) },
});
instance.exports.run();
console.log(JSON.stringify(lines));
"#,
    )
    .unwrap();
    let output = Command::new("node")
        .arg(&harness_path)
        .arg(&wasm_path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "node failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let inner = stdout.trim().trim_start_matches('[').trim_end_matches(']');
    let _ = std::fs::remove_dir_all(&dir);
    Some(if inner.trim().is_empty() {
        Vec::new()
    } else {
        inner
            .split(',')
            .map(|item| item.trim().trim_matches('"').to_owned())
            .collect()
    })
}

#[test]
fn all_backends_agree_on_the_shared_subset() {
    let mut divergences = Vec::new();
    for source in CORPUS {
        let expected = interpreter_output(source);
        let vm = vm_output(source);
        if vm != expected {
            divergences.push(format!("VM {source:?}: {vm:?} != {expected:?}"));
        }
        if gcc_available() {
            let c = c_output(source);
            if c != expected {
                divergences.push(format!("C {source:?}: {c:?} != {expected:?}"));
            }
        }
        if node_available() {
            if let Some(wasm) = wasm_output(source) {
                if wasm != expected {
                    divergences.push(format!("WASM {source:?}: {wasm:?} != {expected:?}"));
                }
            }
        }
    }
    assert!(
        divergences.is_empty(),
        "backend divergences: {divergences:#?}"
    );
}

#[test]
fn unsupported_constructs_are_rejected_not_miscompiled() {
    // Functions: C and WASM reject them explicitly; the VM supports them.
    let source = "fn double(x: Int) -> Int {\n    return x * 2\n}\nprint(double(2))\n";
    assert_eq!(interpreter_output(source), vec!["4"]);
    assert_eq!(vm_output(source), vec!["4"]);
    let error = lower(source).emit_c("main").unwrap_err();
    assert!(error.contains("function calls"), "{error}");
    let error = lower(source).emit_wasm("main").unwrap_err();
    assert!(
        error.contains("single straight-line block") || error.contains("not support"),
        "{error}"
    );
}

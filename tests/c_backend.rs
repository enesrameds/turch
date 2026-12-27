//! C backend validation with a real C compiler (gcc when installed).
//!
//! The C prototype is emitted from the IR scalar subset. These tests compile
//! and execute the generated C and compare it with the tree-walking
//! interpreter, and they pin the documented differences instead of hiding them.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

use turch::ir::IrProgram;
use turch::{check_source, run_source};

fn gcc_available() -> bool {
    Command::new("gcc").arg("--version").output().is_ok()
}

fn lower(source: &str) -> IrProgram {
    let tokens = turch::lexer::lex(source).unwrap();
    let program = turch::parser::parse(&tokens).unwrap();
    check_source(source).unwrap();
    let mut ir = IrProgram::lower(&program).unwrap();
    ir.fold_constants();
    ir
}

fn interpreter_output(source: &str) -> Vec<String> {
    let mut output = Vec::new();
    run_source(source, &mut output).unwrap();
    String::from_utf8(output)
        .unwrap()
        .replace("\r\n", "\n")
        .lines()
        .map(str::to_owned)
        .collect()
}

/// Compile the generated C and run it: `(exit code, stdout, stderr)`.
fn run_c(source: &str) -> (i32, String, String) {
    let c = lower(source).emit_c("main").unwrap();
    // Unique per call: tests run in parallel.
    let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir: PathBuf =
        std::env::temp_dir().join(format!("turch_c_validate_{}_{}", std::process::id(), id));
    std::fs::create_dir_all(&dir).unwrap();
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
    (
        executed.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&executed.stdout).replace("\r\n", "\n"),
        String::from_utf8_lossy(&executed.stderr).replace("\r\n", "\n"),
    )
}

#[test]
fn arithmetic_and_control_flow_match_the_interpreter() {
    if !gcc_available() {
        eprintln!("skipping: gcc is not installed");
        return;
    }
    let source = "let total = 0\nlet i = 0\nwhile i < 5 {\n    if i % 2 == 0 {\n        total = total + i\n    } else {\n        total = total + 10\n    }\n    i = i + 1\n}\nprint(total)\n";
    let (code, stdout, _stderr) = run_c(source);
    assert_eq!(code, 0);
    let expected = interpreter_output(source);
    assert_eq!(stdout.lines().collect::<Vec<_>>(), expected);
    assert_eq!(expected, vec!["26"]);
}

#[test]
fn nested_conditions_match_the_interpreter() {
    if !gcc_available() {
        eprintln!("skipping: gcc is not installed");
        return;
    }
    let source = "let a = 3\nlet b = 4\nlet result = 0\nif a < b {\n    if b > 3 {\n        result = a * b\n    } else {\n        result = a + b\n    }\n} else {\n    result = 0\n}\nprint(result)\n";
    let (code, stdout, _stderr) = run_c(source);
    assert_eq!(code, 0);
    assert_eq!(stdout.trim(), "12");
}

#[test]
fn integer_overflow_is_trapped() {
    if !gcc_available() {
        eprintln!("skipping: gcc is not installed");
        return;
    }
    let source = "let big = 9223372036854775807\nprint(big + 1)\n";
    let (code, _stdout, stderr) = run_c(source);
    assert_ne!(code, 0);
    assert!(stderr.contains("turch overflow"), "{stderr}");
}

#[test]
fn division_by_zero_is_trapped() {
    if !gcc_available() {
        eprintln!("skipping: gcc is not installed");
        return;
    }
    let source = "let zero = 0\nprint(1 / zero)\n";
    let (code, _stdout, stderr) = run_c(source);
    assert_ne!(code, 0);
    assert!(stderr.contains("division by zero"), "{stderr}");
}

#[test]
fn boolean_printing_differs_and_is_documented() {
    if !gcc_available() {
        eprintln!("skipping: gcc is not installed");
        return;
    }
    // Known limitation of the prototype: Bool is represented as int64, so
    // printing a comparison yields 0/1 instead of true/false.
    let source = "print(1 < 2)\n";
    let (code, stdout, _stderr) = run_c(source);
    assert_eq!(code, 0);
    assert_eq!(stdout.trim(), "1");
    assert_eq!(interpreter_output(source), vec!["true"]);
}

#[test]
fn linked_runtime_is_split_into_translation_units() {
    let ir = lower("print(1 + 2)\n");
    let program = ir.emit_c_linked("main").unwrap();
    assert!(
        program.contains("#include \"turch_runtime.h\""),
        "{program}"
    );
    assert!(!program.contains("turch_add(int64_t"), "{program}");
    assert!(program.contains("turch_print(stack[--sp]);"), "{program}");

    let header = IrProgram::runtime_header();
    assert!(header.contains("extern int64_t stack[1024];"), "{header}");
    assert!(
        header.contains("int64_t turch_add(int64_t a, int64_t b);"),
        "{header}"
    );
    assert!(
        header.contains("void turch_print(int64_t value);"),
        "{header}"
    );

    let runtime = IrProgram::runtime_source();
    assert!(
        runtime.contains("#include \"turch_runtime.h\""),
        "{runtime}"
    );
    assert!(
        runtime.contains("int64_t turch_add(int64_t a, int64_t b) {"),
        "{runtime}"
    );
    assert!(
        runtime.contains("void turch_print(int64_t value) {"),
        "{runtime}"
    );
}

#[test]
fn c_abi_header_is_emitted() {
    // No compiler needed: the ABI v0 marker and runtime helper names.
    let c = lower("print(1)\n").emit_c("main").unwrap();
    assert!(c.starts_with("/* TURCH ABI 0"), "{c}");
    assert!(c.contains("turch_add"), "{c}");
    assert!(!c.contains("int64_t add("), "{c}");
}

#[test]
fn if_without_else_matches_the_interpreter() {
    if !gcc_available() {
        eprintln!("skipping: gcc is not installed");
        return;
    }
    let source = "let value = 0\nlet flag = true\nif flag {\n    value = 5\n}\nprint(value)\n";
    let (code, stdout, _stderr) = run_c(source);
    assert_eq!(code, 0);
    let expected = interpreter_output(source);
    assert_eq!(stdout.lines().collect::<Vec<_>>(), expected);
}

#[test]
fn nested_while_matches_the_interpreter() {
    if !gcc_available() {
        eprintln!("skipping: gcc is not installed");
        return;
    }
    let source = "let outer = 0\nlet total = 0\nwhile outer < 3 {\n    let inner = 0\n    while inner < 2 {\n        total = total + outer * 10 + inner\n        inner = inner + 1\n    }\n    outer = outer + 1\n}\nprint(total)\n";
    let (code, stdout, _stderr) = run_c(source);
    assert_eq!(code, 0);
    let expected = interpreter_output(source);
    assert_eq!(stdout.lines().collect::<Vec<_>>(), expected);
}

#[test]
fn calls_are_rejected_by_the_c_prototype() {
    let source = "fn add(a: Int, b: Int) -> Int {\n    return a + b\n}\nprint(add(1, 2))\n";
    let error = lower(source).emit_c("main").unwrap_err();
    assert!(error.contains("function calls"), "{error}");
}

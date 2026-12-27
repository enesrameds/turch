//! Debugger prototype tests: breakpoints, stepping, inspection, and quit -
//! driven through the real interpreter with scripted commands.

use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

struct Program {
    path: PathBuf,
}

impl Program {
    fn new(source: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("turch_debug_{}_{}.turch", std::process::id(), id));
        fs::write(&path, source).unwrap();
        Self { path }
    }

    /// Run the debugger with scripted commands; returns the combined output.
    fn debug(&self, breakpoints: &[usize], commands: &str) -> String {
        let mut output: Vec<u8> = Vec::new();
        turch::debug::run(
            &self.path,
            breakpoints,
            Cursor::new(commands.as_bytes().to_vec()),
            &mut output,
        )
        .expect("debug session should finish");
        String::from_utf8(output).unwrap().replace("\r\n", "\n")
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[test]
fn breakpoint_pauses_and_variables_are_inspectable() {
    let program = Program::new("let x = 1\nlet y = 2\nprint(x + y)\n");
    // The session starts paused at the first statement; `continue` reaches the
    // breakpoint on line 2.
    let output = program.debug(&[2], "continue\nvars\np x\np missing\nquit\n");
    assert!(output.contains(":2\n"), "{output}");
    assert!(output.contains("x = 1"), "{output}");
    assert!(output.contains("no binding `missing`"), "{output}");
}

#[test]
fn stepping_advances_one_statement_at_a_time() {
    let program = Program::new("let a = 1\nlet b = 2\nlet c = 3\n");
    let output = program.debug(&[], "step\nstep\nquit\n");
    assert!(output.matches("paused at").count() >= 3, "{output}");
}

#[test]
fn continue_runs_to_the_end_and_prints_program_output() {
    let program = Program::new("let x = 1\nprint(\"MARK\")\n");
    let output = program.debug(&[], "continue\n");
    assert!(output.contains("paused at"), "{output}");
    assert!(output.contains("MARK"), "{output}");
}

#[test]
fn quit_stops_execution() {
    let program = Program::new("print(\"BEFORE\")\nprint(\"AFTER\")\n");
    let output = program.debug(&[1], "quit\n");
    assert!(output.contains("paused at"), "{output}");
    assert!(!output.contains("BEFORE"), "{output}");
    assert!(!output.contains("AFTER"), "{output}");
}

#[test]
fn breakpoints_can_be_added_at_the_prompt() {
    let program = Program::new("let x = 1\nlet y = 2\nlet z = 3\n");
    let output = program.debug(&[], "break 3\ncontinue\nquit\n");
    assert!(output.contains("breakpoint at line 3"), "{output}");
    assert!(output.contains(":3\n"), "{output}");
}

#[test]
fn out_of_range_breakpoints_are_rejected() {
    // Lab finding LAB-LIVE-020: --break 99 was silently accepted.
    let program = Program::new("let x = 1\n");
    let mut output: Vec<u8> = Vec::new();
    let errors =
        turch::debug::run(&program.path, &[99], Cursor::new(Vec::new()), &mut output).unwrap_err();
    assert_eq!(errors[0].code, "E0108");
    assert!(errors[0].message.contains("99"), "{}", errors[0].message);

    let mut output: Vec<u8> = Vec::new();
    let errors =
        turch::debug::run(&program.path, &[0], Cursor::new(Vec::new()), &mut output).unwrap_err();
    assert_eq!(errors[0].code, "E0108");
}

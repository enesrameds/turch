//! Interactive debugger prototype: breakpoints, stepping, variable and stack
//! inspection over the real interpreter.
//!
//! Usage: `turch debug <file> [--break <line>]...`
//! Commands at a pause: `continue`/`c`, `step`/`s`, `vars`, `print <name>`/`p`,
//! `bt`, `break <line>`, `quit`/`q`.
//!
//! The debugger pauses before each statement of the program. Execution is
//! controlled by the hook's return value, so the debugger can stop, step, or
//! resume real execution - it is not a source printer.

use std::cell::RefCell;
use std::collections::HashSet;
use std::io::{BufRead, Write};
use std::rc::Rc;

use crate::diagnostics::Diagnostic;
use crate::interpreter::{DebugAction, DebugHook, Session};
use crate::token::Span;

/// Result of a debug session: program diagnostics (the debugger's own quit is
/// not an error).
pub fn run(
    path: &std::path::Path,
    breakpoints: &[usize],
    input: impl BufRead + 'static,
    output: &mut impl Write,
) -> Result<(), Vec<Diagnostic>> {
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            return Err(vec![Diagnostic::new(
                "E0241",
                format!("Cannot read `{}`: {error}", path.display()),
                None,
            )])
        }
    };
    let program = crate::compile_file(path)?;
    // A breakpoint outside the file would silently never trigger
    // (Lab finding LAB-LIVE-020).
    let line_count = source.lines().count();
    for breakpoint in breakpoints {
        if *breakpoint == 0 || *breakpoint > line_count {
            return Err(vec![Diagnostic::new(
                "E0108",
                format!(
                    "Breakpoint line {breakpoint} is outside `{}` ({line_count} lines)",
                    path.display()
                ),
                None,
            )
            .with_help("Use a 1-based line number within the file.")]);
        }
    }
    let debugger = Rc::new(RefCell::new(CliDebugger {
        input,
        output: Vec::new(),
        breakpoints: breakpoints.iter().copied().collect(),
        stepping: true,
        file_name: path.display().to_string(),
        source: source.clone(),
        quit: false,
    }));

    let mut session = Session::new();
    session.set_debugger(debugger.clone());
    let result = session.load_program_to(&program, output);

    let debugger = debugger.borrow();
    output
        .write_all(&debugger.output)
        .map_err(|error| vec![Diagnostic::new("E0401", error.to_string(), None)])?;
    if debugger.quit {
        return Ok(());
    }
    result
}

struct CliDebugger<R: BufRead> {
    input: R,
    output: Vec<u8>,
    breakpoints: HashSet<usize>,
    stepping: bool,
    file_name: String,
    source: String,
    quit: bool,
}

impl<R: BufRead + 'static> CliDebugger<R> {
    fn line_of(&self, span: Span) -> usize {
        self.source[..span.start.min(self.source.len())]
            .matches('\n')
            .count()
            + 1
    }

    fn prompt(&mut self, variables: &[(String, String)], call_depth: usize) -> DebugAction {
        loop {
            self.output.extend_from_slice(b"(dbg) ");
            let mut line = String::new();
            match self.input.read_line(&mut line) {
                Ok(0) | Err(_) => {
                    self.quit = true;
                    return DebugAction::Quit;
                }
                Ok(_) => {}
            }
            let command = line.trim().to_owned();
            let mut parts = command.splitn(2, ' ');
            let verb = parts.next().unwrap_or("");
            let argument = parts.next().unwrap_or("").trim();
            match verb {
                "" | "c" | "continue" => {
                    self.stepping = false;
                    return DebugAction::Continue;
                }
                "s" | "step" | "n" | "next" => {
                    self.stepping = true;
                    return DebugAction::Step;
                }
                "q" | "quit" => {
                    self.quit = true;
                    return DebugAction::Quit;
                }
                "bt" | "stack" => {
                    let text = format!("call depth: {call_depth}\n");
                    self.output.extend_from_slice(text.as_bytes());
                }
                "vars" | "list" => {
                    let mut text = String::new();
                    for (name, value) in variables {
                        text.push_str(&format!("{name} = {value}\n"));
                    }
                    if text.is_empty() {
                        text.push_str("no bindings\n");
                    }
                    self.output.extend_from_slice(text.as_bytes());
                }
                "p" | "print" => {
                    let found = variables
                        .iter()
                        .find(|(name, _)| name == argument)
                        .map(|(_, value)| value.clone());
                    let text = match found {
                        Some(value) => format!("{argument} = {value}\n"),
                        None => format!("no binding `{argument}`\n"),
                    };
                    self.output.extend_from_slice(text.as_bytes());
                }
                "b" | "break" => match argument.parse::<usize>() {
                    Ok(line) => {
                        self.breakpoints.insert(line);
                        self.output
                            .extend_from_slice(format!("breakpoint at line {line}\n").as_bytes());
                    }
                    Err(_) => self.output.extend_from_slice(b"usage: break <line>\n"),
                },
                other => {
                    let text = format!("unknown command `{other}` (try: continue, step, vars, print, bt, break, quit)\n");
                    self.output.extend_from_slice(text.as_bytes());
                }
            }
        }
    }
}

impl<R: BufRead + 'static> DebugHook for CliDebugger<R> {
    fn on_statement(
        &mut self,
        span: Span,
        variables: &[(String, String)],
        call_depth: usize,
    ) -> DebugAction {
        let line = self.line_of(span);
        if !self.stepping && !self.breakpoints.contains(&line) {
            return DebugAction::Continue;
        }
        let text = format!("paused at {}:{line}\n", self.file_name);
        self.output.extend_from_slice(text.as_bytes());
        self.prompt(variables, call_depth)
    }
}

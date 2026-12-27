//! Interactive REPL over a persistent [`Session`].
//!
//! Each line is parsed and executed in the same session, so variables and
//! functions persist. A line that is a single expression echoes its value.
//! Lines starting with `:` are commands (`:help`, `:quit`, `:reset`).
//!
//! Limitations: snippets are not statically type-checked across lines (the
//! session has no incremental checker), imports are rejected, and multi-line
//! blocks are not supported (one statement per line).

use std::io::{BufRead, Write};

use crate::interpreter::Session;

/// Run the REPL until end of input or `:quit`. Returns the exit code.
pub fn run(input: impl BufRead, output: &mut impl Write) -> i32 {
    let interactive = {
        use std::io::IsTerminal;
        std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
    };
    let mut input = input;
    let mut session = Session::new();
    // Lines accumulated for a multi-line construct that is not complete yet.
    let mut pending = String::new();
    loop {
        if interactive {
            let prompt = if pending.is_empty() {
                "turch> "
            } else {
                "... "
            };
            let _ = write!(output, "{prompt}");
            let _ = output.flush();
        }
        let mut line = String::new();
        match input.read_line(&mut line) {
            Ok(0) => {
                if !pending.trim().is_empty() {
                    let _ = writeln!(output, "Incomplete input discarded.");
                }
                break;
            }
            Ok(_) => {}
            Err(_) => break,
        }
        let text = line.trim_end_matches(['\r', '\n']).to_owned();
        if pending.is_empty() && text.trim().is_empty() {
            continue;
        }
        if text.trim_start().starts_with(':') {
            // Commands work even while a multi-line snippet is pending, so
            // `:quit` is never swallowed as code.
            if !pending.is_empty() {
                let _ = writeln!(output, "Discarded incomplete input.");
                pending.clear();
            }
            let command = text.trim().strip_prefix(':').unwrap_or("");
            match command {
                "quit" | "exit" | "q" => break,
                "help" | "h" => {
                    let _ = writeln!(
                        output,
                        "Commands: :help  :quit  :reset  :env\nWrite TURCH statements (multi-line input continues until it parses); a single expression echoes its value."
                    );
                }
                "reset" => {
                    session = Session::new();
                    let _ = writeln!(output, "Session reset.");
                }
                "env" => {
                    let (bindings, unconvertible) = session.bindings();
                    let crate::polyglot::json::Json::Object(entries) = bindings else {
                        let _ = writeln!(output, "No bindings.");
                        let _ = output.flush();
                        continue;
                    };
                    for (name, value) in entries {
                        let _ = writeln!(output, "{name} = {}", value.render());
                    }
                    for (name, reason) in unconvertible {
                        let _ = writeln!(output, "{name} = <{reason}>");
                    }
                    if session.bindings().0 == crate::polyglot::json::Json::Object(Vec::new()) {
                        let _ = writeln!(output, "No bindings.");
                    }
                }
                other => {
                    let _ = writeln!(output, "Unknown command `:{other}`. Try :help.");
                }
            }
            let _ = output.flush();
            continue;
        }

        pending.push_str(&text);
        pending.push('\n');
        if is_incomplete(&pending) {
            continue;
        }
        let snippet = std::mem::take(&mut pending);
        let mut captured: Vec<u8> = Vec::new();
        match session.eval_render(&snippet, &mut captured) {
            Ok(rendered) => {
                let _ = output.write_all(&captured);
                if let Some(rendered) = rendered {
                    let _ = writeln!(output, "{rendered}");
                }
            }
            Err(diagnostics) => {
                let _ = output.write_all(&captured);
                for diagnostic in &diagnostics {
                    let _ = write!(output, "{}", diagnostic.render("<repl>", &snippet));
                }
            }
        }
        let _ = output.flush();
    }
    0
}

/// True when the source so far ends inside a construct (the parser reports
/// an unexpected end of file), so the REPL should keep reading lines.
fn is_incomplete(source: &str) -> bool {
    let Ok(tokens) = crate::lexer::lex(source) else {
        return false;
    };
    match crate::parser::parse(&tokens) {
        Ok(_) => false,
        Err(diagnostics) => diagnostics.iter().any(|d| d.code == "E0102"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session_output(input: &str) -> String {
        let mut output: Vec<u8> = Vec::new();
        run(input.as_bytes(), &mut output);
        String::from_utf8(output).unwrap().replace("\r\n", "\n")
    }

    #[test]
    fn variables_and_functions_persist() {
        let output = session_output(
            "let x = 10\nx + 5\nfn double(n: Int) -> Int { return n * 2 }\ndouble(x)\n",
        );
        assert_eq!(output, "15\n20\n");
    }

    #[test]
    fn errors_do_not_end_the_session() {
        let output = session_output("let y = 1\nlet bad = 1 / 0\ny + 1\n");
        assert!(output.contains("E0301"), "{output}");
        assert!(output.ends_with("2\n"), "{output}");
    }

    #[test]
    fn multiline_input_is_collected() {
        let output = session_output(
            "fn add(a: Int, b: Int) -> Int {\n    return a + b\n}\nprint(add(1, 2))\n",
        );
        assert_eq!(output, "3\n");
    }

    #[test]
    fn env_lists_bindings() {
        let output = session_output("let value = 41\n:env\n:quit\n");
        assert!(output.contains("value = 41"), "{output}");
    }

    #[test]
    fn commands_work_during_multiline_input() {
        // `:quit` inside a pending block must not be treated as code.
        let output = session_output("if true {\n:quit\nprint(1)\n");
        assert!(output.contains("Discarded incomplete input."), "{output}");
        assert!(!output.contains("1\n"), "{output}");
    }

    #[test]
    fn incomplete_input_at_eof_is_discarded() {
        let output = session_output("if true {\n");
        assert!(output.contains("Incomplete input discarded."), "{output}");
    }

    #[test]
    fn commands_control_the_session() {
        let output = session_output("let z = 1\n:reset\nz\n:quit\nlet never = 1\n");
        assert!(output.contains("Session reset."), "{output}");
        assert!(output.contains("E0308"), "{output}");
        assert!(!output.contains("never"), "{output}");
    }
}

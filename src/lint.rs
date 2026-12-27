//! Linter for the checked TURCH AST.
//!
//! Currently one rule is implemented: unreachable statements after `return`,
//! `break`, or `continue` in the same block (`W0001`). Warnings never change
//! the exit code. More rules (unused bindings, suspicious conversions) are
//! planned and documented in the CLI reference.

use crate::ast::{Block, Expr, Item, Program, Stmt};
use crate::diagnostics::Diagnostic;

/// Lint a checked program and return warnings with source spans.
pub fn lint(program: &Program) -> Vec<Diagnostic> {
    let mut warnings = Vec::new();
    for item in &program.items {
        match item {
            Item::Statement(statement) => lint_statement(statement, &mut warnings),
            Item::Function(function) => lint_block(&function.body, &mut warnings),
            Item::Impl(declaration) => {
                for method in &declaration.methods {
                    lint_block(&method.body, &mut warnings);
                }
            }
            Item::Trait(declaration) => {
                // Default method bodies are real code too (Lab finding
                // LAB-LIVE-036).
                for method in &declaration.methods {
                    if let Some(body) = &method.body {
                        lint_block(body, &mut warnings);
                    }
                }
            }
            _ => {}
        }
    }
    warnings
}

fn lint_block(block: &Block, warnings: &mut Vec<Diagnostic>) {
    let mut diverged: Option<&Stmt> = None;
    for statement in &block.statements {
        if let Some(previous) = diverged.take() {
            warnings.push(
                Diagnostic::new("W0001", "Unreachable statement", Some(statement.span()))
                    .with_help("Remove it, or move it before the control-flow statement.")
                    .with_note(format!(
                        "Execution never continues past the `{}` above.",
                        kind(previous)
                    )),
            );
            break;
        }
        if diverges(statement) {
            diverged = Some(statement);
        }
        lint_statement(statement, warnings);
    }
}

fn lint_statement(statement: &Stmt, warnings: &mut Vec<Diagnostic>) {
    match statement {
        Stmt::If {
            condition,
            then_block,
            else_block,
            ..
        } => {
            if let Expr::Bool { value, span } = condition {
                warnings.push(
                    Diagnostic::new(
                        "W0002",
                        format!("`if {value}` is always {value}"),
                        Some(*span),
                    )
                    .with_help("Remove the condition or use the branch directly."),
                );
            }
            empty_block(then_block, warnings);
            lint_block(then_block, warnings);
            if let Some(else_block) = else_block {
                empty_block(else_block, warnings);
                lint_block(else_block, warnings);
            }
        }
        Stmt::For { body, .. } | Stmt::ForEach { body, .. } | Stmt::While { body, .. } => {
            empty_block(body, warnings);
            lint_block(body, warnings);
        }
        _ => {}
    }
}

fn empty_block(block: &Block, warnings: &mut Vec<Diagnostic>) {
    if block.statements.is_empty() {
        warnings.push(
            Diagnostic::new("W0003", "Empty block", Some(block.span))
                .with_help("Remove the block or add the statements it is meant to run."),
        );
    }
}

fn diverges(statement: &Stmt) -> bool {
    matches!(
        statement,
        Stmt::Return { .. } | Stmt::Break { .. } | Stmt::Continue { .. }
    )
}

fn kind(statement: &Stmt) -> &'static str {
    match statement {
        Stmt::Return { .. } => "return",
        Stmt::Break { .. } => "break",
        Stmt::Continue { .. } => "continue",
        _ => "statement",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check_source;

    fn warning_codes(source: &str) -> Vec<&'static str> {
        check_source(source).unwrap();
        let tokens = crate::lexer::lex(source).unwrap();
        let program = crate::parser::parse(&tokens).unwrap();
        lint(&program).iter().map(|warning| warning.code).collect()
    }

    #[test]
    fn unreachable_after_return_is_reported() {
        let source = "fn f() -> Int {\n    return 1\n    print(2)\n}\n";
        assert_eq!(warning_codes(source), vec!["W0001"]);
    }

    #[test]
    fn unreachable_after_break_and_continue() {
        assert_eq!(
            warning_codes("for i in 0..3 {\n    break\n    print(i)\n}\n"),
            vec!["W0001"]
        );
        assert_eq!(
            warning_codes("for i in 0..3 {\n    continue\n    print(i)\n}\n"),
            vec!["W0001"]
        );
    }

    #[test]
    fn literal_conditions_are_reported() {
        let source = "if true {\n    print(1)\n}\nif false {\n    print(2)\n}\n";
        assert_eq!(warning_codes(source), vec!["W0002", "W0002"]);
    }

    #[test]
    fn empty_blocks_are_reported() {
        assert_eq!(warning_codes("while 1 < 2 {\n}\n"), vec!["W0003"]);
        assert_eq!(
            warning_codes("if true {\n} else {\n    print(1)\n}\n"),
            vec!["W0002", "W0003"]
        );
    }

    #[test]
    fn trait_default_bodies_are_linted() {
        // Lab finding LAB-LIVE-036.
        assert_eq!(
            warning_codes("trait T {\n    fn m(self) -> Int {\n        return 1\n        print(2)\n    }\n}\n"),
            vec!["W0001"]
        );
    }

    #[test]
    fn reachable_code_has_no_warnings() {
        assert!(warning_codes(
            "fn f(n: Int) -> Int {\n    if n > 0 { return 1 }\n    return 0\n}\n"
        )
        .is_empty());
        assert!(warning_codes("for i in 0..3 {\n    print(i)\n}\n").is_empty());
    }
}

//! Shared helpers for host adapters: TURCH declarations, identifier
//! collection, and small text utilities.

use std::collections::{HashMap, HashSet};

use crate::ast::{Item, Program};
use crate::token::TokenKind;

use super::mixed::{MixedBlock, Ownership};

/// How generated host code talks to the TURCH bridge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BridgeMode {
    /// One persistent `turch bridge` process per host program.
    Persistent,
    /// One `turch bridge` process per TURCH segment.
    OneShot,
}

pub fn line_of(source: &str, offset: usize) -> usize {
    source[..offset.min(source.len())].matches('\n').count() + 1
}

/// Remove one trailing `;` per line. TURCH has no semicolons, but mixed host
/// code commonly writes `let x = 1;`.
pub fn strip_trailing_semicolons(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let (content, newline) = match line.strip_suffix('\n') {
            Some(content) => (content, "\n"),
            None => (line, ""),
        };
        let (content, carriage) = match content.strip_suffix('\r') {
            Some(content) => (content, "\r"),
            None => (content, ""),
        };
        let trimmed = content.trim_end();
        if let Some(rest) = trimmed.strip_suffix(';') {
            output.push_str(rest);
            output.push_str(&content[trimmed.len()..]);
        } else {
            output.push_str(content);
        }
        output.push_str(carriage);
        output.push_str(newline);
    }
    output
}

/// TURCH declarations across all blocks.
#[derive(Default)]
pub struct TurchDeclarations {
    /// Top-level `let` bindings; these appear in bridge `bindings`.
    /// Top-level TURCH `let` bindings, with an optional TypeScript type
    /// inferred from a scalar initializer (`number`, `string`, `boolean`).
    pub variables: HashMap<String, Option<String>>,
    /// Every TURCH-declared name (variables, functions, structs, enums).
    pub known: HashSet<String>,
    /// Host line of each known name, for collision diagnostics.
    pub lines: HashMap<String, usize>,
    /// TURCH functions as `(name, host line)`.
    pub functions: Vec<(String, usize)>,
    /// Source text of every TURCH function declaration.
    pub hoisted: Vec<String>,
    /// Host line of each line in `hoisted.join("\n")`, for error mapping.
    pub hoisted_line_map: Vec<usize>,
}

impl TurchDeclarations {
    pub fn hoisted_lines(&self) -> usize {
        if self.hoisted.is_empty() {
            0
        } else {
            self.hoisted.join("\n").matches('\n').count() + 1
        }
    }
}

pub fn collect_declarations(mixed: &[MixedBlock], host_source: &str) -> TurchDeclarations {
    let mut declarations = TurchDeclarations::default();
    for block in mixed {
        for node in &block.nodes {
            if node.language != Ownership::Turch {
                continue;
            }
            let text: String = node
                .lines
                .iter()
                .map(|line| &host_source[line.clone()])
                .collect();
            let text = strip_trailing_semicolons(&text);
            let Ok(tokens) = crate::lexer::lex(&text) else {
                continue;
            };
            let Ok(program) = crate::parser::parse(&tokens) else {
                continue;
            };
            collect_from_program(
                &program,
                line_of(host_source, node.host_range().start),
                &text,
                &mut declarations,
            );
        }
    }
    declarations
}

fn collect_from_program(
    program: &Program,
    line: usize,
    text: &str,
    declarations: &mut TurchDeclarations,
) {
    for item in &program.items {
        let name = match item {
            Item::Statement(crate::ast::Stmt::Let { name, value, .. }) => {
                declarations
                    .variables
                    .insert(name.clone(), infer_typescript_type(value));
                Some(name.clone())
            }
            Item::Function(function) => {
                let source = text
                    .get(function.span.start..function.span.end)
                    .unwrap_or("")
                    .to_owned();
                // The function may start several lines into the node.
                let function_line = line
                    + text
                        .get(..function.span.start)
                        .unwrap_or("")
                        .matches('\n')
                        .count();
                let line_count = source.matches('\n').count() + 1;
                for offset in 0..line_count {
                    declarations.hoisted_line_map.push(function_line + offset);
                }
                declarations
                    .functions
                    .push((function.name.clone(), function_line));
                declarations.hoisted.push(source);
                Some(function.name.clone())
            }
            Item::Struct(declaration) => Some(declaration.name.clone()),
            Item::Enum(declaration) => Some(declaration.name.clone()),
            Item::Import(_)
            | Item::Statement(_)
            | Item::Trait(_)
            | Item::Impl(_)
            | Item::TypeAlias(_) => None,
        };
        if let Some(name) = name {
            declarations.lines.entry(name.clone()).or_insert(line);
            declarations.known.insert(name);
        }
    }
}

/// Infer a TypeScript type from a TURCH initializer, when it is a scalar that
/// maps cleanly. Anything else stays untyped (`any`).
fn infer_typescript_type(expr: &crate::ast::Expr) -> Option<String> {
    use crate::ast::Expr;
    match expr {
        Expr::Int { .. } | Expr::Float { .. } => Some("number".to_owned()),
        Expr::String { .. } => Some("string".to_owned()),
        Expr::Bool { .. } => Some("boolean".to_owned()),
        _ => None,
    }
}

/// Identifiers referenced by a TURCH segment that may come from the host:
/// not members (`a.b`), not field/type names (`x:`), and not TURCH names.
pub fn host_identifiers(text: &str, turch_names: &HashSet<String>) -> Vec<String> {
    let Ok(tokens) = crate::lexer::lex(text) else {
        return Vec::new();
    };
    let mut names: Vec<String> = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let TokenKind::Identifier(name) = &token.kind else {
            continue;
        };
        let previous_is_dot = index > 0 && matches!(tokens[index - 1].kind, TokenKind::Dot);
        let previous_binds =
            index > 0 && matches!(tokens[index - 1].kind, TokenKind::Let | TokenKind::For);
        let next_is_colon =
            index + 1 < tokens.len() && matches!(tokens[index + 1].kind, TokenKind::Colon);
        if previous_is_dot || previous_binds || next_is_colon {
            continue;
        }
        if turch_names.contains(name)
            || matches!(
                name.as_str(),
                "print" | "Ok" | "Err" | "Int" | "Float" | "String" | "Bool" | "Void" | "Result"
            )
        {
            continue;
        }
        if !names.contains(name) {
            names.push(name.clone());
        }
    }
    names
}

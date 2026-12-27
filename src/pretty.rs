//! Canonical TURCH source printer.
//!
//! [`print`] renders a parsed program back to TURCH source. It is the core
//! piece requested in CORE-013 for a real formatter: parsing the printed text
//! yields the same AST, and printing is idempotent.
//!
//! The output is canonical (four-space indentation, one statement per line, no
//! semicolons) and uses a standard precedence scheme so only necessary
//! parentheses are emitted.

use crate::ast::{
    BinaryOp, Block, EnumDecl, Expr, FunctionDecl, ImplDecl, Item, MatchArm, Param, Pattern,
    Program, Stmt, StructDecl, TraitDecl, TypeExpr, TypeParam, UnaryOp,
};
use crate::docgen::render_type;

/// A comment found in the source, with its byte span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    pub span: crate::token::Span,
    /// Original text including the `//` or `/* */` markers.
    pub text: String,
}

/// Collect line and block comments (block comments nest), ignoring `//` or
/// `/*` inside string literals.
pub fn scan_comments(source: &str) -> Vec<Comment> {
    let bytes: Vec<char> = source.chars().collect();
    // Byte offset of each char index.
    let mut offsets = Vec::with_capacity(bytes.len() + 1);
    let mut offset = 0usize;
    for ch in &bytes {
        offsets.push(offset);
        offset += ch.len_utf8();
    }
    offsets.push(offset);

    let mut comments = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        match bytes[index] {
            '"' => {
                index += 1;
                while index < bytes.len() {
                    match bytes[index] {
                        '\\' => index += 2,
                        '"' => {
                            index += 1;
                            break;
                        }
                        _ => index += 1,
                    }
                }
            }
            '/' if bytes.get(index + 1) == Some(&'/') => {
                let start = index;
                while index < bytes.len() && bytes[index] != '\n' {
                    index += 1;
                }
                let text: String = bytes[start..index].iter().collect();
                comments.push(Comment {
                    span: crate::token::Span::new(offsets[start], offsets[index]),
                    text: text.trim_end().to_owned(),
                });
            }
            '/' if bytes.get(index + 1) == Some(&'*') => {
                let start = index;
                index += 2;
                let mut depth = 1usize;
                while index < bytes.len() && depth > 0 {
                    if bytes[index] == '/' && bytes.get(index + 1) == Some(&'*') {
                        depth += 1;
                        index += 2;
                    } else if bytes[index] == '*' && bytes.get(index + 1) == Some(&'/') {
                        depth -= 1;
                        index += 2;
                    } else {
                        index += 1;
                    }
                }
                let text: String = bytes[start..index].iter().collect();
                comments.push(Comment {
                    span: crate::token::Span::new(offsets[start], offsets[index]),
                    text,
                });
            }
            _ => index += 1,
        }
    }
    comments
}

/// Render a program as canonical TURCH source.
pub fn print(program: &Program) -> String {
    print_source(program, "")
}

/// Render a program, re-emitting comments from `source` in order.
///
/// A comment on the same line as a statement stays attached to it; other
/// comments are attached to the next item or statement that starts after
/// them, or to the end of the enclosing block.
pub fn print_source(program: &Program, source: &str) -> String {
    let comments = scan_comments(source);
    let mut printer = Printer::new(source);
    printer.comments = comments;
    for item in &program.items {
        printer.item(item);
    }
    printer.flush_comments_before(usize::MAX);
    printer.output
}

#[derive(Default)]
struct Printer<'a> {
    output: String,
    indent: usize,
    /// Comments in source order, flushed as the printer passes their offset.
    comments: Vec<Comment>,
    next_comment: usize,
    /// Original text, used to keep a trailing comment on its statement's line.
    source: &'a str,
}

impl<'a> Printer<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            output: String::new(),
            indent: 0,
            comments: Vec::new(),
            next_comment: 0,
            source,
        }
    }
}

fn precedence(op: BinaryOp) -> u8 {
    match op {
        BinaryOp::Assign => 0,
        BinaryOp::Or => 1,
        BinaryOp::And => 2,
        BinaryOp::Equal | BinaryOp::NotEqual => 3,
        BinaryOp::Less | BinaryOp::LessEqual | BinaryOp::Greater | BinaryOp::GreaterEqual => 4,
        BinaryOp::Add | BinaryOp::Subtract => 5,
        BinaryOp::Multiply | BinaryOp::Divide | BinaryOp::Remainder => 6,
    }
}

fn operator(op: BinaryOp) -> &'static str {
    match op {
        BinaryOp::Add => "+",
        BinaryOp::Subtract => "-",
        BinaryOp::Multiply => "*",
        BinaryOp::Divide => "/",
        BinaryOp::Remainder => "%",
        BinaryOp::Equal => "==",
        BinaryOp::NotEqual => "!=",
        BinaryOp::Less => "<",
        BinaryOp::LessEqual => "<=",
        BinaryOp::Greater => ">",
        BinaryOp::GreaterEqual => ">=",
        BinaryOp::And => "&&",
        BinaryOp::Or => "||",
        BinaryOp::Assign => "=",
    }
}

impl Printer<'_> {
    /// Emit pending comments that start before `offset`.
    fn flush_comments_before(&mut self, offset: usize) {
        loop {
            let Some(comment) = self.comments.get(self.next_comment) else {
                return;
            };
            if comment.span.start >= offset {
                return;
            }
            let text = comment.text.clone();
            for line in text.lines() {
                self.line(line.trim_end());
            }
            self.next_comment += 1;
        }
    }

    fn line(&mut self, text: &str) {
        for _ in 0..self.indent {
            self.output.push_str("    ");
        }
        self.output.push_str(text);
        self.output.push('\n');
    }

    // -- items ------------------------------------------------------------

    fn item(&mut self, item: &Item) {
        self.flush_comments_before(item_start(item));
        match item {
            Item::Import(import) => {
                if import.alias == import.module {
                    self.line(&format!("import {}", import.module));
                } else {
                    self.line(&format!("import {} as {}", import.module, import.alias));
                }
            }
            Item::Struct(declaration) => self.structure(declaration),
            Item::Enum(declaration) => self.enumeration(declaration),
            Item::Function(function) => self.function(function),
            Item::Trait(declaration) => self.trait_declaration(declaration),
            Item::Impl(declaration) => self.implementation(declaration),
            Item::TypeAlias(alias) => {
                self.line(&format!("type {} = {}", alias.name, render_type(&alias.ty)));
            }
            Item::Statement(statement) => self.statement(statement),
        }
    }

    fn type_params(&self, params: &[TypeParam]) -> String {
        if params.is_empty() {
            return String::new();
        }
        let rendered: Vec<String> = params
            .iter()
            .map(|param| {
                if param.bounds.is_empty() {
                    param.name.clone()
                } else {
                    format!("{}: {}", param.name, param.bounds.join(" + "))
                }
            })
            .collect();
        format!("[{}]", rendered.join(", "))
    }

    fn parameters(&self, params: &[Param]) -> String {
        params
            .iter()
            .map(|param| {
                if param.name == "self" {
                    "self".to_owned()
                } else {
                    format!("{}: {}", param.name, render_type(&param.ty))
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn structure(&mut self, declaration: &StructDecl) {
        self.line(&format!(
            "struct {}{} {{",
            declaration.name,
            self.type_params(&declaration.type_params)
        ));
        self.indent += 1;
        for field in &declaration.fields {
            self.line(&format!("{}: {},", field.name, render_type(&field.ty)));
        }
        self.indent -= 1;
        self.line("}");
    }

    fn enumeration(&mut self, declaration: &EnumDecl) {
        self.line(&format!("enum {} {{", declaration.name));
        self.indent += 1;
        for variant in &declaration.variants {
            if variant.payload.is_empty() {
                self.line(&format!("{},", variant.name));
            } else {
                let payload: Vec<String> = variant.payload.iter().map(render_type).collect();
                self.line(&format!("{}({}),", variant.name, payload.join(", ")));
            }
        }
        self.indent -= 1;
        self.line("}");
    }

    fn function(&mut self, function: &FunctionDecl) {
        self.line(&format!(
            "fn {}{}({}) -> {} {{",
            function.name,
            self.type_params(&function.type_params),
            self.parameters(&function.params),
            render_type(&function.return_type)
        ));
        self.indent += 1;
        for statement in &function.body.statements {
            self.statement(statement);
        }
        self.indent -= 1;
        self.line("}");
    }

    fn trait_declaration(&mut self, declaration: &TraitDecl) {
        self.line(&format!("trait {} {{", declaration.name));
        self.indent += 1;
        for (name, _) in &declaration.associated {
            self.line(&format!("type {name}"));
        }
        for method in &declaration.methods {
            let header = format!(
                "fn {}({}) -> {}",
                method.name,
                self.parameters(&method.params),
                render_type(&method.return_type)
            );
            match &method.body {
                Some(body) => {
                    self.line(&format!("{header} {{"));
                    self.indent += 1;
                    for statement in &body.statements {
                        self.statement(statement);
                    }
                    self.indent -= 1;
                    self.line("}");
                }
                None => self.line(&header),
            }
        }
        self.indent -= 1;
        self.line("}");
    }

    fn implementation(&mut self, declaration: &ImplDecl) {
        // An inherent impl has no trait name: `impl S { ... }`.
        if declaration.trait_name.is_empty() {
            let header = format!("impl {} {{", declaration.struct_name);
            self.line(&header);
        } else {
            self.line(&format!(
                "impl {} for {} {{",
                declaration.trait_name, declaration.struct_name
            ));
        }
        self.indent += 1;
        for (name, ty, _) in &declaration.associated {
            self.line(&format!("type {name} = {}", render_type(ty)));
        }
        for method in &declaration.methods {
            let params = self.parameters(&method.params);
            self.line(&format!(
                "fn {}({}) -> {} {{",
                method.name,
                params,
                render_type(&method.return_type)
            ));
            self.indent += 1;
            for statement in &method.body.statements {
                self.statement(statement);
            }
            self.indent -= 1;
            self.line("}");
        }
        self.indent -= 1;
        self.line("}");
    }

    // -- statements -------------------------------------------------------

    fn statement(&mut self, statement: &Stmt) {
        self.flush_comments_before(statement.span().start);
        self.statement_inner(statement);
        self.flush_trailing(statement.span().end);
    }

    /// Emit comments that start on the same line as `statement_end` as
    /// trailing comments of the statement just printed.
    fn flush_trailing(&mut self, statement_end: usize) {
        loop {
            let Some(comment) = self.comments.get(self.next_comment) else {
                return;
            };
            if comment.span.start < statement_end {
                self.next_comment += 1;
                continue;
            }
            let end = comment.span.start.min(self.source.len());
            if statement_end > end || self.source[statement_end..end].contains('\n') {
                return;
            }
            self.next_comment += 1;
            let text = comment.text.clone();
            if self.output.ends_with('\n') {
                self.output.pop();
            }
            self.output.push(' ');
            self.output.push_str(&text);
            self.output.push('\n');
        }
    }

    fn statement_inner(&mut self, statement: &Stmt) {
        match statement {
            Stmt::Let {
                name, ty, value, ..
            } => {
                let annotation = match ty {
                    Some(ty) => format!(": {}", render_type(ty)),
                    None => String::new(),
                };
                let text = format!("let {name}{annotation} = {}", self.expr(value));
                self.line(&text);
            }
            Stmt::Assign { name, value, .. } => {
                let text = format!("{name} = {}", self.expr(value));
                self.line(&text);
            }
            Stmt::If {
                condition,
                then_block,
                else_block,
                ..
            } => {
                let condition = self.expr(condition);
                self.line(&format!("if {condition} {{"));
                self.indent += 1;
                for inner in &then_block.statements {
                    self.statement(inner);
                }
                self.indent -= 1;
                match else_block {
                    Some(else_block) => {
                        self.line("} else {");
                        self.indent += 1;
                        for inner in &else_block.statements {
                            self.statement(inner);
                        }
                        self.indent -= 1;
                        self.line("}");
                    }
                    None => self.line("}"),
                }
            }
            Stmt::For {
                variable,
                start,
                end,
                body,
                ..
            } => {
                let start = self.expr(start);
                let end = self.expr(end);
                self.line(&format!("for {variable} in {start}..{end} {{"));
                self.block_body(body);
            }
            Stmt::ForEach {
                variable,
                iterable,
                body,
                ..
            } => {
                let iterable = self.expr(iterable);
                self.line(&format!("for {variable} in {iterable} {{"));
                self.block_body(body);
            }
            Stmt::While {
                condition, body, ..
            } => {
                let condition = self.expr(condition);
                self.line(&format!("while {condition} {{"));
                self.block_body(body);
            }
            Stmt::Return { value, .. } => match value {
                Some(value) => {
                    let text = format!("return {}", self.expr(value));
                    self.line(&text);
                }
                None => self.line("return"),
            },
            Stmt::Break { .. } => self.line("break"),
            Stmt::Continue { .. } => self.line("continue"),
            Stmt::Expr { expr, .. } => {
                let text = self.expr(expr);
                self.line(&text);
            }
        }
    }

    fn block_body(&mut self, block: &Block) {
        self.indent += 1;
        for statement in &block.statements {
            self.statement(statement);
        }
        self.flush_comments_before(block.span.end);
        self.indent -= 1;
        self.line("}");
    }

    // -- expressions ------------------------------------------------------

    fn expr(&mut self, expr: &Expr) -> String {
        match expr {
            Expr::Int { value, .. } => value.to_string(),
            Expr::Float { value, .. } => {
                let text = value.to_string();
                if text.contains('.') {
                    text
                } else {
                    format!("{text}.0")
                }
            }
            Expr::String { value, .. } => format!("\"{}\"", escape(value)),
            Expr::Bool { value, .. } => value.to_string(),
            Expr::Var { name, .. } => name.clone(),
            Expr::Unary { op, operand, .. } => {
                let operand = self.expr(operand);
                let operand = if matches!(operand.as_str(), "") || is_complex(operand.as_str()) {
                    format!("({operand})")
                } else {
                    operand
                };
                match op {
                    UnaryOp::Negate => format!("-{operand}"),
                    UnaryOp::Not => format!("!{operand}"),
                }
            }
            Expr::Binary {
                left, op, right, ..
            } => {
                let precedence = precedence(*op);
                format!(
                    "{} {} {}",
                    self.expr_with(left, precedence, false),
                    operator(*op),
                    self.expr_with(right, precedence, true)
                )
            }
            Expr::Call { name, args, .. } => format!(
                "{}({})",
                name,
                args.iter()
                    .map(|arg| self.expr(arg))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Expr::StructLiteral { name, fields, .. } => {
                if fields.is_empty() {
                    format!("{name} {{ }}")
                } else {
                    let fields: Vec<String> = fields
                        .iter()
                        .map(|(field, _, value)| format!("{field}: {}", self.expr(value)))
                        .collect();
                    format!("{name} {{ {} }}", fields.join(", "))
                }
            }
            Expr::FieldAccess { object, field, .. } => {
                format!("{}.{field}", self.expr_with(object, 8, false))
            }
            Expr::MethodCall {
                receiver,
                method,
                args,
                ..
            } => format!(
                "{}.{method}({})",
                self.expr_with(receiver, 8, false),
                args.iter()
                    .map(|arg| self.expr(arg))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Expr::Index {
                collection, index, ..
            } => format!(
                "{}[{}]",
                self.expr_with(collection, 8, false),
                self.expr(index)
            ),
            Expr::Array { elements, .. } => format!(
                "[{}]",
                elements
                    .iter()
                    .map(|element| self.expr(element))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Expr::Tuple { elements, .. } => {
                let rendered: Vec<String> =
                    elements.iter().map(|element| self.expr(element)).collect();
                if rendered.len() == 1 {
                    format!("({},)", rendered[0])
                } else {
                    format!("({})", rendered.join(", "))
                }
            }
            Expr::Map { entries, .. } => {
                let entries: Vec<String> = entries
                    .iter()
                    .map(|(key, value)| format!("{}: {}", self.expr(key), self.expr(value)))
                    .collect();
                format!("Map[{}]", entries.join(", "))
            }
            Expr::EnumVariant {
                enum_name,
                variant,
                args,
                ..
            } => {
                if args.is_empty() {
                    format!("{enum_name}.{variant}")
                } else {
                    format!(
                        "{enum_name}.{variant}({})",
                        args.iter()
                            .map(|arg| self.expr(arg))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            }
            Expr::Match { value, arms, .. } => {
                let header = format!("match {} {{", self.expr(value));
                let mut inner = Printer {
                    output: String::new(),
                    indent: self.indent + 1,
                    comments: Vec::new(),
                    next_comment: 0,
                    source: self.source,
                };
                for arm in arms {
                    inner.arm(arm);
                }
                format!("{header}\n{}{}}}", inner.output, "    ".repeat(self.indent))
            }
            Expr::Try { expr, .. } => format!("{}?", self.expr_with(expr, 8, false)),
            Expr::Closure {
                params,
                return_type,
                body,
                ..
            } => {
                let header = format!(
                    "fn({}) -> {} {{",
                    self.parameters(params),
                    render_type(return_type)
                );
                let mut inner = Printer {
                    output: String::new(),
                    indent: self.indent + 1,
                    comments: Vec::new(),
                    next_comment: 0,
                    source: self.source,
                };
                for statement in &body.statements {
                    inner.statement(statement);
                }
                format!("{header}\n{}{}}}", inner.output, "    ".repeat(self.indent))
            }
            Expr::Cast { expr, ty, .. } => {
                format!("{} as {}", self.expr_with(expr, 8, false), render_type(ty))
            }
        }
    }

    fn arm(&mut self, arm: &MatchArm) {
        let pattern = self.pattern(&arm.pattern);
        let guard = match &arm.guard {
            Some(condition) => format!(" if {}", self.expr(condition)),
            None => String::new(),
        };
        let body = self.expr(&arm.body);
        self.line(&format!("{pattern}{guard} => {body},"));
    }

    fn pattern(&self, pattern: &Pattern) -> String {
        match pattern {
            Pattern::Variant { variant, fields } => {
                if fields.is_empty() {
                    variant.clone()
                } else {
                    let fields: Vec<String> =
                        fields.iter().map(|field| self.pattern(field)).collect();
                    format!("{variant}({})", fields.join(", "))
                }
            }
            Pattern::Wildcard => "_".to_owned(),
            Pattern::Binding(name) => name.clone(),
            Pattern::Struct { name, fields } => {
                let fields: Vec<String> = fields
                    .iter()
                    .map(|(field, pattern)| format!("{field}: {}", self.pattern(pattern)))
                    .collect();
                format!("{name} {{ {} }}", fields.join(", "))
            }
            Pattern::Tuple(elements) => {
                let rendered: Vec<String> = elements
                    .iter()
                    .map(|element| self.pattern(element))
                    .collect();
                if rendered.len() == 1 {
                    format!("({},)", rendered[0])
                } else {
                    format!("({})", rendered.join(", "))
                }
            }
        }
    }

    /// Render an expression, parenthesized when its precedence is lower than
    /// `minimum` (or equal on the right side of a left-associative operator).
    fn expr_with(&mut self, expr: &Expr, minimum: u8, right_side: bool) -> String {
        let text = self.expr(expr);
        if let Expr::Binary { op, .. } = expr {
            let precedence = precedence(*op);
            if precedence < minimum || (right_side && precedence == minimum) {
                return format!("({text})");
            }
        }
        text
    }
}

/// Start offset of an item, for comment placement.
fn item_start(item: &Item) -> usize {
    match item {
        Item::Import(import) => import.path_span.start,
        Item::Struct(declaration) => declaration.span.start,
        Item::Enum(declaration) => declaration.span.start,
        Item::Function(function) => function.span.start,
        Item::Trait(declaration) => declaration.span.start,
        Item::Impl(declaration) => declaration.span.start,
        Item::TypeAlias(alias) => alias.span.start,
        Item::Statement(statement) => statement.span().start,
    }
}

fn is_complex(text: &str) -> bool {
    text.chars().any(|ch| {
        matches!(
            ch,
            ' ' | '+' | '-' | '*' | '/' | '%' | '=' | '<' | '>' | '&' | '|'
        )
    })
}

fn escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            other => escaped.push(other),
        }
    }
    escaped
}

// Keep the TypeExpr helper referenced so the module documents its source.
const _: fn(&TypeExpr) -> String = render_type;

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(source: &str) {
        let tokens = crate::lexer::lex(source).expect("source lexes");
        let original = crate::parser::parse(&tokens).expect("source parses");
        let printed = print(&original);
        let tokens = crate::lexer::lex(&printed)
            .unwrap_or_else(|_| panic!("printed source must lex:\n{printed}"));
        let reparsed = crate::parser::parse(&tokens)
            .unwrap_or_else(|_| panic!("printed source must parse:\n{printed}"));
        // Byte spans necessarily differ after reprinting; every other part of
        // the AST must be identical.
        assert_eq!(
            strip_spans(&format!("{original:?}")),
            strip_spans(&format!("{reparsed:?}")),
            "AST changed:\n{printed}"
        );
        assert_eq!(print(&reparsed), printed, "printing is not idempotent");
    }

    /// Remove `Span { start: .., end: .. }` values from a Debug rendering.
    fn strip_spans(debug: &str) -> String {
        let mut output = String::new();
        let mut rest = debug;
        while let Some(index) = rest.find("Span { start: ") {
            output.push_str(&rest[..index]);
            output.push_str("Span");
            let after = &rest[index..];
            let end = after
                .find('}')
                .map(|offset| offset + 1)
                .unwrap_or(after.len());
            rest = &after[end..];
        }
        output.push_str(rest);
        output
    }

    #[test]
    fn round_trips_expressions_and_precedence() {
        round_trip("let x = 1 + 2 * 3 - 4 / 2\n");
        round_trip("let y = (1 + 2) * 3\n");
        round_trip("let z = 1 < 2 == true && false || !true\n");
        round_trip("let n = -(-5)\n");
        round_trip("let c = 2.9 as Int + 1\n");
        round_trip("let s = \"a\\nb\\t\\\"c\\\"\\\\\"\n");
        round_trip("let t = (1,)\n");
        round_trip("let p = (1, \"a\", true)\n");
        round_trip("let a = [1, 2, 3]\n");
        round_trip("let m = Map[\"a\": 1, \"b\": 2]\n");
        round_trip("let e = x[0].field\n");
    }

    #[test]
    fn round_trips_statements() {
        round_trip("let x = 1\nx = x + 1\nif x > 0 {\n    print(x)\n} else {\n    print(0)\n}\n");
        round_trip("for i in 0..10 {\n    print(i)\n}\n");
        round_trip("for value in values {\n    print(value)\n}\n");
        round_trip("while 1 < 2 {\n    break\n}\n");
        round_trip("fn f() -> Int {\n    return 1\n}\n");
        round_trip("fn down(n: Int) -> Int {\n    if n <= 0 {\n        return 0\n    }\n    return down(n - 1)\n}\n");
    }

    #[test]
    fn round_trips_declarations() {
        round_trip("struct Point {\n    x: Int,\n    y: Int,\n}\n");
        round_trip("struct Box[T] {\n    value: T,\n}\n");
        round_trip("enum Shape {\n    Circle(Int),\n    Empty,\n}\n");
        round_trip("trait Show {\n    type Item\n    fn show(self) -> String\n}\n");
        round_trip("struct S {\n    n: Int,\n}\nimpl Show for S {\n    type Item = Int\n    fn show(self) -> String {\n        return \"s\"\n    }\n}\n");
        round_trip("fn id[T: Show + Scale](value: T) -> T {\n    return value\n}\n");
        round_trip("type Score = Int\n");
        round_trip("import math\nimport helper as h\n");
    }

    #[test]
    fn round_trips_default_methods_and_inherent_impls() {
        // Lab findings LAB-LIVE-032 and LAB-LIVE-034: the printer used to drop
        // default bodies and corrupt inherent impls.
        round_trip(
            "trait Greeter {\n    fn hello(self) -> String {\n        return \"hi\"\n    }\n}\n",
        );
        round_trip("struct S {\n    n: Int,\n}\nimpl S {\n    fn new(n: Int) -> S {\n        return S { n: n }\n    }\n}\n");
    }

    #[test]
    fn round_trips_matching() {
        round_trip("match value {\n    A(x) if x > 0 => print(x),\n    A(_) => print(0),\n    B => print(1),\n}\n");
        round_trip("match point {\n    Point { x, y } => print(x + y),\n}\n");
        round_trip("match pair {\n    (a, _) => print(a),\n}\n");
    }

    #[test]
    fn comments_are_scanned_outside_strings_and_nest() {
        let source =
            "let s = \"// not a comment\"\n// line\n/* block /* nested */ end */\nlet t = 1\n";
        let comments = scan_comments(source);
        let texts: Vec<&str> = comments.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(texts, vec!["// line", "/* block /* nested */ end */"]);
    }

    #[test]
    fn comments_are_reprinted_in_order() {
        let source = "// leading\nlet x = 1\n// about f\nfn f() -> Int {\n    // inside\n    return 1\n}\n// trailing\n";
        let tokens = crate::lexer::lex(source).unwrap();
        let program = crate::parser::parse(&tokens).unwrap();
        let printed = print_source(&program, source);
        assert_eq!(
            printed,
            "// leading\nlet x = 1\n// about f\nfn f() -> Int {\n    // inside\n    return 1\n}\n// trailing\n"
        );
    }

    #[test]
    fn trailing_comments_stay_with_their_statement() {
        // LAB-LIVE-019: same-line comments used to move to the next statement.
        let source = "let a = 1 // first\nlet b = 2 // second\nprint(a + b) // third\n";
        let tokens = crate::lexer::lex(source).unwrap();
        let program = crate::parser::parse(&tokens).unwrap();
        let printed = print_source(&program, source);
        assert_eq!(
            printed,
            "let a = 1 // first\nlet b = 2 // second\nprint(a + b) // third\n"
        );
    }

    #[test]
    fn formatting_is_idempotent_with_comments() {
        let source = "// a\nfn  f( )->Int{`n// b`nreturn 1`n}`n".replace('`', "\n");
        let tokens = crate::lexer::lex(&source).unwrap();
        let program = crate::parser::parse(&tokens).unwrap();
        let first = print_source(&program, &source);
        let tokens = crate::lexer::lex(&first).unwrap();
        let reparsed = crate::parser::parse(&tokens).unwrap();
        let second = print_source(&reparsed, &first);
        assert_eq!(first, second);
    }

    #[test]
    fn normalizes_spacing_and_indentation() {
        let source = "fn   add( a:Int ,b : Int)->Int{\nreturn a+b\n}\n\nlet values=[1,2 , 3]\nfor v in values{\nprint( v )\n}\n";
        let tokens = crate::lexer::lex(source).unwrap();
        let program = crate::parser::parse(&tokens).unwrap();
        let printed = print(&program);
        assert_eq!(
            printed,
            "fn add(a: Int, b: Int) -> Int {\n    return a + b\n}\nlet values = [1, 2, 3]\nfor v in values {\n    print(v)\n}\n"
        );
    }

    #[test]
    fn round_trips_closures_and_calls() {
        round_trip("let f = fn(x: Int) -> Int {\n    return x + 1\n}\n");
        round_trip("let g = fn() -> Void {\n    print(1)\n}\n");
        round_trip("fn add(a: Int, b: Int) -> Int {\n    return a + b\n}\nprint(add(1, 2))\n");
        round_trip("let p = Point { x: 1, y: 2 }\n");
        round_trip("let r = check(1)?\n");
    }
}

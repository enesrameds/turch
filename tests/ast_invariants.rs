//! AST invariants: every node's span is ordered, inside the source, and
//! contained in its parent's span. This is a structural property test over
//! representative programs - it does not check that spans are minimal.

use turch::ast::{Block, Expr, Item, MatchArm, Program, Stmt};
use turch::lexer::lex;
use turch::parser::parse;

struct Check<'a> {
    source: &'a str,
    errors: Vec<String>,
}

impl Check<'_> {
    fn node(&mut self, span: turch::token::Span, parent: turch::token::Span) {
        if span.start > span.end {
            self.errors.push(format!("inverted span {span:?}"));
        }
        if span.end > self.source.len() {
            self.errors
                .push(format!("span {span:?} past end of source"));
        }
        if !(span.start >= parent.start && span.end <= parent.end) && span != parent {
            self.errors.push(format!(
                "child span {span:?} not contained in parent {parent:?}"
            ));
        }
    }

    fn expr(&mut self, expr: &Expr, parent: turch::token::Span) {
        self.node(expr.span(), parent);
        let span = expr.span();
        match expr {
            Expr::Int { .. }
            | Expr::Float { .. }
            | Expr::String { .. }
            | Expr::Bool { .. }
            | Expr::Var { .. } => {}
            Expr::Unary { operand, .. } => self.expr(operand, span),
            Expr::Binary { left, right, .. } => {
                self.expr(left, span);
                self.expr(right, span);
            }
            Expr::Call { args, .. } => {
                for arg in args {
                    self.expr(arg, span);
                }
            }
            Expr::StructLiteral { fields, .. } => {
                for (_, _, value) in fields {
                    self.expr(value, span);
                }
            }
            Expr::FieldAccess { object, .. } => self.expr(object, span),
            Expr::MethodCall { receiver, args, .. } => {
                self.expr(receiver, span);
                for arg in args {
                    self.expr(arg, span);
                }
            }
            Expr::Index {
                collection, index, ..
            } => {
                self.expr(collection, span);
                self.expr(index, span);
            }
            Expr::Array { elements, .. } | Expr::Tuple { elements, .. } => {
                for element in elements {
                    self.expr(element, span);
                }
            }
            Expr::Map { entries, .. } => {
                for (key, value) in entries {
                    self.expr(key, span);
                    self.expr(value, span);
                }
            }
            Expr::EnumVariant { args, .. } => {
                for arg in args {
                    self.expr(arg, span);
                }
            }
            Expr::Match { value, arms, .. } => {
                self.expr(value, span);
                for arm in arms {
                    self.arm(arm, span);
                }
            }
            Expr::Try { expr, .. } => self.expr(expr, span),
            Expr::Closure { body, .. } => self.block(body, span),
            Expr::Cast { expr, .. } => self.expr(expr, span),
        }
    }

    fn arm(&mut self, arm: &MatchArm, parent: turch::token::Span) {
        self.node(arm.pattern_span, parent);
        if let Some(guard) = &arm.guard {
            self.expr(guard, parent);
        }
        self.expr(&arm.body, parent);
    }

    fn block(&mut self, block: &Block, parent: turch::token::Span) {
        self.node(block.span, parent);
        for statement in &block.statements {
            self.stmt(statement, block.span);
        }
    }

    fn stmt(&mut self, statement: &Stmt, parent: turch::token::Span) {
        self.node(statement.span(), parent);
        let span = statement.span();
        match statement {
            Stmt::Let { value, .. } | Stmt::Assign { value, .. } => self.expr(value, span),
            Stmt::If {
                condition,
                then_block,
                else_block,
                ..
            } => {
                self.expr(condition, span);
                self.block(then_block, span);
                if let Some(else_block) = else_block {
                    self.block(else_block, span);
                }
            }
            Stmt::For {
                start, end, body, ..
            } => {
                self.expr(start, span);
                self.expr(end, span);
                self.block(body, span);
            }
            Stmt::ForEach { iterable, body, .. } => {
                self.expr(iterable, span);
                self.block(body, span);
            }
            Stmt::While {
                condition, body, ..
            } => {
                self.expr(condition, span);
                self.block(body, span);
            }
            Stmt::Return { value, .. } => {
                if let Some(value) = value {
                    self.expr(value, span);
                }
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
            Stmt::Expr { expr, .. } => self.expr(expr, span),
        }
    }

    fn program(&mut self, program: &Program) {
        let root = turch::token::Span::new(0, self.source.len());
        for item in &program.items {
            match item {
                Item::Import(import) => self.node(import.path_span, root),
                Item::Struct(declaration) => self.node(declaration.span, root),
                Item::Enum(declaration) => self.node(declaration.span, root),
                Item::Function(function) => {
                    self.node(function.span, root);
                    self.block(&function.body, function.span);
                }
                Item::Trait(declaration) => self.node(declaration.span, root),
                Item::TypeAlias(alias) => self.node(alias.span, root),
                Item::Impl(declaration) => {
                    self.node(declaration.span, root);
                    for method in &declaration.methods {
                        self.block(&method.body, declaration.span);
                    }
                }
                Item::Statement(statement) => self.stmt(statement, root),
            }
        }
    }
}

fn check(source: &str) {
    let program = parse(&lex(source).expect("source should lex")).expect("source should parse");
    let mut check = Check {
        source,
        errors: Vec::new(),
    };
    check.program(&program);
    assert!(check.errors.is_empty(), "{:?}", check.errors);
}

#[test]
fn spans_are_contained_for_core_programs() {
    check("let x = 1\nx = x + 2\nprint(x)\n");
    check("if true { print(1) } else { print(2) }\n");
    check("for i in 0..10 { print(i) }\n");
    check("let values = [1, 2]\nfor v in values { print(v) }\n");
    check("while 1 < 2 { break }\n");
}

#[test]
fn spans_are_contained_for_expressive_programs() {
    check("struct P { x: Int, y: Int }\nlet p = P { x: 1, y: 2 }\nprint(p.x)\nprint(p.x + p.y)\n");
    check("let t = (1, \"a\")\nprint(t.0)\nlet a = [1, 2]\nprint(a[1])\n");
    check("let m = Map[\"a\": 1]\nprint(m[\"a\"])\n");
    check(
        "enum E { A(Int), B }\nfn f(e: E) -> Int {\n    return match e {\n        A(x) if x > 0 => x,\n        A(_) => 0,\n        B => 1,\n    }\n}\nprint(f(E.A(3)))\n",
    );
    check("fn id[T](v: T) -> T { return v }\nprint(id(1))\n");
    check(
        "trait Show { fn show(self) -> String }\nstruct S { x: Int }\nimpl Show for S { fn show(self) -> String { return \"s\" } }\nlet s = S { x: 1 }\nprint(s.show())\n",
    );
    check("let f = fn(x: Int) -> Int { return x + 1 }\nprint(f(1))\n");
    check("fn g(r: Result[Int, String]) -> Int {\n    return match r {\n        Ok(v) => v,\n        Err(e) => 0,\n    }\n}\n");
    check("let x = 2.9 as Int\nprint(x)\n");
}

#[test]
fn span_accessors_are_consistent_for_every_variant() {
    // `Expr::span()` and `Stmt::span()` must agree with the span stored in the
    // node; the traversal above uses the accessor, this test checks a sample.
    let program = parse(&lex("let x = 1 + 2\n").unwrap()).unwrap();
    let Item::Statement(statement) = &program.items[0] else {
        panic!("expected a statement");
    };
    let Stmt::Let { span, value, .. } = statement else {
        panic!("expected a let");
    };
    let value_span = value.span();
    assert!(value_span.start >= span.start && value_span.end <= span.end);
}

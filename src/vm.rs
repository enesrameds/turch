use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::io::Write;

use crate::ast::{BinaryOp, Block, Expr, FunctionDecl, Item, Program, Stmt, UnaryOp};
use crate::diagnostics::Diagnostic;
use crate::token::Span;

const VM_CALL_DEPTH: usize = 32;

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    PushInt(i64),
    PushFloat(f64),
    PushString(String),
    PushBool(bool),
    PushVoid,
    /// Load the local variable in slot `n` of the current frame.
    Load(usize),
    /// Store the top of stack into local slot `n` of the current frame.
    Store(usize),
    Pop,
    Print,
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Negate,
    Not,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    And,
    Or,
    Jump(usize),
    JumpIfFalse(usize),
    JumpIfTrue(usize),
    Call(String, usize),
    /// Explicit scalar conversion: Int, Float, String, or Bool.
    Cast(String),
    Return,
    Halt,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chunk {
    pub name: String,
    pub params: Vec<String>,
    /// Number of local slots in a frame for this chunk (params first).
    pub locals: usize,
    pub code: Vec<Op>,
    /// Source span of each instruction, parallel to `code`.
    pub spans: Vec<Span>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bytecode {
    pub main: Chunk,
    pub functions: HashMap<String, Chunk>,
}

/// Compile a checked AST into stack bytecode. Unsupported constructs produce
/// `E0400`; the tree-walking interpreter remains the complete reference engine.
pub fn compile(program: &Program) -> Result<Bytecode, Vec<Diagnostic>> {
    if !program.modules.is_empty() || !program.stdlib.is_empty() {
        let span = program.items.iter().find_map(|item| match item {
            Item::Import(import) => Some(import.path_span),
            _ => None,
        });
        return Err(vec![unsupported(
            span.unwrap_or(Span::new(0, 0)),
            "module and standard-library imports",
        )]);
    }

    let mut compiler = Compiler::default();
    compiler.scopes.push(HashSet::new()); // main frame
    for item in &program.items {
        if let Item::Function(function) = item {
            compiler.function_names.insert(function.name.clone());
        }
    }
    for item in &program.items {
        if let Item::Function(function) = item {
            compiler.compile_function(function)?;
        }
    }
    let mut main = Chunk {
        name: "main".to_owned(),
        params: Vec::new(),
        locals: 0,
        code: Vec::new(),
        spans: Vec::new(),
    };
    compiler.code = Vec::new();
    for item in &program.items {
        if let Item::Statement(statement) = item {
            compiler.compile_stmt(statement)?;
        }
    }
    compiler.patch_jumps();
    compiler.emit(Op::Halt);
    main.locals = compiler.next_slot;
    main.code = compiler.code;
    main.spans = compiler.spans;
    Ok(Bytecode {
        main,
        functions: compiler.functions,
    })
}

fn unsupported(span: Span, feature: &str) -> Diagnostic {
    Diagnostic::new(
        "E0400",
        format!("The bytecode VM does not support {feature}"),
        Some(span),
    )
    .with_help("Use `turch run` with the tree-walking interpreter for this feature.")
}

#[derive(Default)]
struct Compiler {
    code: Vec<Op>,
    /// Span of the instruction being emitted (parallel to `code`).
    spans: Vec<Span>,
    current_span: Span,
    functions: HashMap<String, Chunk>,
    function_names: HashSet<String>,
    scopes: Vec<HashSet<String>>,
    /// Name to local slot; slots are allocated monotonically and never freed
    /// (the VM rejects nested-scope shadowing, so a name maps to one slot).
    slots: HashMap<String, usize>,
    next_slot: usize,
    break_patches: Vec<usize>,
    continue_patches: Vec<usize>,
    loop_counter: usize,
}

impl Compiler {
    fn emit(&mut self, op: Op) -> usize {
        self.code.push(op);
        self.spans.push(self.current_span);
        self.code.len() - 1
    }

    fn compile_function(&mut self, function: &FunctionDecl) -> Result<(), Vec<Diagnostic>> {
        let mut nested = Compiler::default();
        nested.function_names = self.function_names.clone();
        for param in &function.params {
            if self.function_names.contains(&param.name) {
                return Err(vec![unsupported(
                    param.name_span,
                    "shadowing a named function",
                )]);
            }
        }
        nested
            .scopes
            .push(function.params.iter().map(|p| p.name.clone()).collect());
        for param in &function.params {
            nested.slot_for(&param.name);
        }
        nested.compile_block(&function.body)?;
        nested.patch_jumps();
        if !matches!(nested.code.last(), Some(Op::Return)) {
            nested.emit(Op::PushVoid);
            nested.emit(Op::Return);
        }
        self.functions.insert(
            function.name.clone(),
            Chunk {
                name: function.name.clone(),
                locals: nested.next_slot,
                params: function
                    .params
                    .iter()
                    .map(|param| param.name.clone())
                    .collect(),
                code: nested.code,
                spans: nested.spans,
            },
        );
        Ok(())
    }

    fn compile_block(&mut self, block: &Block) -> Result<(), Vec<Diagnostic>> {
        self.scopes.push(HashSet::new());
        for statement in &block.statements {
            self.compile_stmt(statement)?;
            // Conservative dead-code elimination: statements after an
            // unconditional control transfer are unreachable. They are still
            // checked by the checker; only their bytecode is skipped.
            if matches!(
                statement,
                Stmt::Return { .. } | Stmt::Break { .. } | Stmt::Continue { .. }
            ) {
                break;
            }
        }
        self.scopes.pop();
        Ok(())
    }

    fn slot_for(&mut self, name: &str) -> usize {
        if let Some(slot) = self.slots.get(name) {
            return *slot;
        }
        let slot = self.next_slot;
        self.next_slot += 1;
        self.slots.insert(name.to_owned(), slot);
        slot
    }

    fn lookup_slot(&self, name: &str, span: Span) -> Result<usize, Vec<Diagnostic>> {
        self.slots.get(name).copied().ok_or_else(|| {
            vec![unsupported(
                span,
                &format!("undefined variable `{name}` in VM"),
            )]
        })
    }

    fn declare(&mut self, name: &str, span: Span) -> Result<(), Vec<Diagnostic>> {
        if self.function_names.contains(name) {
            return Err(vec![unsupported(span, "shadowing a named function")]);
        }
        if self.scopes.iter().any(|scope| scope.contains(name)) {
            return Err(vec![unsupported(
                span,
                "variable shadowing in nested scopes",
            )]);
        }
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_owned());
        }
        self.slot_for(name);
        Ok(())
    }

    fn compile_stmt(&mut self, statement: &Stmt) -> Result<(), Vec<Diagnostic>> {
        let saved = self.current_span;
        self.current_span = statement.span();
        let result = self.compile_stmt_inner(statement);
        self.current_span = saved;
        result
    }

    fn compile_stmt_inner(&mut self, statement: &Stmt) -> Result<(), Vec<Diagnostic>> {
        match statement {
            Stmt::Let {
                name,
                name_span,
                value,
                ..
            } => {
                self.declare(name, *name_span)?;
                self.compile_expr(value)?;
                let slot = self.lookup_slot(name, *name_span)?;
                self.emit(Op::Store(slot));
            }
            Stmt::Assign {
                name,
                name_span,
                value,
                ..
            } => {
                self.compile_expr(value)?;
                let slot = self.lookup_slot(name, *name_span)?;
                self.emit(Op::Store(slot));
            }
            Stmt::Expr { expr, .. } => {
                self.compile_expr(expr)?;
                self.emit(Op::Pop);
            }
            Stmt::If {
                condition,
                then_block,
                else_block,
                ..
            } => {
                self.compile_expr(condition)?;
                let jump_false = self.emit(Op::JumpIfFalse(0));
                self.compile_block(then_block)?;
                let jump_end = self.emit(Op::Jump(0));
                self.code[jump_false] = Op::JumpIfFalse(self.code.len());
                if let Some(else_block) = else_block {
                    self.compile_block(else_block)?;
                }
                self.code[jump_end] = Op::Jump(self.code.len());
            }
            Stmt::While {
                condition, body, ..
            } => {
                let start = self.code.len();
                self.compile_expr(condition)?;
                let jump_false = self.emit(Op::JumpIfFalse(0));
                let outer_breaks = std::mem::take(&mut self.break_patches);
                let outer_continues = std::mem::take(&mut self.continue_patches);
                self.break_patches.push(usize::MAX);
                self.continue_patches.push(usize::MAX);
                self.compile_block(body)?;
                self.patch_continue_to(start);
                self.emit(Op::Jump(start));
                self.code[jump_false] = Op::JumpIfFalse(self.code.len());
                self.patch_break_to(self.code.len());
                self.break_patches = outer_breaks;
                self.continue_patches = outer_continues;
            }
            Stmt::ForEach { span, .. } => {
                return Err(vec![unsupported(*span, "`for` over a collection")]);
            }
            Stmt::For {
                variable,
                variable_span,
                start,
                end,
                body,
                ..
            } => {
                self.declare(variable, *variable_span)?;
                self.compile_expr(start)?;
                // The counter lives in a hidden slot: assigning to the visible
                // loop variable inside the body must not change the iteration
                // sequence (Lab finding LAB50-001).
                let counter_name = format!("$vm_counter_{}", self.loop_counter);
                let end_name = format!("$vm_end_{}", self.loop_counter);
                self.loop_counter += 1;
                let counter_slot = self.slot_for(&counter_name);
                let end_slot = self.slot_for(&end_name);
                let variable_slot = self.lookup_slot(variable, *variable_span)?;
                self.emit(Op::Store(counter_slot));
                self.compile_expr(end)?;
                self.emit(Op::Store(end_slot));
                let loop_start = self.code.len();
                self.emit(Op::Load(counter_slot));
                self.emit(Op::Load(end_slot));
                self.emit(Op::Less);
                let jump_false = self.emit(Op::JumpIfFalse(0));
                // A fresh visible binding for this iteration.
                self.emit(Op::Load(counter_slot));
                self.emit(Op::Store(variable_slot));
                let outer_breaks = std::mem::take(&mut self.break_patches);
                let outer_continues = std::mem::take(&mut self.continue_patches);
                self.break_patches.push(usize::MAX);
                self.continue_patches.push(usize::MAX);
                self.compile_block(body)?;
                self.patch_continue_to(self.code.len());
                self.emit(Op::Load(counter_slot));
                self.emit(Op::PushInt(1));
                self.emit(Op::Add);
                self.emit(Op::Store(counter_slot));
                self.emit(Op::Jump(loop_start));
                self.code[jump_false] = Op::JumpIfFalse(self.code.len());
                self.patch_break_to(self.code.len());
                self.break_patches = outer_breaks;
                self.continue_patches = outer_continues;
            }
            Stmt::Return { value, .. } => {
                match value {
                    Some(expr) => {
                        self.compile_expr(expr)?;
                    }
                    None => {
                        self.emit(Op::PushVoid);
                    }
                }
                self.emit(Op::Return);
            }
            Stmt::Break { span } => {
                if self.break_patches.is_empty() {
                    return Err(vec![unsupported(*span, "`break` outside a patched loop")]);
                }
                let patch = self.emit(Op::Jump(0));
                self.break_patches.push(patch);
            }
            Stmt::Continue { span } => {
                if self.continue_patches.is_empty() {
                    return Err(vec![unsupported(
                        *span,
                        "`continue` outside a patched loop",
                    )]);
                }
                let patch = self.emit(Op::Jump(0));
                self.continue_patches.push(patch);
            }
        }
        Ok(())
    }

    fn patch_break_to(&mut self, target: usize) {
        for index in self.break_patches.drain(..) {
            if index != usize::MAX {
                self.code[index] = Op::Jump(target);
            }
        }
    }

    fn patch_continue_to(&mut self, target: usize) {
        for index in self.continue_patches.drain(..) {
            if index != usize::MAX {
                self.code[index] = Op::Jump(target);
            }
        }
    }

    /// Fold a pure literal expression into a single push instruction.
    fn fold_constant(expr: &Expr) -> Option<Op> {
        match expr {
            Expr::Int { value, .. } => Some(Op::PushInt(*value)),
            Expr::Bool { value, .. } => Some(Op::PushBool(*value)),
            Expr::Unary { op, operand, .. } => {
                let inner = Self::fold_constant(operand)?;
                match (op, inner) {
                    (UnaryOp::Negate, Op::PushInt(value)) => value.checked_neg().map(Op::PushInt),
                    (UnaryOp::Not, Op::PushBool(value)) => Some(Op::PushBool(!value)),
                    _ => None,
                }
            }
            Expr::Binary {
                left, op, right, ..
            } => {
                let left = Self::fold_constant(left)?;
                let right = Self::fold_constant(right)?;
                match (left, right) {
                    (Op::PushInt(a), Op::PushInt(b)) => match op {
                        BinaryOp::Add => a.checked_add(b).map(Op::PushInt),
                        BinaryOp::Subtract => a.checked_sub(b).map(Op::PushInt),
                        BinaryOp::Multiply => a.checked_mul(b).map(Op::PushInt),
                        BinaryOp::Divide => a.checked_div(b).map(Op::PushInt),
                        BinaryOp::Remainder => a.checked_rem(b).map(Op::PushInt),
                        BinaryOp::Equal => Some(Op::PushBool(a == b)),
                        BinaryOp::NotEqual => Some(Op::PushBool(a != b)),
                        BinaryOp::Less => Some(Op::PushBool(a < b)),
                        BinaryOp::LessEqual => Some(Op::PushBool(a <= b)),
                        BinaryOp::Greater => Some(Op::PushBool(a > b)),
                        BinaryOp::GreaterEqual => Some(Op::PushBool(a >= b)),
                        _ => None,
                    },
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn patch_jumps(&mut self) {
        self.patch_break_to(self.code.len());
        self.patch_continue_to(self.code.len());
    }

    fn compile_expr(&mut self, expr: &Expr) -> Result<(), Vec<Diagnostic>> {
        let saved = self.current_span;
        self.current_span = expr.span();
        let result = self.compile_expr_inner(expr);
        self.current_span = saved;
        result
    }

    fn compile_expr_inner(&mut self, expr: &Expr) -> Result<(), Vec<Diagnostic>> {
        // Constant folding: a pure literal expression is emitted as one push.
        // Overflow, division by zero, and type errors are deliberately not
        // folded so the runtime reports exactly the same diagnostic as before.
        if let Some(op) = Self::fold_constant(expr) {
            self.emit(op);
            return Ok(());
        }
        match expr {
            Expr::Int { value, .. } => {
                self.emit(Op::PushInt(*value));
            }
            Expr::Float { value, .. } => {
                self.emit(Op::PushFloat(*value));
            }
            Expr::String { value, .. } => {
                self.emit(Op::PushString(value.clone()));
            }
            Expr::Bool { value, .. } => {
                self.emit(Op::PushBool(*value));
            }
            Expr::Var { name, span, .. } => {
                if self.function_names.contains(name) {
                    return Err(vec![unsupported(*span, "named functions used as values")]);
                }
                let slot = self.lookup_slot(name, *span)?;
                self.emit(Op::Load(slot));
            }
            Expr::Unary { op, operand, .. } => {
                self.compile_expr(operand)?;
                self.emit(match op {
                    UnaryOp::Negate => Op::Negate,
                    UnaryOp::Not => Op::Not,
                });
            }
            Expr::Binary {
                left, op, right, ..
            } => {
                if *op == BinaryOp::And {
                    self.compile_expr(left)?;
                    let jump_false = self.emit(Op::JumpIfFalse(0));
                    self.compile_expr(right)?;
                    let jump_end = self.emit(Op::Jump(0));
                    self.code[jump_false] = Op::JumpIfFalse(self.code.len());
                    self.emit(Op::PushBool(false));
                    self.code[jump_end] = Op::Jump(self.code.len());
                    return Ok(());
                }
                if *op == BinaryOp::Or {
                    self.compile_expr(left)?;
                    let jump_true = self.emit(Op::JumpIfTrue(0));
                    self.compile_expr(right)?;
                    let jump_end = self.emit(Op::Jump(0));
                    self.code[jump_true] = Op::JumpIfTrue(self.code.len());
                    self.emit(Op::PushBool(true));
                    self.code[jump_end] = Op::Jump(self.code.len());
                    return Ok(());
                }
                self.compile_expr(left)?;
                self.compile_expr(right)?;
                self.emit(match op {
                    BinaryOp::Add => Op::Add,
                    BinaryOp::Subtract => Op::Subtract,
                    BinaryOp::Multiply => Op::Multiply,
                    BinaryOp::Divide => Op::Divide,
                    BinaryOp::Remainder => Op::Remainder,
                    BinaryOp::Equal => Op::Equal,
                    BinaryOp::NotEqual => Op::NotEqual,
                    BinaryOp::Less => Op::Less,
                    BinaryOp::LessEqual => Op::LessEqual,
                    BinaryOp::Greater => Op::Greater,
                    BinaryOp::GreaterEqual => Op::GreaterEqual,
                    BinaryOp::And => Op::And,
                    BinaryOp::Or => Op::Or,
                    BinaryOp::Assign => {
                        return Err(vec![unsupported(expr.span(), "assignment expressions")])
                    }
                });
            }
            Expr::Call {
                name, args, span, ..
            } => {
                if name.contains('.') {
                    return Err(vec![unsupported(*span, "qualified function calls")]);
                }
                if name == "Ok" || name == "Err" {
                    return Err(vec![unsupported(*span, "`Result` values")]);
                }
                for arg in args {
                    self.compile_expr(arg)?;
                }
                self.emit(Op::Call(name.clone(), args.len()));
                let _ = span;
            }
            Expr::Cast { expr, ty, span } => {
                self.compile_expr(expr)?;
                let crate::ast::TypeExpr::Named { name, .. } = ty else {
                    return Err(vec![unsupported(*span, "non-scalar conversions")]);
                };
                self.emit(Op::Cast(name.clone()));
            }
            other => return Err(vec![unsupported(other.span(), "this expression")]),
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
enum Value {
    Int(i64),
    Float(f64),
    String(String),
    Bool(bool),
    Void,
}

impl Value {
    fn type_name(&self) -> &'static str {
        match self {
            Value::Int(_) => "Int",
            Value::Float(_) => "Float",
            Value::String(_) => "String",
            Value::Bool(_) => "Bool",
            Value::Void => "Void",
        }
    }

    fn render(&self) -> String {
        match self {
            Value::Int(value) => value.to_string(),
            Value::Float(value) => {
                if value.is_finite() && value.fract() == 0.0 {
                    format!("{value:.1}")
                } else {
                    value.to_string()
                }
            }
            Value::String(value) => value.clone(),
            Value::Bool(value) => value.to_string(),
            Value::Void => "void".to_owned(),
        }
    }
}

struct Vm<'a, W: Write> {
    bytecode: Bytecode,
    output: &'a mut W,
    depth: usize,
}

impl<W: Write> Vm<'_, W> {
    fn error(message: impl Into<String>) -> Vec<Diagnostic> {
        vec![Diagnostic::new("E0401", message, None)]
    }

    /// A user-level runtime error, using the interpreter's code (`E0301`).
    fn runtime_error(code: &'static str, message: impl Into<String>) -> Vec<Diagnostic> {
        vec![Diagnostic::new(code, message, None)]
    }

    fn pop(stack: &mut Vec<Value>) -> Result<Value, Vec<Diagnostic>> {
        stack.pop().ok_or_else(|| Self::error("VM stack underflow"))
    }

    fn execute_chunk(
        &mut self,
        chunk: &Chunk,
        locals: &mut [Value],
    ) -> Result<Value, Vec<Diagnostic>> {
        let mut stack = Vec::with_capacity(16);
        let mut pc = 0usize;

        loop {
            let op = chunk.code.get(pc).ok_or_else(|| {
                Self::error(format!(
                    "Instruction pointer {} outside chunk `{}`",
                    pc, chunk.name
                ))
            })?;
            pc += 1;

            let instruction_span = chunk.spans.get(pc - 1).copied().unwrap_or_default();
            let outcome = (|| -> Result<Option<Value>, Vec<Diagnostic>> {
                match op {
                    Op::PushInt(value) => stack.push(Value::Int(*value)),
                    Op::PushFloat(value) => stack.push(Value::Float(*value)),
                    Op::PushString(value) => stack.push(Value::String(value.clone())),
                    Op::PushBool(value) => stack.push(Value::Bool(*value)),
                    Op::PushVoid => stack.push(Value::Void),
                    Op::Load(slot) => {
                        let value = locals.get(*slot).cloned().ok_or_else(|| {
                            Self::error(format!("VM local slot {slot} is out of range"))
                        })?;
                        stack.push(value);
                    }
                    Op::Store(slot) => {
                        let value = Self::pop(&mut stack)?;
                        let target = locals.get_mut(*slot).ok_or_else(|| {
                            Self::error(format!("VM local slot {slot} is out of range"))
                        })?;
                        *target = value;
                    }
                    Op::Pop => {
                        Self::pop(&mut stack)?;
                    }
                    Op::Print => {
                        let value = Self::pop(&mut stack)?;
                        writeln!(self.output, "{}", value.render())
                            .map_err(|error| Self::error(format!("VM output failed: {error}")))?;
                    }
                    Op::Add => self.binary(&mut stack, "+")?,
                    Op::Subtract => self.binary(&mut stack, "-")?,
                    Op::Multiply => self.binary(&mut stack, "*")?,
                    Op::Divide => self.binary(&mut stack, "/")?,
                    Op::Remainder => self.binary(&mut stack, "%")?,
                    Op::Equal => self.compare(&mut stack, "==")?,
                    Op::NotEqual => self.compare(&mut stack, "!=")?,
                    Op::Less => self.compare(&mut stack, "<")?,
                    Op::LessEqual => self.compare(&mut stack, "<=")?,
                    Op::Greater => self.compare(&mut stack, ">")?,
                    Op::GreaterEqual => self.compare(&mut stack, ">=")?,
                    Op::And => self.logical(&mut stack, false)?,
                    Op::Or => self.logical(&mut stack, true)?,
                    Op::Negate => {
                        let value = Self::pop(&mut stack)?;
                        match value {
                            Value::Int(value) => {
                                stack.push(Value::Int(value.checked_neg().ok_or_else(|| {
                                    Self::runtime_error("E0302", "Integer overflow")
                                })?))
                            }
                            Value::Float(value) => stack.push(Value::Float(-value)),
                            other => {
                                return Err(Self::error(format!(
                                    "VM cannot negate `{}`",
                                    other.type_name()
                                )))
                            }
                        }
                    }
                    Op::Not => {
                        let value = Self::pop(&mut stack)?;
                        let Value::Bool(value) = value else {
                            return Err(Self::error("VM `!` expects Bool"));
                        };
                        stack.push(Value::Bool(!value));
                    }
                    Op::Cast(target) => {
                        let value = Self::pop(&mut stack)?;
                        let converted = match (target.as_str(), value) {
                            ("Int", Value::Int(value)) => Value::Int(value),
                            ("Int", Value::Float(value)) => {
                                if !value.is_finite()
                                    || value < (i64::MIN as f64)
                                    || value >= 9_223_372_036_854_775_808.0
                                {
                                    return Err(Self::error(
                                        "VM `Float as Int` value is out of range",
                                    ));
                                }
                                Value::Int(value as i64)
                            }
                            ("Int", Value::Bool(value)) => Value::Int(if value { 1 } else { 0 }),
                            ("Int", Value::String(value)) => match value.parse::<i64>() {
                                Ok(value) => Value::Int(value),
                                Err(_) => {
                                    return Err(Self::error(format!(
                                        "VM cannot convert `\"{value}\"` to Int"
                                    )))
                                }
                            },
                            ("Float", Value::Int(value)) => Value::Float(value as f64),
                            ("Float", Value::Float(value)) => Value::Float(value),
                            ("Float", Value::Bool(value)) => {
                                Value::Float(if value { 1.0 } else { 0.0 })
                            }
                            ("Float", Value::String(value)) => match value.parse::<f64>() {
                                Ok(value) => Value::Float(value),
                                Err(_) => {
                                    return Err(Self::error(format!(
                                        "VM cannot convert `\"{value}\"` to Float"
                                    )))
                                }
                            },
                            ("String", Value::Void) => {
                                return Err(Self::error("VM cannot convert Void to String"))
                            }
                            ("String", other) => Value::String(other.render()),
                            ("Bool", Value::Bool(value)) => Value::Bool(value),
                            ("Bool", Value::Int(value)) => Value::Bool(value != 0),
                            ("Bool", Value::Float(value)) => Value::Bool(value != 0.0),
                            ("Bool", Value::String(value)) => match value.as_str() {
                                "true" => Value::Bool(true),
                                "false" => Value::Bool(false),
                                _ => {
                                    return Err(Self::error(format!(
                                        "VM cannot convert `\"{value}\"` to Bool"
                                    )))
                                }
                            },
                            (target, other) => {
                                return Err(Self::error(format!(
                                    "VM cannot convert `{}` to `{target}`",
                                    other.type_name()
                                )))
                            }
                        };
                        stack.push(converted);
                    }
                    Op::Jump(target) => pc = *target,
                    Op::JumpIfTrue(target) => {
                        let condition = Self::pop(&mut stack)?;
                        let Value::Bool(condition) = condition else {
                            return Err(Self::error("VM condition must be Bool"));
                        };
                        if condition {
                            pc = *target;
                        }
                    }
                    Op::JumpIfFalse(target) => {
                        let condition = Self::pop(&mut stack)?;
                        let Value::Bool(condition) = condition else {
                            return Err(Self::error("VM condition must be Bool"));
                        };
                        if !condition {
                            pc = *target;
                        }
                    }
                    Op::Call(name, _argc) => {
                        // `argc` is checked against the callee by `validate`;
                        // the frame is built from the callee parameters.
                        if name == "print" {
                            let value = Self::pop(&mut stack)?;
                            writeln!(self.output, "{}", value.render()).map_err(|error| {
                                Self::error(format!("VM output failed: {error}"))
                            })?;
                            stack.push(Value::Void);
                            return Ok(None);
                        }
                        let chunk =
                            self.bytecode.functions.get(name).cloned().ok_or_else(|| {
                                Self::error(format!("VM undefined function `{name}`"))
                            })?;
                        if self.depth >= VM_CALL_DEPTH {
                            // The same code as the interpreter (Lab finding
                            // LAB-LIVE-006).
                            return Err(Self::runtime_error(
                                "E0303",
                                "Maximum function call depth exceeded",
                            ));
                        }
                        // Build the frame directly from the stack: no temporary
                        // argument vector per call. Params occupy slots 0..n-1.
                        let mut frame = vec![Value::Void; chunk.locals];
                        for index in (0..chunk.params.len()).rev() {
                            let value = Self::pop(&mut stack)?;
                            frame[index] = value;
                        }
                        self.depth += 1;
                        let result = self.execute_chunk(&chunk, &mut frame);
                        self.depth -= 1;
                        stack.push(result?);
                    }
                    Op::Return => return Self::pop(&mut stack).map(Some),
                    Op::Halt => return Ok(Some(Value::Void)),
                }
                Ok(None)
            })();
            match outcome {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => {}
                Err(mut diagnostics) => {
                    for diagnostic in &mut diagnostics {
                        if diagnostic.span.is_none() {
                            diagnostic.span = Some(instruction_span);
                        }
                    }
                    return Err(diagnostics);
                }
            }
        }
    }

    fn binary(&self, stack: &mut Vec<Value>, op: &str) -> Result<(), Vec<Diagnostic>> {
        let right = Self::pop(stack)?;
        let left = Self::pop(stack)?;
        let result = match (op, &left, &right) {
            ("+", Value::Int(a), Value::Int(b)) => Value::Int(
                a.checked_add(*b)
                    .ok_or_else(|| Self::runtime_error("E0302", "Integer overflow"))?,
            ),
            ("-", Value::Int(a), Value::Int(b)) => Value::Int(
                a.checked_sub(*b)
                    .ok_or_else(|| Self::runtime_error("E0302", "Integer overflow"))?,
            ),
            ("*", Value::Int(a), Value::Int(b)) => Value::Int(
                a.checked_mul(*b)
                    .ok_or_else(|| Self::runtime_error("E0302", "Integer overflow"))?,
            ),
            ("/" | "%", Value::Int(_), Value::Int(0)) => {
                return Err(Self::runtime_error("E0301", "Division by zero"));
            }
            ("/", Value::Int(a), Value::Int(b)) => Value::Int(
                a.checked_div(*b)
                    .ok_or_else(|| Self::runtime_error("E0302", "Integer overflow"))?,
            ),
            ("%", Value::Int(a), Value::Int(b)) => Value::Int(
                a.checked_rem(*b)
                    .ok_or_else(|| Self::runtime_error("E0302", "Integer overflow"))?,
            ),
            ("+", Value::Float(a), Value::Float(b)) => Value::Float(a + b),
            ("-", Value::Float(a), Value::Float(b)) => Value::Float(a - b),
            ("*", Value::Float(a), Value::Float(b)) => Value::Float(a * b),
            ("/", Value::Float(_), Value::Float(b)) if *b == 0.0 => {
                return Err(Self::runtime_error("E0301", "Division by zero"));
            }
            ("/", Value::Float(a), Value::Float(b)) => Value::Float(a / b),
            ("+", Value::String(a), Value::String(b)) => Value::String(format!("{a}{b}")),
            _ => {
                return Err(Self::error(format!(
                    "VM operator `{op}` not defined for `{}` and `{}`",
                    left.type_name(),
                    right.type_name()
                )));
            }
        };
        stack.push(result);
        Ok(())
    }

    fn compare(&self, stack: &mut Vec<Value>, op: &str) -> Result<(), Vec<Diagnostic>> {
        let right = Self::pop(stack)?;
        let left = Self::pop(stack)?;
        let equal = match (&left, &right) {
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Float(a), Value::Float(b)) => a == b,
            (Value::String(a), Value::String(b)) => a == b,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            _ => false,
        };
        let result = match op {
            "==" => equal,
            "!=" => !equal,
            "<" => match (&left, &right) {
                (Value::Int(a), Value::Int(b)) => a < b,
                (Value::Float(a), Value::Float(b)) => a < b,
                (Value::String(a), Value::String(b)) => a < b,
                _ => return Err(Self::error("VM invalid ordering")),
            },
            "<=" => match (&left, &right) {
                (Value::Int(a), Value::Int(b)) => a <= b,
                (Value::Float(a), Value::Float(b)) => a <= b,
                (Value::String(a), Value::String(b)) => a <= b,
                _ => return Err(Self::error("VM invalid ordering")),
            },
            ">" => match (&left, &right) {
                (Value::Int(a), Value::Int(b)) => a > b,
                (Value::Float(a), Value::Float(b)) => a > b,
                (Value::String(a), Value::String(b)) => a > b,
                _ => return Err(Self::error("VM invalid ordering")),
            },
            ">=" => match (&left, &right) {
                (Value::Int(a), Value::Int(b)) => a >= b,
                (Value::Float(a), Value::Float(b)) => a >= b,
                (Value::String(a), Value::String(b)) => a >= b,
                _ => return Err(Self::error("VM invalid ordering")),
            },
            _ => unreachable!(),
        };
        stack.push(Value::Bool(result));
        Ok(())
    }

    fn logical(&self, stack: &mut Vec<Value>, or_mode: bool) -> Result<(), Vec<Diagnostic>> {
        let right = Self::pop(stack)?;
        let left = Self::pop(stack)?;
        let (Value::Bool(left), Value::Bool(right)) = (left, right) else {
            return Err(Self::error("VM logical operands must be Bool"));
        };
        stack.push(Value::Bool(if or_mode {
            left || right
        } else {
            left && right
        }));
        Ok(())
    }
}

/// Execute compiled bytecode with the stack VM.
pub fn run<W: Write>(bytecode: &Bytecode, output: &mut W) -> Result<(), Vec<Diagnostic>> {
    validate(bytecode)?;
    let mut vm = Vm {
        bytecode: bytecode.clone(),
        output,
        depth: 0,
    };
    let main_locals = vm.bytecode.main.locals;
    let mut locals = vec![Value::Void; main_locals];
    vm.execute_chunk(&vm.bytecode.main.clone(), &mut locals)
        .map(|_| ())
}

/// Statically validate bytecode before execution.
///
/// Checks stack balance (underflow, inconsistent heights across branches),
/// jump targets, call targets, and that execution cannot fall off the end of a
/// chunk. Malformed bytecode is rejected with `E0400` diagnostics instead of
/// reaching the interpreter loop.
pub fn validate(bytecode: &Bytecode) -> Result<(), Vec<Diagnostic>> {
    validate_with_stats(bytecode).map(|_| ())
}

/// Validate and report the maximum operand stack depth per chunk
/// (`("main", depth)` first, then functions sorted by name).
pub fn validate_with_stats(bytecode: &Bytecode) -> Result<Vec<(String, usize)>, Vec<Diagnostic>> {
    let functions = &bytecode.functions;
    let main_depth = validate_chunk(&bytecode.main, "main", functions)?;
    let mut stats = vec![("main".to_owned(), main_depth)];
    let mut names: Vec<&String> = bytecode.functions.keys().collect();
    names.sort();
    for name in names {
        let chunk = &bytecode.functions[name];
        stats.push((name.clone(), validate_chunk(chunk, name, functions)?));
    }
    Ok(stats)
}

fn validate_chunk(
    chunk: &Chunk,
    name: &str,
    functions: &HashMap<String, Chunk>,
) -> Result<usize, Vec<Diagnostic>> {
    let diagnostic = |message: String| {
        vec![Diagnostic::new(
            "E0400",
            format!("Invalid bytecode in `{name}`: {message}"),
            None,
        )]
    };
    let length = chunk.code.len();
    if length == 0 {
        return Err(diagnostic("empty chunk".to_owned()));
    }
    let mut heights: HashMap<usize, i64> = HashMap::new();
    let mut worklist = vec![(0usize, 0i64)];
    let mut max_height = 0i64;
    while let Some((pc, height)) = worklist.pop() {
        max_height = max_height.max(height);
        if pc >= length {
            return Err(diagnostic(format!(
                "instruction pointer {pc} runs past the end of the chunk"
            )));
        }
        if let Some(existing) = heights.get(&pc) {
            if *existing != height {
                return Err(diagnostic(format!(
                    "inconsistent stack height at instruction {pc}: {existing} and {height}"
                )));
            }
            continue;
        }
        heights.insert(pc, height);
        let op = &chunk.code[pc];
        let (pops, pushes): (i64, i64) = match op {
            Op::PushInt(_)
            | Op::PushFloat(_)
            | Op::PushString(_)
            | Op::PushBool(_)
            | Op::PushVoid => (0, 1),
            Op::Load(slot) => {
                if *slot >= chunk.locals {
                    return Err(diagnostic(format!(
                        "local slot {slot} is outside the chunk locals (count {})",
                        chunk.locals
                    )));
                }
                (0, 1)
            }
            Op::Store(slot) => {
                if *slot >= chunk.locals {
                    return Err(diagnostic(format!(
                        "local slot {slot} is outside the chunk locals (count {})",
                        chunk.locals
                    )));
                }
                (1, 0)
            }
            Op::Pop | Op::Print => (1, 0),
            Op::Add
            | Op::Subtract
            | Op::Multiply
            | Op::Divide
            | Op::Remainder
            | Op::Equal
            | Op::NotEqual
            | Op::Less
            | Op::LessEqual
            | Op::Greater
            | Op::GreaterEqual
            | Op::And
            | Op::Or => (2, 1),
            Op::Negate | Op::Not => (1, 1),
            Op::Cast(target) => {
                if !matches!(target.as_str(), "Int" | "Float" | "String" | "Bool") {
                    return Err(diagnostic(format!("invalid cast target `{target}`")));
                }
                (1, 1)
            }
            Op::Jump(target) => {
                if *target >= length {
                    return Err(diagnostic(format!(
                        "jump target {target} is outside the chunk (length {length})"
                    )));
                }
                worklist.push((*target, height));
                (0, 0)
            }
            Op::JumpIfTrue(target) | Op::JumpIfFalse(target) => {
                if *target >= length {
                    return Err(diagnostic(format!(
                        "jump target {target} is outside the chunk (length {length})"
                    )));
                }
                worklist.push((*target, height - 1));
                (1, 0)
            }
            Op::Call(function, argc) => {
                if function == "print" {
                    if *argc != 1 {
                        return Err(diagnostic(format!(
                            "`print` takes 1 argument, but {argc} were pushed"
                        )));
                    }
                } else {
                    match functions.get(function) {
                        None => {
                            return Err(diagnostic(format!(
                                "call to undefined function `{function}`"
                            )))
                        }
                        Some(callee) if callee.params.len() != *argc => {
                            return Err(diagnostic(format!(
                                "`{function}` expects {} argument(s), but {argc} were pushed",
                                callee.params.len()
                            )));
                        }
                        Some(_) => {}
                    }
                }
                (i64::try_from(*argc).unwrap_or(i64::MAX), 1)
            }
            Op::Return => (1, 0),
            Op::Halt => (0, 0),
        };
        if height < pops {
            return Err(diagnostic(format!(
                "stack underflow at instruction {pc}: needs {pops}, has {height}"
            )));
        }
        if matches!(op, Op::Return | Op::Halt | Op::Jump(_)) {
            continue;
        }
        worklist.push((pc + 1, height - pops + pushes));
    }
    Ok(max_height.max(0) as usize)
}
/// A readable bytecode listing used by `turch build`.
pub fn disassemble(bytecode: &Bytecode) -> String {
    let mut out = String::new();
    // Functions are stored in a HashMap; sort the names so the listing (and
    // the `.tbc` file) is reproducible across runs.
    let mut names: Vec<&String> = bytecode.functions.keys().collect();
    names.sort();
    for (name, chunk) in std::iter::once((&bytecode.main.name, &bytecode.main)).chain(
        names
            .into_iter()
            .map(|name| (name, &bytecode.functions[name])),
    ) {
        let _ = writeln!(out, ".chunk {name}");
        for (index, op) in chunk.code.iter().enumerate() {
            let _ = writeln!(out, "{index:04}: {op:?}");
        }
    }
    out
}

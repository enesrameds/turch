use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::rc::Rc;

use crate::ast::{
    BinaryOp, Block, Expr, FunctionDecl, Item, Pattern, Program, Stmt, TypeExpr, UnaryOp,
};
use crate::diagnostics::Diagnostic;
use crate::token::Span;

const MAX_CALL_DEPTH: usize = 32;

thread_local! {
    /// Arguments passed to the TURCH program on the command line.
    static PROGRAM_ARGS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Set the arguments exposed by `system.args`.
pub fn set_program_args(args: Vec<String>) {
    PROGRAM_ARGS.with(|stored| *stored.borrow_mut() = args);
}

fn program_args() -> Vec<Value> {
    PROGRAM_ARGS.with(|stored| {
        stored
            .borrow()
            .iter()
            .map(|argument| Value::String(argument.clone()))
            .collect()
    })
}

fn collect_enums(items: &[Item], enums: &mut HashMap<String, Vec<String>>) {
    for item in items {
        if let Item::Enum(declaration) = item {
            enums.insert(
                declaration.name.clone(),
                declaration
                    .variants
                    .iter()
                    .map(|variant| variant.name.clone())
                    .collect(),
            );
        }
    }
}

fn collect_functions(
    items: &[Item],
    prefix: &str,
    functions: &mut HashMap<String, Rc<FunctionDecl>>,
) {
    for item in items {
        match item {
            Item::Function(function) => {
                let qualified = format!("{prefix}{}", function.name);
                functions.insert(qualified, Rc::new(function.clone()));
            }
            Item::Impl(declaration) => {
                for method in &declaration.methods {
                    let qualified = format!("{prefix}{}.{}", declaration.struct_name, method.name);
                    functions.insert(qualified, Rc::new(method.clone()));
                }
                // Trait default methods that this impl does not override.
                for item in items {
                    let Item::Trait(trait_declaration) = item else {
                        continue;
                    };
                    if trait_declaration.name != declaration.trait_name {
                        continue;
                    }
                    for method in &trait_declaration.methods {
                        let Some(body) = &method.body else {
                            continue;
                        };
                        if declaration.methods.iter().any(|m| m.name == method.name) {
                            continue;
                        }
                        let default = FunctionDecl {
                            name: method.name.clone(),
                            name_span: method.name_span,
                            type_params: Vec::new(),
                            params: method.params.clone(),
                            return_type: method.return_type.clone(),
                            body: body.clone(),
                            span: method.span,
                        };
                        functions.insert(
                            format!("{prefix}{}.{}", declaration.struct_name, method.name),
                            Rc::new(default),
                        );
                    }
                }
            }
            _ => {}
        }
    }
}

/// Execute a type-checked program, writing `print` output to `output`.
///
/// The interpreter is a tree-walking evaluator. It contains defensive runtime
/// checks for conditions the static checker cannot prove, such as division by
/// zero and integer overflow.
pub fn run<W: Write>(program: &Program, output: &mut W) -> Result<(), Vec<Diagnostic>> {
    let mut functions = HashMap::new();
    collect_functions(&program.items, "", &mut functions);
    for module in &program.modules {
        let prefix = format!("{}.", module.alias);
        collect_functions(&module.program.items, &prefix, &mut functions);
    }

    let mut stdlib_aliases = HashMap::new();
    for import in &program.stdlib {
        stdlib_aliases.insert(import.alias.clone(), import.name.clone());
    }

    let mut enums = HashMap::new();
    collect_enums(&program.items, &mut enums);
    for module in &program.modules {
        collect_enums(&module.program.items, &mut enums);
    }

    let mut interpreter = Interpreter {
        functions,
        stdlib_aliases,
        enums,
        environment: Environment::new_function_scope(),
        output,
        call_depth: 0,
        host_callback: None,
        host_access: None,
        debugger: None,
    };

    for item in &program.items {
        if let Item::Statement(statement) = item {
            if let Err(diagnostic) = interpreter.execute_statement(statement) {
                return Err(vec![diagnostic]);
            }
        }
    }

    Ok(())
}

fn render_result_inner(value: &Value) -> String {
    match value {
        Value::String(text) => format!("\"{text}\""),
        other => other.render(),
    }
}

#[derive(Clone, Debug)]
enum ValueFlow {
    Value(Value),
    Return(Value),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum MapKey {
    Int(i64),
    String(String),
    Bool(bool),
}

#[derive(Debug)]
struct ClosureValue {
    params: Vec<crate::ast::Param>,
    return_type: TypeExpr,
    body: Block,
    captured: Environment,
}

#[derive(Debug)]
struct StructValue {
    name: String,
    fields: HashMap<String, Value>,
}

#[derive(Clone, Debug)]
enum Value {
    Int(i64),
    Float(f64),
    String(String),
    Bool(bool),
    Void,
    ResultOk(Box<Value>),
    ResultErr(Box<Value>),
    Some(Box<Value>),
    None,
    Closure(Rc<ClosureValue>),
    NamedFunction(String),
    HostFunction(Rc<HostFunctionValue>),
    HostRef(Rc<HostRefValue>),
    Enum(String, String, Vec<Value>),
    Struct(Rc<RefCell<StructValue>>),
    Array(Rc<RefCell<Vec<Value>>>),
    Tuple(Rc<RefCell<Vec<Value>>>),
    Map(Rc<RefCell<HashMap<MapKey, Value>>>),
}

/// Action requested by an attached debugger for the current statement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebugAction {
    /// Run until the next breakpoint.
    Continue,
    /// Pause again at the next statement.
    Step,
    /// Stop the program.
    Quit,
}

/// Debugger hook called before every statement.
pub trait DebugHook {
    /// `variables` is a snapshot of visible bindings (nearest scope wins),
    /// already rendered as text.
    fn on_statement(
        &mut self,
        span: Span,
        variables: &[(String, String)],
        call_depth: usize,
    ) -> DebugAction;
}

/// Shared debugger handle (the CLI owns it, the session borrows it).
pub type SharedDebugger = Rc<RefCell<dyn DebugHook>>;

/// A callable owned by the host process, invoked through the bridge.
struct HostFunctionValue {
    id: u64,
    name: String,
}

/// A handle to an object owned by the host process.
struct HostRefValue {
    id: u64,
    label: String,
}

impl std::fmt::Debug for HostRefValue {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HostRefValue")
            .field("id", &self.id)
            .field("label", &self.label)
            .finish()
    }
}

impl std::fmt::Debug for HostFunctionValue {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HostFunctionValue")
            .field("id", &self.id)
            .field("name", &self.name)
            .finish()
    }
}

impl Value {
    fn type_name(&self) -> String {
        match self {
            Value::Int(_) => "Int".to_owned(),
            Value::Float(_) => "Float".to_owned(),
            Value::String(_) => "String".to_owned(),
            Value::Bool(_) => "Bool".to_owned(),
            Value::Void => "Void".to_owned(),
            Value::ResultOk(_) | Value::ResultErr(_) => "Result".to_owned(),
            Value::Some(_) | Value::None => "Option".to_owned(),
            Value::Closure(_) | Value::NamedFunction(_) | Value::HostFunction(_) => {
                "Function".to_owned()
            }
            Value::HostRef(_) => "HostRef".to_owned(),
            Value::Enum(name, variant, _) => format!("{name}.{variant}"),
            Value::Struct(value) => value.borrow().name.clone(),
            Value::Array(_) => "Array".to_owned(),
            Value::Tuple(_) => "Tuple".to_owned(),
            Value::Map(_) => "Map".to_owned(),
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
            Value::ResultOk(value) => format!("Ok({})", render_result_inner(value)),
            Value::ResultErr(value) => format!("Err({})", render_result_inner(value)),
            Value::Some(value) => format!("Some({})", render_result_inner(value)),
            Value::None => "None".to_owned(),
            Value::Closure(_) | Value::NamedFunction(_) => "<function>".to_owned(),
            Value::HostFunction(function) => format!("<host function {}>", function.name),
            Value::HostRef(reference) => format!("<host reference {}>", reference.label),
            Value::Enum(name, variant, _) => format!("{name}.{variant}"),
            Value::Struct(value) => {
                let borrowed = value.borrow();
                let mut fields: Vec<_> = borrowed.fields.iter().collect();
                fields.sort_by_key(|(name, _)| (*name).clone());
                let parts: Vec<String> = fields
                    .into_iter()
                    .map(|(name, value)| format!("{}: {}", name, value.render()))
                    .collect();
                format!("{} {{ {} }}", borrowed.name, parts.join(", "))
            }
            Value::Array(values) => {
                let parts: Vec<String> = values.borrow().iter().map(Value::render).collect();
                format!("[{}]", parts.join(", "))
            }
            Value::Tuple(values) => {
                let parts: Vec<String> = values.borrow().iter().map(Value::render).collect();
                if parts.len() == 1 {
                    format!("({},)", parts[0])
                } else {
                    format!("({})", parts.join(", "))
                }
            }
            Value::Map(entries) => {
                let borrowed = entries.borrow();
                let mut parts: Vec<(String, String)> = borrowed
                    .iter()
                    .map(|(key, value)| {
                        let key = match key {
                            MapKey::Int(value) => value.to_string(),
                            MapKey::String(value) => format!("\"{value}\""),
                            MapKey::Bool(value) => value.to_string(),
                        };
                        (key, value.render())
                    })
                    .collect();
                parts.sort_by(|left, right| left.0.cmp(&right.0));
                let rendered: Vec<String> = parts
                    .into_iter()
                    .map(|(key, value)| format!("{key}: {value}"))
                    .collect();
                format!("Map[{}]", rendered.join(", "))
            }
        }
    }
}

#[derive(Default, Clone, Debug)]
struct Environment {
    scopes: Vec<HashMap<String, Value>>,
}

impl Environment {
    fn new_function_scope() -> Self {
        Self {
            scopes: vec![HashMap::new()],
        }
    }

    fn declare(&mut self, name: &str, value: Value) {
        self.scopes
            .last_mut()
            .expect("environment must always have a scope")
            .insert(name.to_owned(), value);
    }

    fn get(&self, name: &str) -> Option<&Value> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    fn assign(&mut self, name: &str, value: Value) -> bool {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(slot) = scope.get_mut(name) {
                *slot = value;
                return true;
            }
        }
        false
    }

    fn push(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop(&mut self) {
        self.scopes.pop();
    }

    /// Visible bindings (nearest scope wins), rendered as text and sorted.
    fn snapshot(&self) -> Vec<(String, String)> {
        let mut seen: Vec<String> = Vec::new();
        let mut result = Vec::new();
        for scope in self.scopes.iter().rev() {
            let mut names: Vec<&String> = scope.keys().collect();
            names.sort();
            for name in names {
                if !seen.iter().any(|existing| existing == name) {
                    seen.push(name.clone());
                    result.push((name.clone(), scope[name].render()));
                }
            }
        }
        result.sort();
        result
    }

    /// The function/top-level scope.
    fn base_scope(&self) -> &HashMap<String, Value> {
        &self.scopes[0]
    }
}

#[derive(Clone, Debug)]
enum Flow {
    Normal,
    Return(Value),
    Break,
    Continue,
}

struct Interpreter<'a, W: Write> {
    functions: HashMap<String, Rc<FunctionDecl>>,
    stdlib_aliases: HashMap<String, String>,
    enums: HashMap<String, Vec<String>>,
    environment: Environment,
    output: &'a mut W,
    call_depth: usize,
    host_callback: Option<Rc<HostCallback>>,
    host_access: Option<Rc<HostAccess>>,
    debugger: Option<SharedDebugger>,
}

/// Invokes a host-owned callable: `(callback id, arguments, call span)`.
type HostCallback = dyn Fn(u64, Vec<Value>, Span) -> Result<Value, Diagnostic>;

/// Shared reader for host callback responses (the bridge's stdin).
pub type CallbackInput = Rc<RefCell<Box<dyn BufRead>>>;
/// Shared writer for host callback requests (the bridge's stdout).
pub type CallbackOutput = Rc<RefCell<Box<dyn Write>>>;

/// A property of a host reference: an object field or an array index.
#[derive(Clone, Debug, PartialEq, Eq)]
enum RefKey {
    Field(String),
    Index(i64),
}

/// One operation on an object owned by the host process.
enum HostRefOp {
    Get { id: u64, key: RefKey },
    Set { id: u64, key: RefKey, value: Value },
}

/// Performs host reference operations; the bridge sends them to the host.
type HostAccess = dyn Fn(HostRefOp, Span) -> Result<Value, Diagnostic>;

impl<W: Write> Interpreter<'_, W> {
    fn execute_statement(&mut self, statement: &Stmt) -> Result<Flow, Diagnostic> {
        if let Some(debugger) = self.debugger.clone() {
            let variables = self.environment.snapshot();
            let action =
                debugger
                    .borrow_mut()
                    .on_statement(statement.span(), &variables, self.call_depth);
            if action == DebugAction::Quit {
                return Err(Diagnostic::new(
                    "E0399",
                    "Debugger stopped the program",
                    Some(statement.span()),
                ));
            }
        }
        match statement {
            Stmt::Let {
                name, value: expr, ..
            } => {
                let value = match self.evaluate_with_try(expr)? {
                    ValueFlow::Value(value) => value,
                    ValueFlow::Return(error) => return Ok(Flow::Return(error)),
                };
                self.environment.declare(name, value);
                Ok(Flow::Normal)
            }
            Stmt::Assign {
                name,
                name_span,
                value: expr,
                ..
            } => {
                let value = match self.evaluate_with_try(expr)? {
                    ValueFlow::Value(value) => value,
                    ValueFlow::Return(error) => return Ok(Flow::Return(error)),
                };
                if !self.environment.assign(name, value) {
                    return Err(Diagnostic::new(
                        "E0304",
                        format!("Assignment to undefined variable `{name}`"),
                        Some(*name_span),
                    )
                    .with_note("The static checker normally prevents this error."));
                }
                Ok(Flow::Normal)
            }
            Stmt::If {
                condition,
                then_block,
                else_block,
                ..
            } => {
                let condition = self.evaluate_bool(condition, "if condition")?;
                if condition {
                    self.execute_block(then_block)
                } else if let Some(else_block) = else_block {
                    self.execute_block(else_block)
                } else {
                    Ok(Flow::Normal)
                }
            }
            Stmt::While {
                condition, body, ..
            } => {
                loop {
                    let condition = self.evaluate_bool(condition, "while condition")?;
                    if !condition {
                        break;
                    }
                    match self.execute_block(body)? {
                        Flow::Normal | Flow::Continue => {}
                        Flow::Break => break,
                        Flow::Return(value) => return Ok(Flow::Return(value)),
                    }
                }
                Ok(Flow::Normal)
            }
            Stmt::For {
                variable,
                start,
                end,
                body,
                ..
            } => {
                let start_value = self.evaluate(start)?;
                let end_value = self.evaluate(end)?;
                let (Value::Int(start), Value::Int(end)) = (start_value, end_value) else {
                    return Err(Diagnostic::new(
                        "E0309",
                        "For-loop bounds must evaluate to `Int`",
                        Some(statement.span()),
                    )
                    .with_note("The static checker normally prevents this error."));
                };

                let mut current = start;
                while current < end {
                    self.environment.push();
                    self.environment.declare(variable, Value::Int(current));
                    let mut flow = Flow::Normal;
                    for body_statement in &body.statements {
                        match self.execute_statement(body_statement) {
                            Ok(Flow::Normal) => {}
                            Ok(other) => {
                                flow = other;
                                break;
                            }
                            Err(diagnostic) => {
                                self.environment.pop();
                                return Err(diagnostic);
                            }
                        }
                    }
                    self.environment.pop();

                    match flow {
                        Flow::Normal | Flow::Continue => {}
                        Flow::Break => break,
                        Flow::Return(value) => return Ok(Flow::Return(value)),
                    }

                    let Some(next) = current.checked_add(1) else {
                        break;
                    };
                    current = next;
                }
                Ok(Flow::Normal)
            }
            Stmt::ForEach {
                variable,
                iterable,
                body,
                ..
            } => {
                let value = self.evaluate(iterable)?;
                let items: Vec<Value> = match value {
                    Value::Array(values) | Value::Tuple(values) => values.borrow().clone(),
                    Value::Map(entries) => {
                        // Natural order of the key type (Int numerically,
                        // String lexicographically), deterministic per run.
                        let mut keys: Vec<MapKey> = entries.borrow().keys().cloned().collect();
                        keys.sort();
                        keys.into_iter()
                            .map(|key| match key {
                                MapKey::Int(value) => Value::Int(value),
                                MapKey::String(value) => Value::String(value),
                                MapKey::Bool(value) => Value::Bool(value),
                            })
                            .collect()
                    }
                    other => {
                        return Err(Diagnostic::new(
                            "E0309",
                            format!("Cannot iterate over `{}`", other.type_name()),
                            Some(statement.span()),
                        )
                        .with_note("The static checker normally prevents this error."))
                    }
                };
                for item in items {
                    self.environment.push();
                    self.environment.declare(variable, item);
                    let mut flow = Flow::Normal;
                    for body_statement in &body.statements {
                        match self.execute_statement(body_statement) {
                            Ok(Flow::Normal) => {}
                            Ok(other) => {
                                flow = other;
                                break;
                            }
                            Err(diagnostic) => {
                                self.environment.pop();
                                return Err(diagnostic);
                            }
                        }
                    }
                    self.environment.pop();
                    match flow {
                        Flow::Normal | Flow::Continue => {}
                        Flow::Break => break,
                        Flow::Return(value) => return Ok(Flow::Return(value)),
                    }
                }
                Ok(Flow::Normal)
            }
            Stmt::Return { value, .. } => {
                let value = match value {
                    Some(expr) => match self.evaluate_with_try(expr)? {
                        ValueFlow::Value(value) => value,
                        ValueFlow::Return(error) => return Ok(Flow::Return(error)),
                    },
                    None => Value::Void,
                };
                Ok(Flow::Return(value))
            }
            Stmt::Break { .. } => Ok(Flow::Break),
            Stmt::Continue { .. } => Ok(Flow::Continue),
            Stmt::Expr { expr, .. } => {
                self.evaluate(expr)?;
                Ok(Flow::Normal)
            }
        }
    }

    fn execute_block(&mut self, block: &Block) -> Result<Flow, Diagnostic> {
        self.environment.push();
        for statement in &block.statements {
            match self.execute_statement(statement) {
                Ok(Flow::Normal) => {}
                Ok(flow) => {
                    self.environment.pop();
                    return Ok(flow);
                }
                Err(diagnostic) => {
                    self.environment.pop();
                    return Err(diagnostic);
                }
            }
        }
        self.environment.pop();
        Ok(Flow::Normal)
    }

    fn evaluate(&mut self, expr: &Expr) -> Result<Value, Diagnostic> {
        match expr {
            Expr::Int { value, .. } => Ok(Value::Int(*value)),
            Expr::Float { value, .. } => Ok(Value::Float(*value)),
            Expr::String { value, .. } => Ok(Value::String(value.clone())),
            Expr::Bool { value, .. } => Ok(Value::Bool(*value)),
            Expr::Var { name, span } => {
                if name == "None" {
                    // The checker restricts this to Option contexts.
                    return Ok(Value::None);
                }
                if let Some(value) = self.environment.get(name) {
                    Ok(value.clone())
                } else if self.functions.contains_key(name) {
                    Ok(Value::NamedFunction(name.clone()))
                } else {
                    Err(Diagnostic::new(
                        "E0308",
                        format!("Undefined variable `{name}` at runtime"),
                        Some(*span),
                    )
                    .with_note("The static checker normally prevents this error."))
                }
            }
            Expr::Unary { op, operand, span } => {
                let value = self.evaluate(operand)?;
                self.evaluate_unary(*op, value, *span)
            }
            Expr::Binary {
                left,
                op,
                right,
                span,
            } => {
                if *op == BinaryOp::Assign {
                    let value = self.evaluate(right)?;
                    return self.evaluate_assign(left, value);
                }
                if *op == BinaryOp::And {
                    let left = self.evaluate_bool(left, "left operand of `&&`")?;
                    if !left {
                        return Ok(Value::Bool(false));
                    }
                    let right = self.evaluate_bool(right, "right operand of `&&`")?;
                    return Ok(Value::Bool(right));
                }
                if *op == BinaryOp::Or {
                    let left = self.evaluate_bool(left, "left operand of `||`")?;
                    if left {
                        return Ok(Value::Bool(true));
                    }
                    let right = self.evaluate_bool(right, "right operand of `||`")?;
                    return Ok(Value::Bool(right));
                }

                let left = self.evaluate(left)?;
                let right = self.evaluate(right)?;
                self.evaluate_binary(left, *op, right, *span)
            }
            Expr::Call {
                name,
                name_span,
                args,
                span,
            } => {
                if let Some((qualifier, member)) = name.split_once('.') {
                    if let Some(module) = self.stdlib_aliases.get(qualifier).cloned() {
                        let mut values = Vec::with_capacity(args.len());
                        for arg in args {
                            values.push(self.evaluate(arg)?);
                        }
                        return self.call_stdlib(&module, member, values, *span);
                    }
                }
                if name == "Ok" || name == "Err" {
                    let mut values = Vec::with_capacity(args.len());
                    for arg in args {
                        values.push(self.evaluate(arg)?);
                    }
                    if values.len() != 1 {
                        return Err(Diagnostic::new(
                            "E0311",
                            format!("`{name}` expects exactly one argument"),
                            Some(*name_span),
                        ));
                    }
                    let value = values.remove(0);
                    return Ok(if name == "Ok" {
                        Value::ResultOk(Box::new(value))
                    } else {
                        Value::ResultErr(Box::new(value))
                    });
                }
                if name == "Some" || name == "None" {
                    let mut values = Vec::with_capacity(args.len());
                    for arg in args {
                        values.push(self.evaluate(arg)?);
                    }
                    if name == "None" {
                        if !values.is_empty() {
                            return Err(Diagnostic::new(
                                "E0311",
                                "`None` takes no arguments",
                                Some(*name_span),
                            ));
                        }
                        return Ok(Value::None);
                    }
                    if values.len() != 1 {
                        return Err(Diagnostic::new(
                            "E0311",
                            "`Some` expects exactly one argument",
                            Some(*name_span),
                        ));
                    }
                    return Ok(Value::Some(Box::new(values.remove(0))));
                }
                if name == "print" {
                    let mut values = Vec::with_capacity(args.len());
                    for arg in args {
                        values.push(self.evaluate(arg)?);
                    }
                    if values.len() != 1 {
                        return Err(Diagnostic::new(
                            "E0311",
                            "`print` expects exactly one argument",
                            Some(*name_span),
                        )
                        .with_note("The static checker normally prevents this error."));
                    }
                    if matches!(values[0], Value::Void) {
                        return Err(Diagnostic::new(
                            "E0312",
                            "Cannot print a `Void` value",
                            Some(args[0].span()),
                        )
                        .with_note("The static checker normally prevents this error."));
                    }
                    writeln!(self.output, "{}", values[0].render()).map_err(|error| {
                        Diagnostic::new(
                            "E0305",
                            format!("Failed to write program output: {error}"),
                            None,
                        )
                    })?;
                    return Ok(Value::Void);
                }

                // A local binding shadows a top-level function of the same name.
                if let Some(value) = self.environment.get(name).cloned() {
                    let mut values = Vec::with_capacity(args.len());
                    for arg in args {
                        values.push(self.evaluate(arg)?);
                    }
                    return self.call_value(value, values, *span);
                }

                let mut values = Vec::with_capacity(args.len());
                for arg in args {
                    values.push(self.evaluate(arg)?);
                }

                // `value.method(args)` dispatches to the `Struct.method`
                // implementation registered from `impl` blocks.
                if let Some((qualifier, member)) = name.split_once('.') {
                    if let Some(receiver) = self.environment.get(qualifier).cloned() {
                        if let Value::Struct(cell) = &receiver {
                            let struct_name = cell.borrow().name.clone();
                            let key = format!("{struct_name}.{member}");
                            let function = match self.functions.get(&key).cloned() {
                                Some(function) => Some(function),
                                None => {
                                    // Module methods are registered as
                                    // `alias.Struct.method`.
                                    let matches: Vec<Rc<FunctionDecl>> = self
                                        .functions
                                        .iter()
                                        .filter(|(candidate, _)| {
                                            candidate.ends_with(&format!(".{key}"))
                                        })
                                        .map(|(_, function)| function.clone())
                                        .collect();
                                    if matches.len() > 1 {
                                        return Err(Diagnostic::new(
                                            "E0250",
                                            format!(
                                                "Method `{member}` on `{struct_name}` is ambiguous across modules"
                                            ),
                                            Some(*span),
                                        ));
                                    }
                                    matches.into_iter().next()
                                }
                            };
                            if let Some(function) = function {
                                let mut arguments = vec![receiver];
                                arguments.extend(values);
                                return self.call_function(function.as_ref(), arguments, *span);
                            }
                        }
                    }
                }

                if let Some(function) = self.functions.get(name).cloned() {
                    if values.len() != function.params.len() {
                        return Err(Diagnostic::new(
                            "E0313",
                            format!(
                                "Function `{name}` expected {} arguments, received {}",
                                function.params.len(),
                                values.len()
                            ),
                            Some(*span),
                        )
                        .with_note("The static checker normally prevents this error."));
                    }
                    return self.call_function(function.as_ref(), values, *span);
                }

                let callee = self.evaluate(&Expr::Var {
                    name: name.clone(),
                    span: *name_span,
                })?;
                self.call_value(callee, values, *span)
            }
            Expr::Closure {
                params,
                return_type,
                body,
                span: _,
            } => Ok(Value::Closure(Rc::new(ClosureValue {
                params: params.clone(),
                return_type: return_type.clone(),
                body: body.clone(),
                captured: self.environment.clone(),
            }))),
            Expr::MethodCall {
                receiver,
                method,
                method_span,
                args,
                span: _,
            } => {
                let receiver = self.evaluate(receiver)?;
                let Value::Struct(cell) = &receiver else {
                    return Err(Diagnostic::new(
                        "E0249",
                        format!(
                            "Cannot call method `{method}` on `{}`",
                            receiver.type_name()
                        ),
                        Some(*method_span),
                    ));
                };
                let struct_name = cell.borrow().name.clone();
                let key = format!("{struct_name}.{method}");
                let function = match self.functions.get(&key).cloned() {
                    Some(function) => function,
                    None => {
                        // Module methods are registered as `alias.Struct.method`.
                        let matches: Vec<Rc<FunctionDecl>> = self
                            .functions
                            .iter()
                            .filter(|(candidate, _)| candidate.ends_with(&format!(".{key}")))
                            .map(|(_, function)| function.clone())
                            .collect();
                        match matches.len() {
                            1 => matches.into_iter().next().unwrap(),
                            0 => {
                                return Err(Diagnostic::new(
                                    "E0250",
                                    format!("Undefined method `{method}` on `{struct_name}`"),
                                    Some(*method_span),
                                ))
                            }
                            _ => {
                                return Err(Diagnostic::new(
                                    "E0250",
                                    format!(
                                        "Method `{method}` on `{struct_name}` is ambiguous across modules"
                                    ),
                                    Some(*method_span),
                                ))
                            }
                        }
                    }
                };
                let mut arguments = vec![receiver];
                for arg in args {
                    arguments.push(self.evaluate(arg)?);
                }
                self.call_function(function.as_ref(), arguments, *method_span)
            }
            Expr::StructLiteral {
                name,
                name_span: _,
                fields,
                span: _,
            } => {
                let mut values = HashMap::new();
                for (field_name, _, value) in fields {
                    values.insert(field_name.clone(), self.evaluate(value)?);
                }
                Ok(Value::Struct(Rc::new(RefCell::new(StructValue {
                    name: name.clone(),
                    fields: values,
                }))))
            }
            Expr::FieldAccess {
                object,
                field,
                field_span,
                span: _,
            } => {
                let object = self.evaluate(object)?;
                match object {
                    Value::HostRef(reference) => self.host_reference(
                        HostRefOp::Get {
                            id: reference.id,
                            key: RefKey::Field(field.clone()),
                        },
                        *field_span,
                    ),
                    Value::Struct(cell) => {
                        let result = cell.borrow().fields.get(field).cloned();
                        result.ok_or_else(|| {
                            Diagnostic::new(
                                "E0324",
                                format!(
                                    "Structure `{}` has no field `{field}`",
                                    cell.borrow().name
                                ),
                                Some(*field_span),
                            )
                            .with_note("The static checker normally prevents this error.")
                        })
                    }
                    other => Err(Diagnostic::new(
                        "E0323",
                        format!("Cannot access a field on `{}`", other.type_name()),
                        Some(*field_span),
                    )
                    .with_note("The static checker normally prevents this error.")),
                }
            }
            Expr::Array { elements, span: _ } => {
                let mut values = Vec::with_capacity(elements.len());
                for element in elements {
                    values.push(self.evaluate(element)?);
                }
                Ok(Value::Array(Rc::new(RefCell::new(values))))
            }
            Expr::Tuple { elements, span: _ } => {
                let mut values = Vec::with_capacity(elements.len());
                for element in elements {
                    values.push(self.evaluate(element)?);
                }
                Ok(Value::Tuple(Rc::new(RefCell::new(values))))
            }
            Expr::Map { entries, span: _ } => {
                let mut values = HashMap::new();
                for (key, value) in entries {
                    let key_span = key.span();
                    let key = self.evaluate(key)?;
                    let key = match key {
                        Value::Int(value) => MapKey::Int(value),
                        Value::String(value) => MapKey::String(value),
                        Value::Bool(value) => MapKey::Bool(value),
                        other => {
                            return Err(Diagnostic::new(
                                "E0325",
                                format!("Map keys cannot be `{}`", other.type_name()),
                                Some(key_span),
                            )
                            .with_note("The static checker normally prevents this error."));
                        }
                    };
                    values.insert(key, self.evaluate(value)?);
                }
                Ok(Value::Map(Rc::new(RefCell::new(values))))
            }
            Expr::Index {
                collection,
                index,
                span,
            } => {
                let collection = self.evaluate(collection)?;
                let index = self.evaluate(index)?;
                if let Value::HostRef(reference) = &collection {
                    let Value::Int(position) = &index else {
                        return Err(Diagnostic::new(
                            "E0327",
                            "Collection index must be `Int`",
                            Some(*span),
                        )
                        .with_note("The static checker normally prevents this error."));
                    };
                    return self.host_reference(
                        HostRefOp::Get {
                            id: reference.id,
                            key: RefKey::Index(*position),
                        },
                        *span,
                    );
                }
                match collection {
                    Value::Array(values) | Value::Tuple(values) => {
                        let Value::Int(position) = index else {
                            return Err(Diagnostic::new(
                                "E0327",
                                "Collection index must be `Int`",
                                Some(*span),
                            )
                            .with_note("The static checker normally prevents this error."));
                        };
                        if position < 0 {
                            return Err(Diagnostic::new(
                                "E0320",
                                "Collection index cannot be negative",
                                Some(*span),
                            ));
                        }
                        values
                            .borrow()
                            .get(position as usize)
                            .cloned()
                            .ok_or_else(|| {
                                Diagnostic::new(
                                    "E0320",
                                    format!("Index {position} is out of bounds"),
                                    Some(*span),
                                )
                                .with_help("Check the collection length before indexing.")
                            })
                    }
                    Value::Map(entries) => {
                        let key = match index {
                            Value::Int(value) => MapKey::Int(value),
                            Value::String(value) => MapKey::String(value),
                            Value::Bool(value) => MapKey::Bool(value),
                            other => {
                                return Err(Diagnostic::new(
                                    "E0325",
                                    format!("Map keys cannot be `{}`", other.type_name()),
                                    Some(*span),
                                ));
                            }
                        };
                        entries.borrow().get(&key).cloned().ok_or_else(|| {
                            Diagnostic::new("E0328", "Map key not found", Some(*span))
                                .with_help("Check that the key exists before indexing the map.")
                        })
                    }
                    other => Err(Diagnostic::new(
                        "E0329",
                        format!("Cannot index a value of type `{}`", other.type_name()),
                        Some(*span),
                    )
                    .with_note("The static checker normally prevents this error.")),
                }
            }
            Expr::Try { expr, span } => match self.evaluate(expr)? {
                Value::ResultOk(value) => Ok(*value),
                other => Err(Diagnostic::new(
                    "E0334",
                    format!("`?` requires a `Result`, found `{}`", other.type_name()),
                    Some(*span),
                )),
            },
            Expr::EnumVariant {
                enum_name,
                variant,
                args,
                span,
            } => {
                let mut payload = Vec::with_capacity(args.len());
                for argument in args {
                    payload.push(self.evaluate(argument)?);
                }
                // `Struct.associated(...)` is a call, not an enum variant.
                if let Some(function) = self
                    .functions
                    .get(&format!("{enum_name}.{variant}"))
                    .cloned()
                {
                    return self.call_function(&function, payload, *span);
                }
                Ok(Value::Enum(enum_name.clone(), variant.clone(), payload))
            }
            Expr::Match { value, arms, span } => {
                let value = self.evaluate(value)?;
                for arm in arms {
                    let mut bindings = Vec::new();
                    if !matches_pattern(&arm.pattern, &value, &mut bindings, &self.enums) {
                        continue;
                    }
                    if let Some(result) = self.try_match_arm(arm, &bindings)? {
                        return Ok(result);
                    }
                }
                Err(Diagnostic::new(
                    "E0333",
                    format!("No match arm handled `{}`", value.render()),
                    Some(*span),
                ))
            }
            Expr::Cast { expr, ty, span } => {
                let value = self.evaluate(expr)?;
                let TypeExpr::Named { name, .. } = ty else {
                    return Err(Diagnostic::new(
                        "E0330",
                        "Only scalar types can be conversion targets",
                        Some(*span),
                    ));
                };
                convert_value(value, name, *span)
            }
        }
    }

    /// Evaluate one match arm. The caller has already matched the pattern
    /// and collected its bindings. Returns `None` when a guard is false.
    fn try_match_arm(
        &mut self,
        arm: &crate::ast::MatchArm,
        bindings: &[(String, Value)],
    ) -> Result<Option<Value>, Diagnostic> {
        self.environment.push();
        for (name, value) in bindings {
            self.environment.declare(name, value.clone());
        }
        let outcome = match &arm.guard {
            Some(guard) => match self.evaluate(guard) {
                Ok(Value::Bool(true)) => self.evaluate(&arm.body).map(Some),
                Ok(Value::Bool(false)) => Ok(None),
                Ok(other) => Err(Diagnostic::new(
                    "E0332",
                    format!("Match guard must be `Bool`, found `{}`", other.type_name()),
                    Some(guard.span()),
                )),
                Err(diagnostic) => Err(diagnostic),
            },
            None => self.evaluate(&arm.body).map(Some),
        };
        self.environment.pop();
        outcome
    }
    fn evaluate_assign(&mut self, target: &Expr, value: Value) -> Result<Value, Diagnostic> {
        match target {
            Expr::FieldAccess {
                object,
                field,
                field_span,
                ..
            } => {
                let object = self.evaluate(object)?;
                if let Value::HostRef(reference) = &object {
                    return self.host_reference(
                        HostRefOp::Set {
                            id: reference.id,
                            key: RefKey::Field(field.clone()),
                            value,
                        },
                        *field_span,
                    );
                }
                let Value::Struct(cell) = object else {
                    return Err(Diagnostic::new(
                        "E0323",
                        format!("Cannot assign a field on `{}`", object.type_name()),
                        Some(*field_span),
                    ));
                };
                cell.borrow_mut()
                    .fields
                    .insert(field.clone(), value.clone());
                Ok(value)
            }
            Expr::Index {
                collection,
                index,
                span,
            } => {
                let collection = self.evaluate(collection)?;
                let index = self.evaluate(index)?;
                if let Value::HostRef(reference) = &collection {
                    let Value::Int(position) = &index else {
                        return Err(Diagnostic::new(
                            "E0327",
                            "Collection index must be `Int`",
                            Some(*span),
                        ));
                    };
                    return self.host_reference(
                        HostRefOp::Set {
                            id: reference.id,
                            key: RefKey::Index(*position),
                            value,
                        },
                        *span,
                    );
                }
                match (collection, index) {
                    (Value::Array(values) | Value::Tuple(values), Value::Int(position)) => {
                        if position < 0 || position as usize >= values.borrow().len() {
                            return Err(Diagnostic::new(
                                "E0320",
                                format!("Index {position} is out of bounds"),
                                Some(*span),
                            ));
                        }
                        values.borrow_mut()[position as usize] = value.clone();
                        Ok(value)
                    }
                    (Value::Map(entries), key) => {
                        let key = match key {
                            Value::Int(value) => MapKey::Int(value),
                            Value::String(value) => MapKey::String(value),
                            Value::Bool(value) => MapKey::Bool(value),
                            other => {
                                return Err(Diagnostic::new(
                                    "E0325",
                                    format!("Map keys cannot be `{}`", other.type_name()),
                                    Some(*span),
                                ));
                            }
                        };
                        entries.borrow_mut().insert(key, value.clone());
                        Ok(value)
                    }
                    (other, index) => Err(Diagnostic::new(
                        "E0329",
                        format!(
                            "Cannot assign to `{}` using `{}`",
                            other.type_name(),
                            index.type_name()
                        ),
                        Some(*span),
                    )),
                }
            }
            _ => Err(Diagnostic::new(
                "E0103",
                "Invalid assignment target",
                Some(target.span()),
            )),
        }
    }

    fn evaluate_with_try(&mut self, expr: &Expr) -> Result<ValueFlow, Diagnostic> {
        if let Expr::Try { expr: inner, .. } = expr {
            let value = self.evaluate(inner)?;
            return match value {
                Value::ResultOk(value) => Ok(ValueFlow::Value(*value)),
                Value::ResultErr(error) => Ok(ValueFlow::Return(Value::ResultErr(error))),
                other => Err(Diagnostic::new(
                    "E0334",
                    format!("`?` requires a `Result`, found `{}`", other.type_name()),
                    Some(expr.span()),
                )
                .with_note("The static checker normally prevents this error.")),
            };
        }
        self.evaluate(expr).map(ValueFlow::Value)
    }

    fn evaluate_bool(&mut self, expr: &Expr, context: &str) -> Result<bool, Diagnostic> {
        match self.evaluate(expr)? {
            Value::Bool(value) => Ok(value),
            value => Err(Diagnostic::new(
                "E0310",
                format!(
                    "{context} must evaluate to `Bool`, found `{}`",
                    value.type_name()
                ),
                Some(expr.span()),
            )
            .with_note("The static checker normally prevents this error.")),
        }
    }

    fn call_stdlib(
        &mut self,
        module: &str,
        member: &str,
        args: Vec<Value>,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        let invalid = |message: String| {
            Diagnostic::new("E0336", message, Some(span))
                .with_help("Check the standard library function signature.")
        };
        let int_arg = |args: &[Value], index: usize| match args.get(index) {
            Some(Value::Int(value)) => Ok(*value),
            _ => Err(invalid(format!(
                "`{module}.{member}` expects Int argument {index}"
            ))),
        };
        let string_arg = |args: &[Value], index: usize| match args.get(index) {
            Some(Value::String(value)) => Ok(value.clone()),
            _ => Err(invalid(format!(
                "`{module}.{member}` expects String argument {index}"
            ))),
        };
        let round_float = |args: &[Value],
                           index: usize,
                           round: fn(f64) -> f64,
                           span: Span|
         -> Result<Value, Diagnostic> {
            let Some(Value::Float(value)) = args.get(index) else {
                return Err(invalid(format!(
                    "`{module}.{member}` expects Float argument {index}"
                )));
            };
            let rounded = round(*value);
            if !rounded.is_finite()
                || rounded < i64::MIN as f64
                || rounded >= 9_223_372_036_854_775_808.0
            {
                return Err(integer_overflow(span));
            }
            Ok(Value::Int(rounded as i64))
        };

        match (module, member) {
            ("math", "abs") => int_arg(&args, 0)?
                .checked_abs()
                .map(Value::Int)
                .ok_or_else(|| integer_overflow(span)),
            ("math", "sqrt") => {
                let value = int_arg(&args, 0)?;
                if value < 0 {
                    return Err(invalid("`math.sqrt` expects a non-negative Int".to_owned()));
                }
                Ok(Value::Int((value as f64).sqrt() as i64))
            }
            ("math", "min") => Ok(Value::Int(int_arg(&args, 0)?.min(int_arg(&args, 1)?))),
            ("math", "max") => Ok(Value::Int(int_arg(&args, 0)?.max(int_arg(&args, 1)?))),
            ("math", "sqrt_float") => {
                let Some(Value::Float(value)) = args.first() else {
                    return Err(invalid("`math.sqrt_float` expects Float".to_owned()));
                };
                if !value.is_finite() || *value < 0.0 {
                    return Err(invalid(
                        "`math.sqrt_float` expects a non-negative finite value".to_owned(),
                    ));
                }
                Ok(Value::Float(value.sqrt()))
            }
            ("math", "gcd") => {
                let a = int_arg(&args, 0)?.unsigned_abs();
                let b = int_arg(&args, 1)?.unsigned_abs();
                let (mut a, mut b) = (a, b);
                while b != 0 {
                    let remainder = a % b;
                    a = b;
                    b = remainder;
                }
                i64::try_from(a)
                    .map(Value::Int)
                    .map_err(|_| integer_overflow(span))
            }
            ("math", "lcm") => {
                let a = int_arg(&args, 0)?;
                let b = int_arg(&args, 1)?;
                if a == 0 || b == 0 {
                    return Ok(Value::Int(0));
                }
                let (mut x, mut y) = (a.unsigned_abs(), b.unsigned_abs());
                while y != 0 {
                    let remainder = x % y;
                    x = y;
                    y = remainder;
                }
                // Magnitude in u128: `x` can be 2^63, which does not fit in
                // i64 (Lab finding LAB50-005).
                let magnitude = (a.unsigned_abs() as u128 / x as u128) * b.unsigned_abs() as u128;
                match i64::try_from(magnitude) {
                    Ok(value) => Ok(Value::Int(value)),
                    Err(_) => Err(integer_overflow(span)),
                }
            }
            ("math", "clamp") => {
                let value = int_arg(&args, 0)?;
                let low = int_arg(&args, 1)?;
                let high = int_arg(&args, 2)?;
                if low > high {
                    return Err(invalid("`math.clamp` expects low <= high".to_owned()));
                }
                Ok(Value::Int(value.clamp(low, high)))
            }
            ("math", "sign") => Ok(Value::Int(int_arg(&args, 0)?.signum())),
            ("math", "floor") => round_float(&args, 0, f64::floor, span),
            ("math", "ceil") => round_float(&args, 0, f64::ceil, span),
            ("math", "round") => round_float(&args, 0, f64::round, span),
            ("math", "pow") => {
                let base = int_arg(&args, 0)?;
                let exponent = int_arg(&args, 1)?;
                if exponent < 0 {
                    return Err(invalid(
                        "`math.pow` expects a non-negative exponent".to_owned(),
                    ));
                }
                let exponent = u32::try_from(exponent).map_err(|_| integer_overflow(span))?;
                base.checked_pow(exponent)
                    .map(Value::Int)
                    .ok_or_else(|| integer_overflow(span))
            }
            ("string", "length") => Ok(Value::Int(string_arg(&args, 0)?.chars().count() as i64)),
            ("string", "upper") => Ok(Value::String(string_arg(&args, 0)?.to_uppercase())),
            ("string", "lower") => Ok(Value::String(string_arg(&args, 0)?.to_lowercase())),
            ("string", "contains") => Ok(Value::Bool(
                string_arg(&args, 0)?.contains(&string_arg(&args, 1)?),
            )),
            ("collections", "len") => match args.first() {
                Some(Value::Array(values) | Value::Tuple(values)) => {
                    Ok(Value::Int(values.borrow().len() as i64))
                }
                Some(Value::Map(entries)) => Ok(Value::Int(entries.borrow().len() as i64)),
                _ => Err(invalid("`collections.len` expects a collection".to_owned())),
            },
            ("io", "write_file") => {
                let path = string_arg(&args, 0)?;
                let content = string_arg(&args, 1)?;
                match std::fs::write(&path, content) {
                    Ok(()) => Ok(Value::ResultOk(Box::new(Value::Int(0)))),
                    Err(error) => Ok(Value::ResultErr(Box::new(Value::String(error.to_string())))),
                }
            }
            ("io", "read_file") => {
                let path = string_arg(&args, 0)?;
                match std::fs::read_to_string(&path) {
                    Ok(content) => Ok(Value::ResultOk(Box::new(Value::String(content)))),
                    Err(error) => Ok(Value::ResultErr(Box::new(Value::String(error.to_string())))),
                }
            }
            ("time", "sleep") => {
                let millis = int_arg(&args, 0)?;
                if millis < 0 {
                    return Err(invalid(
                        "`time.sleep` expects a non-negative number of milliseconds".to_owned(),
                    ));
                }
                std::thread::sleep(std::time::Duration::from_millis(millis as u64));
                Ok(Value::Void)
            }
            ("time", "elapsed_millis") => {
                let start = int_arg(&args, 0)?;
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis()
                    .min(i64::MAX as u128) as i64;
                Ok(Value::Int(now.saturating_sub(start)))
            }
            ("time", "format_duration") => {
                let millis = int_arg(&args, 0)?;
                if millis < 0 {
                    return Err(invalid(
                        "`time.format_duration` expects a non-negative duration".to_owned(),
                    ));
                }
                let seconds = millis / 1000;
                let remainder = millis % 1000;
                let text = if millis < 1000 {
                    format!("{millis}ms")
                } else if seconds < 60 {
                    format!("{seconds}s {remainder}ms")
                } else {
                    format!("{}m {}s", seconds / 60, seconds % 60)
                };
                Ok(Value::String(text))
            }
            ("time", "now") => {
                let millis = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis();
                Ok(Value::Int(millis.min(i64::MAX as u128) as i64))
            }
            ("system", "platform") => Ok(Value::String(std::env::consts::OS.to_owned())),
            ("system", "args") => Ok(Value::Array(Rc::new(RefCell::new(program_args())))),
            ("string", "trim") => Ok(Value::String(string_arg(&args, 0)?.trim().to_owned())),
            ("string", "chars") => {
                let text = string_arg(&args, 0)?;
                let chars: Vec<Value> = text
                    .chars()
                    .map(|character| Value::String(character.to_string()))
                    .collect();
                Ok(Value::Array(Rc::new(RefCell::new(chars))))
            }
            ("string", "char_at") => {
                let text = string_arg(&args, 0)?;
                let index = int_arg(&args, 1)?;
                match usize::try_from(index).ok().and_then(|index| text.chars().nth(index)) {
                    Some(character) => Ok(Value::String(character.to_string())),
                    None => Err(invalid(format!(
                        "`string.char_at` index {index} is out of bounds for a string of {} characters",
                        text.chars().count()
                    ))),
                }
            }
            ("string", "reverse") => {
                let text = string_arg(&args, 0)?;
                Ok(Value::String(text.chars().rev().collect()))
            }
            ("string", "index_of") => {
                let text = string_arg(&args, 0)?;
                let needle = string_arg(&args, 1)?;
                let index = match text.find(&needle) {
                    Some(byte) => text[..byte].chars().count() as i64,
                    None => -1,
                };
                Ok(Value::Int(index))
            }
            ("string", "repeat") => {
                let text = string_arg(&args, 0)?;
                let count = int_arg(&args, 1)?;
                if count < 0 {
                    return Err(invalid(
                        "`string.repeat` expects a non-negative count".to_owned(),
                    ));
                }
                if text.len() as i128 * count as i128 > 64 * 1024 * 1024 {
                    return Err(invalid(
                        "`string.repeat` result would exceed 64 MiB".to_owned(),
                    ));
                }
                Ok(Value::String(text.repeat(count as usize)))
            }
            ("string", "starts_with") => Ok(Value::Bool(
                string_arg(&args, 0)?.starts_with(&string_arg(&args, 1)?),
            )),
            ("string", "ends_with") => Ok(Value::Bool(
                string_arg(&args, 0)?.ends_with(&string_arg(&args, 1)?),
            )),
            ("string", "replace") => Ok(Value::String(
                string_arg(&args, 0)?.replace(&string_arg(&args, 1)?, &string_arg(&args, 2)?),
            )),
            ("string", "split") => {
                let text = string_arg(&args, 0)?;
                let separator = string_arg(&args, 1)?;
                let parts: Vec<Value> = text
                    .split(separator.as_str())
                    .map(|part| Value::String(part.to_owned()))
                    .collect();
                Ok(Value::Array(Rc::new(RefCell::new(parts))))
            }
            ("string", "parse_int") => {
                let text = string_arg(&args, 0)?;
                match text.parse::<i64>() {
                    Ok(value) => Ok(Value::ResultOk(Box::new(Value::Int(value)))),
                    Err(_) => Ok(Value::ResultErr(Box::new(Value::String(format!(
                        "Cannot parse `{text}` as Int"
                    ))))),
                }
            }
            ("collections", "contains") => match (args.first(), args.get(1)) {
                (Some(Value::Array(values)), Some(needle)) => Ok(Value::Bool(
                    values
                        .borrow()
                        .iter()
                        .any(|value| values_equal(value, needle)),
                )),
                (Some(Value::Tuple(values)), Some(needle)) => Ok(Value::Bool(
                    values
                        .borrow()
                        .iter()
                        .any(|value| values_equal(value, needle)),
                )),
                // The checker allows maps and types the needle as the key
                // type; the runtime must agree (keys, not values).
                (Some(Value::Map(entries)), Some(needle)) => {
                    let key = match needle {
                        Value::Int(value) => MapKey::Int(*value),
                        Value::String(value) => MapKey::String(value.clone()),
                        Value::Bool(value) => MapKey::Bool(*value),
                        other => {
                            return Err(invalid(format!(
                                "`collections.contains` map keys must be Int, String, or Bool, found `{}`",
                                other.type_name()
                            )))
                        }
                    };
                    Ok(Value::Bool(entries.borrow().contains_key(&key)))
                }
                _ => Err(invalid(
                    "`collections.contains` expects a collection and a value".to_owned(),
                )),
            },
            ("collections", "sort_int") => {
                let mut values = match args.first() {
                    Some(Value::Array(values)) => values.borrow().clone(),
                    _ => {
                        return Err(invalid(
                            "`collections.sort_int` expects an [Int]".to_owned(),
                        ))
                    }
                };
                let mut numbers = Vec::with_capacity(values.len());
                for value in values.drain(..) {
                    let Value::Int(number) = value else {
                        return Err(invalid(
                            "`collections.sort_int` expects an [Int]".to_owned(),
                        ));
                    };
                    numbers.push(number);
                }
                numbers.sort();
                Ok(Value::Array(Rc::new(RefCell::new(
                    numbers.into_iter().map(Value::Int).collect(),
                ))))
            }
            ("collections", "index_of_int") => {
                let values = match args.first() {
                    Some(Value::Array(values)) => values.borrow().clone(),
                    _ => {
                        return Err(invalid(
                            "`collections.index_of_int` expects an [Int]".to_owned(),
                        ))
                    }
                };
                let needle = int_arg(&args, 1)?;
                let index = values
                    .iter()
                    .position(|value| matches!(value, Value::Int(number) if *number == needle));
                Ok(Value::Int(match index {
                    Some(index) => index as i64,
                    None => -1,
                }))
            }
            ("collections", "join") => {
                let values = match args.first() {
                    Some(Value::Array(values)) => values.borrow().clone(),
                    _ => return Err(invalid("`collections.join` expects a [String]".to_owned())),
                };
                let separator = string_arg(&args, 1)?;
                let mut parts = Vec::with_capacity(values.len());
                for value in values {
                    let Value::String(text) = value else {
                        return Err(invalid("`collections.join` expects a [String]".to_owned()));
                    };
                    parts.push(text);
                }
                Ok(Value::String(parts.join(&separator)))
            }
            ("collections", "map_int") => {
                let items = match args.first() {
                    Some(Value::Array(values)) => values.borrow().clone(),
                    _ => return Err(invalid("`collections.map_int` expects an [Int]".to_owned())),
                };
                let function = args.get(1).cloned().ok_or_else(|| {
                    invalid("`collections.map_int` expects a function".to_owned())
                })?;
                let mut mapped = Vec::with_capacity(items.len());
                for item in items {
                    mapped.push(self.call_value(function.clone(), vec![item], span)?);
                }
                Ok(Value::Array(Rc::new(RefCell::new(mapped))))
            }
            ("collections", "filter_int") => {
                let items = match args.first() {
                    Some(Value::Array(values)) => values.borrow().clone(),
                    _ => {
                        return Err(invalid(
                            "`collections.filter_int` expects an [Int]".to_owned(),
                        ))
                    }
                };
                let function = args.get(1).cloned().ok_or_else(|| {
                    invalid("`collections.filter_int` expects a function".to_owned())
                })?;
                let mut kept = Vec::new();
                for item in items {
                    match self.call_value(function.clone(), vec![item.clone()], span)? {
                        Value::Bool(true) => kept.push(item),
                        Value::Bool(false) => {}
                        other => {
                            return Err(invalid(format!(
                                "`collections.filter_int` predicate must return Bool, found `{}`",
                                other.type_name()
                            )))
                        }
                    }
                }
                Ok(Value::Array(Rc::new(RefCell::new(kept))))
            }
            ("collections", "fold_int") => {
                let items = match args.first() {
                    Some(Value::Array(values)) => values.borrow().clone(),
                    _ => {
                        return Err(invalid(
                            "`collections.fold_int` expects an [Int]".to_owned(),
                        ))
                    }
                };
                let mut accumulator = match args.get(1) {
                    Some(Value::Int(value)) => *value,
                    _ => {
                        return Err(invalid(
                            "`collections.fold_int` expects an Int seed".to_owned(),
                        ))
                    }
                };
                let function = args.get(2).cloned().ok_or_else(|| {
                    invalid("`collections.fold_int` expects a function".to_owned())
                })?;
                for item in items {
                    match self.call_value(
                        function.clone(),
                        vec![Value::Int(accumulator), item],
                        span,
                    )? {
                        Value::Int(value) => accumulator = value,
                        other => {
                            return Err(invalid(format!(
                                "`collections.fold_int` function must return Int, found `{}`",
                                other.type_name()
                            )))
                        }
                    }
                }
                Ok(Value::Int(accumulator))
            }
            ("collections", "sum") => {
                let items = match args.first() {
                    Some(Value::Array(values)) => values.borrow().clone(),
                    _ => return Err(invalid("`collections.sum` expects an [Int]".to_owned())),
                };
                let mut total: i64 = 0;
                for item in items {
                    let Value::Int(value) = item else {
                        return Err(invalid("`collections.sum` expects an [Int]".to_owned()));
                    };
                    total = total
                        .checked_add(value)
                        .ok_or_else(|| integer_overflow(span))?;
                }
                Ok(Value::Int(total))
            }
            ("collections", "reverse") => match args.first() {
                Some(Value::Array(values)) => {
                    let mut reversed = values.borrow().clone();
                    reversed.reverse();
                    Ok(Value::Array(Rc::new(RefCell::new(reversed))))
                }
                Some(Value::Tuple(values)) => {
                    let mut reversed = values.borrow().clone();
                    reversed.reverse();
                    Ok(Value::Tuple(Rc::new(RefCell::new(reversed))))
                }
                _ => Err(invalid(
                    "`collections.reverse` expects a collection".to_owned(),
                )),
            },
            ("path", "join") => {
                let base = string_arg(&args, 0)?;
                let next = string_arg(&args, 1)?;
                Ok(Value::String(
                    std::path::Path::new(&base)
                        .join(&next)
                        .to_string_lossy()
                        .to_string(),
                ))
            }
            ("path", "file_name") => {
                let value = string_arg(&args, 0)?;
                match std::path::Path::new(&value).file_name() {
                    Some(name) => Ok(Value::String(name.to_string_lossy().to_string())),
                    None => Err(invalid(format!(
                        "`path.file_name` has no file name for `{value}`"
                    ))),
                }
            }
            ("path", "parent") => {
                let value = string_arg(&args, 0)?;
                match std::path::Path::new(&value).parent() {
                    Some(parent) => Ok(Value::String(parent.to_string_lossy().to_string())),
                    None => Err(invalid(format!(
                        "`path.parent` has no parent for `{value}`"
                    ))),
                }
            }
            ("path", "extension") => {
                let value = string_arg(&args, 0)?;
                Ok(Value::String(
                    std::path::Path::new(&value)
                        .extension()
                        .map(|extension| extension.to_string_lossy().to_string())
                        .unwrap_or_default(),
                ))
            }
            ("error", "context") => {
                let message = string_arg(&args, 0)?;
                let cause = string_arg(&args, 1)?;
                let mut fields = HashMap::new();
                fields.insert("message".to_owned(), Value::String(message));
                fields.insert("cause".to_owned(), Value::String(cause));
                Ok(Value::Struct(Rc::new(RefCell::new(StructValue {
                    name: "ErrorContext".to_owned(),
                    fields,
                }))))
            }
            ("error", "message") | ("error", "cause") | ("error", "render") => {
                let Some(Value::Struct(cell)) = args.first() else {
                    return Err(invalid(format!("`error.{member}` expects an ErrorContext")));
                };
                let borrowed = cell.borrow();
                let message = match borrowed.fields.get("message") {
                    Some(Value::String(text)) => text.clone(),
                    _ => String::new(),
                };
                let cause = match borrowed.fields.get("cause") {
                    Some(Value::String(text)) => text.clone(),
                    _ => String::new(),
                };
                Ok(match member {
                    "message" => Value::String(message),
                    "cause" => Value::String(cause),
                    _ => Value::String(format!("{message}: {cause}")),
                })
            }
            ("net", "parse_url") => {
                let text = string_arg(&args, 0)?;
                match parse_url(&text) {
                    Ok((scheme, host, port, path)) => {
                        let fields = vec![
                            Value::String(scheme),
                            Value::String(host),
                            Value::Int(port),
                            Value::String(path),
                        ];
                        Ok(Value::ResultOk(Box::new(Value::Tuple(Rc::new(
                            RefCell::new(fields),
                        )))))
                    }
                    Err(message) => Ok(Value::ResultErr(Box::new(Value::String(message)))),
                }
            }
            ("net", "format_url") => {
                let scheme = string_arg(&args, 0)?;
                let host = string_arg(&args, 1)?;
                let port = int_arg(&args, 2)?;
                let path = string_arg(&args, 3)?;
                // Same validation as `parse_url` so the result round-trips
                // (Lab finding LAB-LIVE-024).
                let problem = if !valid_scheme(&scheme) {
                    Some(format!("Invalid scheme `{scheme}`"))
                } else if host.is_empty() {
                    Some("Missing host".to_owned())
                } else if !(1..=65535).contains(&port) {
                    Some(format!("Port {port} is out of range"))
                } else {
                    None
                };
                match problem {
                    Some(message) => Ok(Value::ResultErr(Box::new(Value::String(message)))),
                    None => {
                        let path = if path.starts_with('/') {
                            path
                        } else {
                            format!("/{path}")
                        };
                        Ok(Value::ResultOk(Box::new(Value::String(format!(
                            "{scheme}://{host}:{port}{path}"
                        )))))
                    }
                }
            }
            ("json", "stringify_pretty") => {
                let value = args.first().cloned().unwrap_or(Value::Void);
                value_to_json(&value, 0)
                    .map(|json| Value::String(json.render_pretty()))
                    .map_err(|reason| invalid(format!("Cannot serialize to JSON: {reason}")))
            }
            ("json", "stringify") => {
                let value = args.first().cloned().unwrap_or(Value::Void);
                value_to_json(&value, 0)
                    .map(|json| Value::String(json.render()))
                    .map_err(|reason| invalid(format!("Cannot serialize to JSON: {reason}")))
            }
            ("json", "is_valid") => {
                let text = string_arg(&args, 0)?;
                Ok(Value::Bool(crate::polyglot::json::parse(&text).is_ok()))
            }
            ("json", "get") => {
                let text = string_arg(&args, 0)?;
                let key = string_arg(&args, 1)?;
                match crate::polyglot::json::parse(&text) {
                    Ok(crate::polyglot::json::Json::Object(entries)) => {
                        match entries.into_iter().find(|(name, _)| *name == key) {
                            Some((_, value)) => {
                                Ok(Value::ResultOk(Box::new(Value::String(value.render()))))
                            }
                            None => Ok(Value::ResultErr(Box::new(Value::String(format!(
                                "No key `{key}`"
                            ))))),
                        }
                    }
                    _ => Ok(Value::ResultErr(Box::new(Value::String(
                        "Not a JSON object".to_owned(),
                    )))),
                }
            }
            ("json", "at") => {
                let text = string_arg(&args, 0)?;
                let index = int_arg(&args, 1)?;
                match crate::polyglot::json::parse(&text) {
                    Ok(crate::polyglot::json::Json::Array(items)) => {
                        // A negative index is out of bounds, never clamped to 0.
                        let value = usize::try_from(index)
                            .ok()
                            .and_then(|position| items.get(position));
                        match value {
                            Some(value) => {
                                Ok(Value::ResultOk(Box::new(Value::String(value.render()))))
                            }
                            None => Ok(Value::ResultErr(Box::new(Value::String(format!(
                                "Index {index} is out of bounds"
                            ))))),
                        }
                    }
                    _ => Ok(Value::ResultErr(Box::new(Value::String(
                        "Not a JSON array".to_owned(),
                    )))),
                }
            }
            ("json", "keys") => {
                let text = string_arg(&args, 0)?;
                match crate::polyglot::json::parse(&text) {
                    Ok(crate::polyglot::json::Json::Object(entries)) => {
                        let keys: Vec<Value> = entries
                            .into_iter()
                            .map(|(key, _)| Value::String(key))
                            .collect();
                        Ok(Value::ResultOk(Box::new(Value::Array(Rc::new(
                            RefCell::new(keys),
                        )))))
                    }
                    _ => Ok(Value::ResultErr(Box::new(Value::String(
                        "Not a JSON object".to_owned(),
                    )))),
                }
            }
            ("json", "array_length") => {
                let text = string_arg(&args, 0)?;
                match crate::polyglot::json::parse(&text) {
                    Ok(crate::polyglot::json::Json::Array(items)) => {
                        Ok(Value::ResultOk(Box::new(Value::Int(items.len() as i64))))
                    }
                    _ => Ok(Value::ResultErr(Box::new(Value::String(
                        "Not a JSON array".to_owned(),
                    )))),
                }
            }
            ("json", "parse_int") => parse_json_scalar(&args, |value| match value {
                crate::polyglot::json::Json::Int(number) => Some(Value::Int(*number)),
                _ => None,
            }),
            ("json", "parse_float") => parse_json_scalar(&args, |value| match value {
                crate::polyglot::json::Json::Float(number) => Some(Value::Float(*number)),
                _ => None,
            }),
            ("json", "parse_bool") => parse_json_scalar(&args, |value| match value {
                crate::polyglot::json::Json::Bool(flag) => Some(Value::Bool(*flag)),
                _ => None,
            }),
            ("json", "parse_string") => parse_json_scalar(&args, |value| match value {
                crate::polyglot::json::Json::String(text) => Some(Value::String(text.clone())),
                _ => None,
            }),
            ("testing", "assert") => match args.first() {
                Some(Value::Bool(true)) => Ok(Value::Void),
                Some(Value::Bool(false)) => {
                    Err(Diagnostic::new("E0338", "Assertion failed", Some(span))
                        .with_help("The tested condition was false."))
                }
                _ => Err(invalid("`testing.assert` expects Bool".to_owned())),
            },
            ("testing", "assert_eq") => {
                let left = int_arg(&args, 0)?;
                let right = int_arg(&args, 1)?;
                if left == right {
                    Ok(Value::Void)
                } else {
                    Err(Diagnostic::new(
                        "E0338",
                        format!("Assertion failed: expected {right}, found {left}"),
                        Some(span),
                    ))
                }
            }
            ("testing", "assert_eq_str") => {
                let left = string_arg(&args, 0)?;
                let right = string_arg(&args, 1)?;
                if left == right {
                    Ok(Value::Void)
                } else {
                    Err(Diagnostic::new(
                        "E0338",
                        format!("Assertion failed: expected `{right}`, found `{left}`"),
                        Some(span),
                    ))
                }
            }
            ("path", "exists") => {
                let value = string_arg(&args, 0)?;
                Ok(Value::Bool(std::path::Path::new(&value).exists()))
            }
            _ => Err(invalid(format!(
                "Unknown standard library function `{module}.{member}`"
            ))),
        }
    }

    fn host_reference(&mut self, operation: HostRefOp, span: Span) -> Result<Value, Diagnostic> {
        let access = self.host_access.clone().ok_or_else(|| {
            Diagnostic::new(
                "E0337",
                "Host references are not available in this session",
                Some(span),
            )
            .with_note("Host references need a bridge session with reference support.")
        })?;
        access(operation, span)
    }

    fn call_value(
        &mut self,
        callee: Value,
        arguments: Vec<Value>,
        call_span: Span,
    ) -> Result<Value, Diagnostic> {
        let closure = match callee {
            Value::NamedFunction(name) => {
                let function = self.functions.get(&name).cloned().ok_or_else(|| {
                    Diagnostic::new(
                        "E0307",
                        format!("Undefined function `{name}` at runtime"),
                        Some(call_span),
                    )
                })?;
                return self.call_function(function.as_ref(), arguments, call_span);
            }
            Value::Closure(closure) => closure,
            Value::HostFunction(function) => {
                let callback = self.host_callback.clone().ok_or_else(|| {
                    Diagnostic::new(
                        "E0336",
                        format!(
                            "Host function `{}` is not available in this session",
                            function.name
                        ),
                        Some(call_span),
                    )
                    .with_note("Host callbacks need a bridge session with callback support.")
                })?;
                return callback(function.id, arguments, call_span);
            }
            other => {
                return Err(Diagnostic::new(
                    "E0335",
                    format!("Cannot call a value of type `{}`", other.type_name()),
                    Some(call_span),
                )
                .with_note("The static checker normally prevents this error."));
            }
        };

        if arguments.len() != closure.params.len() {
            return Err(Diagnostic::new(
                "E0313",
                format!(
                    "Closure expects {} arguments, received {}",
                    closure.params.len(),
                    arguments.len()
                ),
                Some(call_span),
            )
            .with_note("The static checker normally prevents this error."));
        }
        if self.call_depth >= MAX_CALL_DEPTH {
            return Err(Diagnostic::new(
                "E0303",
                "Maximum function call depth exceeded",
                Some(call_span),
            )
            .with_help(format!(
                "TURCH 0.2.0-beta limits recursion to {MAX_CALL_DEPTH} nested calls."
            )));
        }

        let saved = std::mem::replace(&mut self.environment, closure.captured.clone());
        self.call_depth += 1;
        for (param, value) in closure.params.iter().zip(arguments) {
            self.environment.declare(&param.name, value);
        }
        let result = self.execute_block(&closure.body);
        self.call_depth -= 1;
        self.environment = saved;

        match result? {
            Flow::Return(value) => Ok(value),
            Flow::Normal if closure.return_type.is_void() => Ok(Value::Void),
            Flow::Normal => Err(Diagnostic::new(
                "E0306",
                "Closure finished without returning a value",
                Some(call_span),
            )),
            Flow::Break | Flow::Continue => Err(Diagnostic::new(
                "E0314",
                "Loop control escaped a closure body",
                Some(call_span),
            )),
        }
    }

    fn call_function(
        &mut self,
        function: &FunctionDecl,
        arguments: Vec<Value>,
        call_span: Span,
    ) -> Result<Value, Diagnostic> {
        if self.call_depth >= MAX_CALL_DEPTH {
            return Err(Diagnostic::new(
                "E0303",
                "Maximum function call depth exceeded",
                Some(call_span),
            )
            .with_help(format!(
                "TURCH 0.2.0-beta limits recursion to {MAX_CALL_DEPTH} nested calls."
            ))
            .with_note(
                "Deep or non-terminating recursion is not supported by the beta interpreter.",
            ));
        }

        let caller_environment =
            std::mem::replace(&mut self.environment, Environment::new_function_scope());
        self.call_depth += 1;

        for (param, value) in function.params.iter().zip(arguments) {
            self.environment.declare(&param.name, value);
        }

        let result = self.execute_block(&function.body);

        self.call_depth -= 1;
        self.environment = caller_environment;

        match result? {
            Flow::Return(value) => Ok(value),
            Flow::Normal => {
                if function.return_type.is_void() {
                    Ok(Value::Void)
                } else {
                    Err(Diagnostic::new(
                        "E0306",
                        format!(
                            "Function `{}` finished without returning a value",
                            function.name
                        ),
                        Some(function.name_span),
                    )
                    .with_help("Add a `return` on every path."))
                }
            }
            Flow::Break | Flow::Continue => Err(Diagnostic::new(
                "E0314",
                "Loop control escaped a function body",
                Some(function.name_span),
            )
            .with_note("The static checker normally prevents this error.")),
        }
    }

    fn evaluate_unary(&self, op: UnaryOp, value: Value, span: Span) -> Result<Value, Diagnostic> {
        match (op, value) {
            (UnaryOp::Negate, Value::Int(value)) => value
                .checked_neg()
                .map(Value::Int)
                .ok_or_else(|| integer_overflow(span)),
            (UnaryOp::Negate, Value::Float(value)) => Ok(Value::Float(-value)),
            (UnaryOp::Not, Value::Bool(value)) => Ok(Value::Bool(!value)),
            (_, value) => Err(runtime_type_error(
                "unary operator",
                &value.type_name(),
                span,
            )),
        }
    }

    fn evaluate_binary(
        &self,
        left: Value,
        op: BinaryOp,
        right: Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        use BinaryOp::*;

        match (op, left, right) {
            (Assign, _, _) => {
                Err(
                    Diagnostic::new("E0315", "Assignment is not an expression", Some(span))
                        .with_note("The parser handles assignment as a statement."),
                )
            }
            (Add, Value::Int(left), Value::Int(right)) => left
                .checked_add(right)
                .map(Value::Int)
                .ok_or_else(|| integer_overflow(span)),
            (Subtract, Value::Int(left), Value::Int(right)) => left
                .checked_sub(right)
                .map(Value::Int)
                .ok_or_else(|| integer_overflow(span)),
            (Multiply, Value::Int(left), Value::Int(right)) => left
                .checked_mul(right)
                .map(Value::Int)
                .ok_or_else(|| integer_overflow(span)),
            (Divide, Value::Int(_), Value::Int(0)) => Err(division_by_zero(span)),
            (Divide, Value::Int(left), Value::Int(right)) => left
                .checked_div(right)
                .map(Value::Int)
                .ok_or_else(|| integer_overflow(span)),
            (Remainder, Value::Int(_), Value::Int(0)) => Err(division_by_zero(span)),
            (Remainder, Value::Int(left), Value::Int(right)) => left
                .checked_rem(right)
                .map(Value::Int)
                .ok_or_else(|| integer_overflow(span)),

            (Add, Value::Float(left), Value::Float(right)) => Ok(Value::Float(left + right)),
            (Subtract, Value::Float(left), Value::Float(right)) => Ok(Value::Float(left - right)),
            (Multiply, Value::Float(left), Value::Float(right)) => Ok(Value::Float(left * right)),
            (Divide, Value::Float(_), Value::Float(right)) if right == 0.0 => {
                Err(division_by_zero(span))
            }
            (Divide, Value::Float(left), Value::Float(right)) => Ok(Value::Float(left / right)),

            (Add, Value::String(left), Value::String(right)) => Ok(Value::String(left + &right)),

            (Equal, left, right) => Ok(Value::Bool(values_equal(&left, &right))),
            (NotEqual, left, right) => Ok(Value::Bool(!values_equal(&left, &right))),
            (Less, Value::Int(left), Value::Int(right)) => Ok(Value::Bool(left < right)),
            (LessEqual, Value::Int(left), Value::Int(right)) => Ok(Value::Bool(left <= right)),
            (Greater, Value::Int(left), Value::Int(right)) => Ok(Value::Bool(left > right)),
            (GreaterEqual, Value::Int(left), Value::Int(right)) => Ok(Value::Bool(left >= right)),
            (Less, Value::Float(left), Value::Float(right)) => Ok(Value::Bool(left < right)),
            (LessEqual, Value::Float(left), Value::Float(right)) => Ok(Value::Bool(left <= right)),
            (Greater, Value::Float(left), Value::Float(right)) => Ok(Value::Bool(left > right)),
            (GreaterEqual, Value::Float(left), Value::Float(right)) => {
                Ok(Value::Bool(left >= right))
            }
            (Less, Value::String(left), Value::String(right)) => Ok(Value::Bool(left < right)),
            (LessEqual, Value::String(left), Value::String(right)) => {
                Ok(Value::Bool(left <= right))
            }
            (Greater, Value::String(left), Value::String(right)) => Ok(Value::Bool(left > right)),
            (GreaterEqual, Value::String(left), Value::String(right)) => {
                Ok(Value::Bool(left >= right))
            }
            (op, left, right) => Err(Diagnostic::new(
                "E0315",
                format!(
                    "Runtime type error: operator `{}` received `{}` and `{}`",
                    op.symbol(),
                    left.type_name(),
                    right.type_name()
                ),
                Some(span),
            )
            .with_note("The static checker normally prevents this error.")),
        }
    }
}

fn convert_value(value: Value, target: &str, span: Span) -> Result<Value, Diagnostic> {
    let invalid = |message: String| {
        Diagnostic::new("E0330", message, Some(span))
            .with_help("`as` converts between Int, Float, String, and Bool.")
    };

    match target {
        "Int" => match value {
            Value::Int(value) => Ok(Value::Int(value)),
            Value::Float(value) => {
                // Rust's `as` saturates on overflow and maps NaN to zero. Reject
                // those silently wrong results instead.
                if !value.is_finite()
                    || value < (i64::MIN as f64)
                    || value >= 9_223_372_036_854_775_808.0
                {
                    return Err(invalid(format!(
                        "Float value `{value}` is out of range for `Int`"
                    )));
                }
                Ok(Value::Int(value as i64))
            }
            Value::Bool(value) => Ok(Value::Int(if value { 1 } else { 0 })),
            Value::String(value) => value
                .parse::<i64>()
                .map(Value::Int)
                .map_err(|_| invalid(format!("Cannot convert `\"{value}\"` to `Int`"))),
            other => Err(invalid(format!(
                "Cannot convert `{}` to `Int`",
                other.type_name()
            ))),
        },
        "Float" => match value {
            Value::Int(value) => Ok(Value::Float(value as f64)),
            Value::Float(value) => Ok(Value::Float(value)),
            Value::Bool(value) => Ok(Value::Float(if value { 1.0 } else { 0.0 })),
            Value::String(value) => value
                .parse::<f64>()
                .map(Value::Float)
                .map_err(|_| invalid(format!("Cannot convert `\"{value}\"` to `Float`"))),
            other => Err(invalid(format!(
                "Cannot convert `{}` to `Float`",
                other.type_name()
            ))),
        },
        "String" => match value {
            Value::Void => Err(invalid("Cannot convert `Void` to `String`".to_owned())),
            other => Ok(Value::String(other.render())),
        },
        "Bool" => match value {
            Value::Bool(value) => Ok(Value::Bool(value)),
            Value::Int(value) => Ok(Value::Bool(value != 0)),
            Value::Float(value) => Ok(Value::Bool(value != 0.0)),
            Value::String(value) => match value.as_str() {
                "true" => Ok(Value::Bool(true)),
                "false" => Ok(Value::Bool(false)),
                _ => Err(invalid(format!("Cannot convert `\"{value}\"` to `Bool`"))),
            },
            other => Err(invalid(format!(
                "Cannot convert `{}` to `Bool`",
                other.type_name()
            ))),
        },
        other => Err(invalid(format!("Unknown conversion target `{other}`"))),
    }
}

fn values_equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Int(left), Value::Int(right)) => left == right,
        (Value::Float(left), Value::Float(right)) => left == right,
        (Value::String(left), Value::String(right)) => left == right,
        (Value::Bool(left), Value::Bool(right)) => left == right,
        (
            Value::Enum(left_name, left_variant, left_payload),
            Value::Enum(right_name, right_variant, right_payload),
        ) => {
            left_name == right_name
                && left_variant == right_variant
                && left_payload.len() == right_payload.len()
                && left_payload
                    .iter()
                    .zip(right_payload.iter())
                    .all(|(left, right)| values_equal(left, right))
        }
        (Value::Void, Value::Void) => true,
        (Value::HostRef(left), Value::HostRef(right)) => left.id == right.id,
        (Value::ResultOk(left), Value::ResultOk(right))
        | (Value::ResultErr(left), Value::ResultErr(right)) => values_equal(left, right),
        (Value::Some(left), Value::Some(right)) => values_equal(left, right),
        // Functions compare by identity: the same named function, the same
        // closure object, or the same host callback id.
        (Value::NamedFunction(left), Value::NamedFunction(right)) => left == right,
        (Value::Closure(left), Value::Closure(right)) => Rc::ptr_eq(left, right),
        (Value::HostFunction(left), Value::HostFunction(right)) => left.id == right.id,
        (Value::None, Value::None) => true,
        (Value::Struct(left), Value::Struct(right)) => {
            let left = left.borrow();
            let right = right.borrow();
            left.name == right.name
                && left.fields.len() == right.fields.len()
                && left.fields.iter().all(|(name, value)| {
                    right
                        .fields
                        .get(name)
                        .is_some_and(|other| values_equal(value, other))
                })
        }
        (Value::Array(left), Value::Array(right)) | (Value::Tuple(left), Value::Tuple(right)) => {
            let left = left.borrow();
            let right = right.borrow();
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right.iter())
                    .all(|(a, b)| values_equal(a, b))
        }
        (Value::Map(left), Value::Map(right)) => {
            let left = left.borrow();
            let right = right.borrow();
            left.len() == right.len()
                && left.iter().all(|(key, value)| {
                    right
                        .get(key)
                        .is_some_and(|other| values_equal(value, other))
                })
        }
        _ => false,
    }
}

/// Parse a JSON scalar and convert it with `convert`, or return an error.
fn parse_json_scalar(
    args: &[Value],
    convert: impl Fn(&crate::polyglot::json::Json) -> Option<Value>,
) -> Result<Value, Diagnostic> {
    let text = match args.first() {
        Some(Value::String(text)) => text.clone(),
        _ => {
            return Err(Diagnostic::new(
                "E0336",
                "JSON parser expects a String",
                None,
            ))
        }
    };
    match crate::polyglot::json::parse(&text) {
        Ok(value) => match convert(&value) {
            Some(value) => Ok(Value::ResultOk(Box::new(value))),
            None => Ok(Value::ResultErr(Box::new(Value::String(format!(
                "Expected a JSON scalar of another type, found `{text}`"
            ))))),
        },
        Err(reason) => Ok(Value::ResultErr(Box::new(Value::String(format!(
            "Invalid JSON: {reason}"
        ))))),
    }
}

/// Parse a URL into `(scheme, host, port, path)`. Pure: no network access.
/// A URL scheme: a letter followed by letters, digits, `+`, `-`, or `.`.
fn valid_scheme(scheme: &str) -> bool {
    let mut chars = scheme.chars();
    matches!(chars.next(), Some(ch) if ch.is_ascii_alphabetic())
        && chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.'))
}

fn parse_url(text: &str) -> Result<(String, String, i64, String), String> {
    let (scheme, rest) = text
        .split_once("://")
        .ok_or_else(|| format!("Missing scheme in `{text}` (expected `https://host/`)"))?;
    let scheme = scheme.to_ascii_lowercase();
    if !valid_scheme(&scheme) {
        return Err(format!("Invalid scheme `{scheme}`"));
    }
    let (authority, path) = match rest.find('/') {
        Some(index) => (&rest[..index], &rest[index..]),
        None => (rest, "/"),
    };
    if authority.is_empty() {
        return Err("Missing host".to_owned());
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => {
            let port: i64 = port.parse().map_err(|_| format!("Invalid port `{port}`"))?;
            (host, port)
        }
        None => (
            authority,
            match scheme.as_str() {
                "https" => 443,
                _ => 80,
            },
        ),
    };
    if host.is_empty() {
        return Err("Missing host".to_owned());
    }
    if !(1..=65535).contains(&port) {
        return Err(format!("Port {port} is out of range"));
    }
    Ok((scheme, host.to_owned(), port, path.to_owned()))
}

fn integer_overflow(span: Span) -> Diagnostic {
    Diagnostic::new("E0302", "Integer overflow", Some(span))
        .with_help("`Int` arithmetic is checked and limited to the signed 64-bit range.")
}

fn division_by_zero(span: Span) -> Diagnostic {
    Diagnostic::new("E0301", "Division by zero", Some(span))
        .with_help("Check the divisor before dividing.")
}

fn runtime_type_error(operator: &str, found: &str, span: Span) -> Diagnostic {
    Diagnostic::new(
        "E0315",
        format!("Runtime type error: {operator} cannot be applied to `{found}`"),
        Some(span),
    )
    .with_note("The static checker normally prevents this error.")
}

// ---------------------------------------------------------------------------
// Persistent sessions for the polyglot host bridge
// ---------------------------------------------------------------------------

/// Persistent TURCH session used by `turch bridge`.
///
/// Unlike [`run`], a session keeps its top-level variables and functions
/// between snippets, which is what a host-language bridge needs. Snippets are
/// parsed and interpreted directly; there is no cross-snippet static checking.
#[derive(Default)]
pub struct Session {
    functions: HashMap<String, Rc<FunctionDecl>>,
    stdlib_aliases: HashMap<String, String>,
    enums: HashMap<String, Vec<String>>,
    environment: Environment,
    host_callback: Option<Rc<HostCallback>>,
    host_access: Option<Rc<HostAccess>>,
    debugger: Option<SharedDebugger>,
}

impl Session {
    pub fn new() -> Self {
        Self {
            functions: HashMap::new(),
            stdlib_aliases: HashMap::new(),
            enums: HashMap::new(),
            environment: Environment::new_function_scope(),
            host_callback: None,
            host_access: None,
            debugger: None,
        }
    }

    /// Execute a TURCH snippet in the persistent scope, writing `print` output
    /// to `output`.
    pub fn exec<W: Write>(&mut self, source: &str, output: &mut W) -> Result<(), Vec<Diagnostic>> {
        let tokens = crate::lexer::lex(source)?;
        let program = crate::parser::parse(&tokens)?;
        let mut interpreter = self.interpreter(output);
        let result = interpreter.execute_snippet(&program);
        self.absorb(interpreter);
        result
    }

    /// Execute a snippet like [`Self::exec`], but render the value of a
    /// trailing expression statement (the REPL's echo). `Void` renders nothing.
    pub fn eval_render<W: Write>(
        &mut self,
        source: &str,
        output: &mut W,
    ) -> Result<Option<String>, Vec<Diagnostic>> {
        let tokens = crate::lexer::lex(source)?;
        let program = crate::parser::parse(&tokens)?;
        let mut interpreter = self.interpreter(output);
        collect_functions(&program.items, "", &mut interpreter.functions);
        let mut rendered = None;
        let mut failure = None;
        for item in &program.items {
            match item {
                Item::Statement(statement) => {
                    let outcome = if let crate::ast::Stmt::Expr { expr, .. } = statement {
                        match interpreter.evaluate(expr) {
                            Ok(value) => {
                                if !matches!(value, Value::Void) {
                                    rendered = Some(value.render());
                                }
                                Ok(Flow::Normal)
                            }
                            Err(diagnostic) => Err(diagnostic),
                        }
                    } else {
                        interpreter.execute_statement(statement)
                    };
                    match outcome {
                        Ok(Flow::Normal) => {}
                        Ok(_) => break,
                        Err(diagnostic) => {
                            failure = Some(vec![diagnostic]);
                            break;
                        }
                    }
                }
                Item::Import(_) => {
                    failure = Some(vec![Diagnostic::new(
                        "E0400",
                        "Imports are not available inside a REPL session",
                        None,
                    )]);
                    break;
                }
                Item::Function(_)
                | Item::Struct(_)
                | Item::Enum(_)
                | Item::Trait(_)
                | Item::Impl(_)
                | Item::TypeAlias(_) => {}
            }
        }
        self.absorb(interpreter);
        match failure {
            Some(diagnostics) => Err(diagnostics),
            None => Ok(rendered),
        }
    }
    /// Attach a debugger to this session.
    pub fn set_debugger(&mut self, debugger: SharedDebugger) {
        self.debugger = Some(debugger);
    }

    /// Load a whole checked program: declarations plus top-level statements.
    ///
    /// Used by `turch test` so each test function can later be called in the
    /// same session while failures stay isolated.
    pub fn load_program(&mut self, program: &Program) -> Result<(), Vec<Diagnostic>> {
        let mut output: Vec<u8> = Vec::new();
        self.load_program_to(program, &mut output)
    }

    /// Like [`Self::load_program`], writing top-level output to `output`.
    pub fn load_program_to<W: Write>(
        &mut self,
        program: &Program,
        output: &mut W,
    ) -> Result<(), Vec<Diagnostic>> {
        collect_functions(&program.items, "", &mut self.functions);
        for module in &program.modules {
            let prefix = format!("{}.", module.alias);
            collect_functions(&module.program.items, &prefix, &mut self.functions);
            collect_enums(&module.program.items, &mut self.enums);
        }
        collect_enums(&program.items, &mut self.enums);
        for import in &program.stdlib {
            self.stdlib_aliases
                .insert(import.alias.clone(), import.name.clone());
        }

        let mut interpreter = self.interpreter(output);
        let mut result = Ok(());
        for item in &program.items {
            if let Item::Statement(statement) = item {
                match interpreter.execute_statement(statement) {
                    Ok(Flow::Normal) => {}
                    Ok(_) => break,
                    Err(diagnostic) => {
                        result = Err(vec![diagnostic]);
                        break;
                    }
                }
            }
        }
        self.absorb(interpreter);
        result
    }

    /// Call a TURCH function declared in an earlier snippet.
    pub fn call<W: Write>(
        &mut self,
        name: &str,
        arguments: &[crate::polyglot::json::Json],
        output: &mut W,
    ) -> Result<crate::polyglot::json::Json, Vec<Diagnostic>> {
        let mut values = Vec::new();
        for argument in arguments {
            values.push(
                json_to_value(argument)
                    .map_err(|reason| vec![Diagnostic::new("E0400", reason, None)])?,
            );
        }
        let mut interpreter = self.interpreter(output);
        let result = interpreter.call_value(
            Value::NamedFunction(name.to_owned()),
            values,
            Span::new(0, 0),
        );
        self.absorb(interpreter);
        match result {
            Ok(value) => value_to_json(&value, 0)
                .map_err(|reason| vec![Diagnostic::new("E0400", reason, None)]),
            Err(diagnostic) => Err(vec![diagnostic]),
        }
    }

    /// Bind a host value into the TURCH top-level scope.
    pub fn declare_host(
        &mut self,
        name: &str,
        value: &crate::polyglot::json::Json,
    ) -> Result<(), String> {
        let value = json_to_value(value)?;
        self.environment.declare(name, value);
        Ok(())
    }

    /// Enable host callbacks for this session. While TURCH runs, each callback
    /// invocation is written as one JSON line to `output`; the matching result
    /// is read from `input`.
    pub fn enable_host_callbacks(&mut self, input: CallbackInput, output: CallbackOutput) {
        let next_token = Rc::new(RefCell::new(0i64));
        self.host_callback = Some(Rc::new(
            move |id: u64, arguments: Vec<Value>, span: Span| {
                let token = {
                    let mut counter = next_token.borrow_mut();
                    *counter += 1;
                    *counter
                };
                let arguments: Vec<crate::polyglot::json::Json> = arguments
                    .iter()
                    .map(|argument| value_to_json(argument, 0))
                    .collect::<Result<_, _>>()
                    .map_err(|reason| {
                        Diagnostic::new(
                            "E0336",
                            format!("Host callback argument cannot cross the bridge: {reason}"),
                            Some(span),
                        )
                    })?;
                let request = crate::polyglot::json::Json::Object(vec![
                    (
                        "type".to_owned(),
                        crate::polyglot::json::Json::String("callback".to_owned()),
                    ),
                    ("token".to_owned(), crate::polyglot::json::Json::Int(token)),
                    (
                        "callback".to_owned(),
                        crate::polyglot::json::Json::Int(i64::try_from(id).unwrap_or(i64::MAX)),
                    ),
                    (
                        "args".to_owned(),
                        crate::polyglot::json::Json::Array(arguments),
                    ),
                ]);
                {
                    let mut writer = output.borrow_mut();
                    writeln!(writer, "{}", request.render()).map_err(|error| {
                        Diagnostic::new(
                            "E0401",
                            format!("Cannot write host callback request: {error}"),
                            Some(span),
                        )
                    })?;
                    let _ = writer.flush();
                }
                let mut line = String::new();
                let read = input.borrow_mut().read_line(&mut line).map_err(|error| {
                    Diagnostic::new(
                        "E0336",
                        format!("Cannot read the host callback response: {error}"),
                        Some(span),
                    )
                })?;
                if read == 0 {
                    return Err(Diagnostic::new(
                        "E0336",
                        "The host terminated while a callback was pending",
                        Some(span),
                    ));
                }
                let response = crate::polyglot::json::parse(line.trim()).map_err(|reason| {
                    Diagnostic::new(
                        "E0336",
                        format!("Invalid host callback response: {reason}"),
                        Some(span),
                    )
                })?;
                if response.get("token") != Some(&crate::polyglot::json::Json::Int(token)) {
                    return Err(Diagnostic::new(
                        "E0336",
                        "Host callback response does not match the pending token",
                        Some(span),
                    ));
                }
                match response.get("ok") {
                    Some(crate::polyglot::json::Json::Bool(true)) => {
                        let value = response
                            .get("value")
                            .cloned()
                            .unwrap_or(crate::polyglot::json::Json::Null);
                        json_to_value(&value).map_err(|reason| {
                            Diagnostic::new(
                                "E0336",
                                format!("Host callback returned an unsupported value: {reason}"),
                                Some(span),
                            )
                        })
                    }
                    _ => {
                        let message = match response.get("error") {
                            Some(crate::polyglot::json::Json::String(text)) => text.clone(),
                            _ => "unknown host error".to_owned(),
                        };
                        Err(Diagnostic::new(
                            "E0336",
                            format!("Host callback failed: {message}"),
                            Some(span),
                        ))
                    }
                }
            },
        ));
    }

    /// Enable host references: field and index operations on host-owned
    /// objects are forwarded to the host as JSON requests.
    pub fn enable_host_references(&mut self, input: CallbackInput, output: CallbackOutput) {
        let next_token = Rc::new(RefCell::new(0i64));
        self.host_access = Some(Rc::new(move |operation: HostRefOp, span: Span| {
            let token = {
                let mut counter = next_token.borrow_mut();
                *counter += 1;
                *counter
            };
            let (kind, id, key, value) = match operation {
                HostRefOp::Get { id, key } => ("ref_get", id, key, None),
                HostRefOp::Set { id, key, value } => ("ref_set", id, key, Some(value)),
            };
            let key = match key {
                RefKey::Field(name) => crate::polyglot::json::Json::Object(vec![(
                    "field".to_owned(),
                    crate::polyglot::json::Json::String(name),
                )]),
                RefKey::Index(index) => crate::polyglot::json::Json::Object(vec![(
                    "index".to_owned(),
                    crate::polyglot::json::Json::Int(index),
                )]),
            };
            let mut entries = vec![
                (
                    "type".to_owned(),
                    crate::polyglot::json::Json::String(kind.to_owned()),
                ),
                ("token".to_owned(), crate::polyglot::json::Json::Int(token)),
                (
                    "ref".to_owned(),
                    crate::polyglot::json::Json::Int(i64::try_from(id).unwrap_or(i64::MAX)),
                ),
                ("key".to_owned(), key),
            ];
            if let Some(value) = value {
                entries.push((
                    "value".to_owned(),
                    value_to_json(&value, 0).map_err(|reason| {
                        Diagnostic::new(
                            "E0337",
                            format!("Value cannot cross to the host reference: {reason}"),
                            Some(span),
                        )
                    })?,
                ));
            }
            let request = crate::polyglot::json::Json::Object(entries);
            {
                let mut writer = output.borrow_mut();
                writeln!(writer, "{}", request.render()).map_err(|error| {
                    Diagnostic::new(
                        "E0401",
                        format!("Cannot write host reference request: {error}"),
                        Some(span),
                    )
                })?;
                let _ = writer.flush();
            }
            let mut line = String::new();
            let read = input.borrow_mut().read_line(&mut line).map_err(|error| {
                Diagnostic::new(
                    "E0337",
                    format!("Cannot read the host reference response: {error}"),
                    Some(span),
                )
            })?;
            if read == 0 {
                return Err(Diagnostic::new(
                    "E0337",
                    "The host terminated while a reference operation was pending",
                    Some(span),
                ));
            }
            let response = crate::polyglot::json::parse(line.trim()).map_err(|reason| {
                Diagnostic::new(
                    "E0337",
                    format!("Invalid host reference response: {reason}"),
                    Some(span),
                )
            })?;
            if response.get("token") != Some(&crate::polyglot::json::Json::Int(token)) {
                return Err(Diagnostic::new(
                    "E0337",
                    "Host reference response does not match the pending token",
                    Some(span),
                ));
            }
            match response.get("ok") {
                Some(crate::polyglot::json::Json::Bool(true)) => {
                    let value = response
                        .get("value")
                        .cloned()
                        .unwrap_or(crate::polyglot::json::Json::Null);
                    json_to_value(&value).map_err(|reason| {
                        Diagnostic::new(
                            "E0337",
                            format!("Host reference returned an unsupported value: {reason}"),
                            Some(span),
                        )
                    })
                }
                _ => {
                    let message = match response.get("error") {
                        Some(crate::polyglot::json::Json::String(text)) => text.clone(),
                        _ => "unknown host error".to_owned(),
                    };
                    Err(Diagnostic::new(
                        "E0337",
                        format!("Host reference operation failed: {message}"),
                        Some(span),
                    ))
                }
            }
        }));
    }

    /// Snapshot of the top-level scope for the host: convertible bindings and
    /// the names that cannot cross the bridge.
    pub fn bindings(&self) -> (crate::polyglot::json::Json, Vec<(String, String)>) {
        use crate::polyglot::json::Json;
        let mut scope: Vec<(&String, &Value)> = self.environment.base_scope().iter().collect();
        scope.sort_by(|left, right| left.0.cmp(right.0));
        let mut values = Vec::new();
        let mut unconvertible = Vec::new();
        for (name, value) in scope {
            match value_to_json(value, 0) {
                Ok(json) => values.push((name.clone(), json)),
                Err(reason) => unconvertible.push((name.clone(), reason)),
            }
        }
        (Json::Object(values), unconvertible)
    }

    fn interpreter<'a, W: Write>(&mut self, output: &'a mut W) -> Interpreter<'a, W> {
        Interpreter {
            functions: std::mem::take(&mut self.functions),
            stdlib_aliases: std::mem::take(&mut self.stdlib_aliases),
            enums: std::mem::take(&mut self.enums),
            environment: std::mem::take(&mut self.environment),
            output,
            call_depth: 0,
            host_callback: self.host_callback.clone(),
            host_access: self.host_access.clone(),
            debugger: self.debugger.clone(),
        }
    }

    fn absorb<W: Write>(&mut self, mut interpreter: Interpreter<'_, W>) {
        self.functions = std::mem::take(&mut interpreter.functions);
        self.stdlib_aliases = std::mem::take(&mut interpreter.stdlib_aliases);
        self.environment = std::mem::take(&mut interpreter.environment);
    }
}

impl<W: Write> Interpreter<'_, W> {
    fn execute_snippet(&mut self, program: &Program) -> Result<(), Vec<Diagnostic>> {
        collect_functions(&program.items, "", &mut self.functions);
        if !program.modules.is_empty() || !program.stdlib.is_empty() {
            return Err(vec![Diagnostic::new(
                "E0400",
                "Modules are not available inside a bridge session",
                None,
            )]);
        }
        for item in &program.items {
            match item {
                Item::Statement(statement) => match self.execute_statement(statement) {
                    Ok(Flow::Normal) => {}
                    Ok(_) => break,
                    Err(diagnostic) => return Err(vec![diagnostic]),
                },
                Item::Import(_) => {
                    return Err(vec![Diagnostic::new(
                        "E0400",
                        "Imports are not available inside a bridge session",
                        None,
                    )])
                }
                Item::Function(_)
                | Item::Struct(_)
                | Item::Enum(_)
                | Item::Trait(_)
                | Item::Impl(_)
                | Item::TypeAlias(_) => {}
            }
        }
        Ok(())
    }
}

/// Match a pattern against a value, collecting the bound names.
fn matches_pattern(
    pattern: &Pattern,
    value: &Value,
    bindings: &mut Vec<(String, Value)>,
    enums: &HashMap<String, Vec<String>>,
) -> bool {
    match pattern {
        Pattern::Wildcard => true,
        Pattern::Binding(name) => {
            // A bare name that is a declared variant is a variant pattern, not
            // a binding (same rule as the checker).
            let is_variant = enums.values().any(|variants| variants.contains(name))
                || name == "Ok"
                || name == "Err";
            if is_variant {
                match value {
                    Value::Enum(_, variant, _) => variant == name,
                    Value::ResultOk(_) => name == "Ok",
                    Value::Some(_) => name == "Some",
                    Value::None => name == "None",
                    Value::ResultErr(_) => name == "Err",
                    _ => false,
                }
            } else {
                bindings.push((name.clone(), value.clone()));
                true
            }
        }
        Pattern::Variant { variant, fields } => {
            let (name, payload): (&str, &[Value]) = match value {
                Value::Enum(_, variant_name, payload) => (variant_name, payload),
                Value::ResultOk(inner) => ("Ok", std::slice::from_ref(inner)),
                Value::ResultErr(inner) => ("Err", std::slice::from_ref(inner)),
                Value::Some(inner) => ("Some", std::slice::from_ref(inner)),
                Value::None => ("None", &[]),
                _ => return false,
            };
            if name != variant || fields.len() != payload.len() {
                return false;
            }
            fields
                .iter()
                .zip(payload.iter())
                .all(|(field, item)| matches_pattern(field, item, bindings, enums))
        }
        Pattern::Struct { name, fields } => {
            let Value::Struct(cell) = value else {
                return false;
            };
            let borrowed = cell.borrow();
            if &borrowed.name != name {
                return false;
            }
            fields
                .iter()
                .all(|(field, pattern)| match borrowed.fields.get(field) {
                    Some(field_value) => matches_pattern(pattern, field_value, bindings, enums),
                    None => false,
                })
        }
        Pattern::Tuple(elements) => {
            let Value::Tuple(values) = value else {
                return false;
            };
            let borrowed = values.borrow();
            if borrowed.len() != elements.len() {
                return false;
            }
            elements
                .iter()
                .zip(borrowed.iter())
                .all(|(pattern, item)| matches_pattern(pattern, item, bindings, enums))
        }
    }
}

/// Convert a host JSON value into a TURCH runtime value.
fn json_to_value(json: &crate::polyglot::json::Json) -> Result<Value, String> {
    use crate::polyglot::json::Json;
    Ok(match json {
        Json::Null => {
            return Err("TURCH has no null value; pass a concrete value instead".to_owned())
        }
        Json::Bool(value) => Value::Bool(*value),
        Json::Int(value) => Value::Int(*value),
        Json::Float(value) => Value::Float(*value),
        Json::String(value) => Value::String(value.clone()),
        Json::Array(items) => {
            let values = items
                .iter()
                .map(json_to_value)
                .collect::<Result<Vec<_>, _>>()?;
            Value::Array(Rc::new(RefCell::new(values)))
        }
        Json::Object(entries) => {
            // Host references arrive as {"__ref": id, "label": "..."}.
            if let Some((_, Json::Int(id))) = entries.iter().find(|(key, _)| key == "__ref") {
                if *id < 0 {
                    return Err("Host reference id must be non-negative".to_owned());
                }
                let label = entries
                    .iter()
                    .find(|(key, _)| key == "label")
                    .and_then(|(_, value)| match value {
                        Json::String(label) => Some(label.clone()),
                        _ => None,
                    })
                    .unwrap_or_else(|| format!("object {}", id));
                return Ok(Value::HostRef(Rc::new(HostRefValue {
                    id: *id as u64,
                    label,
                })));
            }
            // Host callbacks arrive as {"__callback": id, "name": "..."}.
            if let Some((_, Json::Int(id))) = entries.iter().find(|(key, _)| key == "__callback") {
                if *id < 0 {
                    return Err("Host callback id must be non-negative".to_owned());
                }
                let name = entries
                    .iter()
                    .find(|(key, _)| key == "name")
                    .and_then(|(_, value)| match value {
                        Json::String(name) => Some(name.clone()),
                        _ => None,
                    })
                    .unwrap_or_else(|| "host function".to_owned());
                return Ok(Value::HostFunction(Rc::new(HostFunctionValue {
                    id: *id as u64,
                    name,
                })));
            }
            // Host objects are field-accessible TURCH structures so `user.name`
            // works like it does in the host language. TURCH maps created in
            // TURCH code are exported separately as JSON objects.
            let mut fields = HashMap::new();
            for (key, value) in entries {
                fields.insert(key.clone(), json_to_value(value)?);
            }
            Value::Struct(Rc::new(RefCell::new(StructValue {
                name: "HostObject".to_owned(),
                fields,
            })))
        }
    })
}

/// Maximum value nesting when exporting to the host. Deep or cyclic values are
/// rejected instead of overflowing the stack.
const MAX_EXPORT_DEPTH: usize = 64;

/// Convert a TURCH runtime value into host JSON. Unrepresentable values are an
/// explicit error, never a silent coercion.
fn value_to_json(value: &Value, depth: usize) -> Result<crate::polyglot::json::Json, String> {
    use crate::polyglot::json::Json;
    if depth >= MAX_EXPORT_DEPTH {
        return Err("value is nested too deeply (a reference cycle?)".to_owned());
    }
    Ok(match value {
        Value::Int(value) => Json::Int(*value),
        // JSON has no NaN or infinity: reject instead of writing null and
        // losing the value silently (Lab finding LAB-LIVE-012).
        Value::Float(value) => {
            if !value.is_finite() {
                return Err(format!(
                    "Float value `{value}` cannot be represented in JSON"
                ));
            }
            Json::Float(*value)
        }
        Value::String(value) => Json::String(value.clone()),
        Value::Bool(value) => Json::Bool(*value),
        Value::Void => Json::Null,
        Value::Some(inner) => Json::Object(vec![
            ("option".to_owned(), Json::Bool(true)),
            ("value".to_owned(), value_to_json(inner, depth + 1)?),
        ]),
        Value::None => Json::Object(vec![("option".to_owned(), Json::Bool(false))]),
        Value::ResultOk(inner) => Json::Object(vec![
            ("ok".to_owned(), Json::Bool(true)),
            ("value".to_owned(), value_to_json(inner, depth + 1)?),
        ]),
        Value::ResultErr(inner) => Json::Object(vec![
            ("ok".to_owned(), Json::Bool(false)),
            ("error".to_owned(), value_to_json(inner, depth + 1)?),
        ]),
        Value::Enum(name, variant, payload) => Json::Object(vec![
            ("enum".to_owned(), Json::String(name.clone())),
            ("variant".to_owned(), Json::String(variant.clone())),
            (
                "payload".to_owned(),
                Json::Array(
                    payload
                        .iter()
                        .map(|value| value_to_json(value, depth + 1))
                        .collect::<Result<Vec<_>, _>>()?,
                ),
            ),
        ]),
        Value::Struct(cell) => {
            let borrowed = cell.borrow();
            let mut fields: Vec<(&String, &Value)> = borrowed.fields.iter().collect();
            fields.sort_by(|left, right| left.0.cmp(right.0));
            let mut entries = Vec::new();
            for (name, value) in fields {
                entries.push((name.clone(), value_to_json(value, depth + 1)?));
            }
            Json::Object(entries)
        }
        Value::Array(items) | Value::Tuple(items) => Json::Array(
            items
                .borrow()
                .iter()
                .map(|item| value_to_json(item, depth + 1))
                .collect::<Result<Vec<_>, _>>()?,
        ),
        Value::Map(entries) => {
            let borrowed = entries.borrow();
            let mut pairs: Vec<(String, &Value)> = Vec::new();
            for (key, value) in borrowed.iter() {
                let key = match key {
                    MapKey::String(key) => key.clone(),
                    MapKey::Int(key) => key.to_string(),
                    MapKey::Bool(key) => key.to_string(),
                };
                pairs.push((key, value));
            }
            pairs.sort_by(|left, right| left.0.cmp(&right.0));
            let mut entries = Vec::new();
            for (key, value) in pairs {
                entries.push((key, value_to_json(value, depth + 1)?));
            }
            Json::Object(entries)
        }
        Value::Closure(_) | Value::NamedFunction(_) => {
            return Err("function values cannot cross the bridge yet".to_owned())
        }
        Value::HostFunction(_) => {
            return Err("host callback values cannot cross back to the host".to_owned())
        }
        Value::HostRef(reference) => Json::Object(vec![
            ("__ref".to_owned(), Json::Int(reference.id as i64)),
            ("label".to_owned(), Json::String(reference.label.clone())),
        ]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checker;
    use crate::lexer::lex;
    use crate::parser::parse;

    fn execute(source: &str) -> Result<String, Vec<Diagnostic>> {
        let tokens = lex(source).map_err(|errors| errors)?;
        let program = parse(&tokens).map_err(|errors| errors)?;
        checker::check(&program)?;
        let mut output = Vec::new();
        run(&program, &mut output).map_err(|errors| errors)?;
        Ok(String::from_utf8(output).unwrap())
    }

    #[test]
    fn evaluates_arithmetic_with_precedence() {
        assert_eq!(execute("print(2 + 3 * 4)").unwrap(), "14\n");
    }

    #[test]
    fn formats_values_for_print() {
        assert_eq!(
            execute(
                r#"print(2.5)
print(2.0)
print(true)
print("hello")"#
            )
            .unwrap(),
            "2.5\n2.0\ntrue\nhello\n"
        );
    }

    #[test]
    fn reassigns_and_respects_scope() {
        let source = r#"
            let x = 1
            x = x + 2
            if true {
                let x = 10
                print(x)
            }
            print(x)
        "#;
        assert_eq!(execute(source).unwrap(), "10\n3\n");
    }

    #[test]
    fn calls_functions_with_parameters_and_returns() {
        let source = r#"
            fn add(a: Int, b: Int) -> Int {
                return a + b
            }
            print(add(20, 22))
        "#;
        assert_eq!(execute(source).unwrap(), "42\n");
    }

    #[test]
    fn executes_loops_and_break_continue() {
        let source = r#"
            for n in 1..6 {
                if n == 2 {
                    continue
                }
                if n == 5 {
                    break
                }
                print(n)
            }
        "#;
        assert_eq!(execute(source).unwrap(), "1\n3\n4\n");
    }

    #[test]
    fn short_circuits_logical_operators() {
        let source = r#"
            if false && (1 / 0 == 1) {
                print("bad")
            }
            if true || (1 / 0 == 1) {
                print("ok")
            }
        "#;
        assert_eq!(execute(source).unwrap(), "ok\n");
    }

    #[test]
    fn reports_division_by_zero() {
        let errors = execute("print(1 / 0)").unwrap_err();
        assert_eq!(errors[0].code, "E0301");
    }

    #[test]
    fn reports_integer_overflow() {
        let errors = execute("let x = 9223372036854775807\nprint(x + 1)").unwrap_err();
        assert_eq!(errors[0].code, "E0302");
    }

    #[test]
    fn reports_recursion_limit() {
        // The 32-call limit protects the host stack, but a debug build uses
        // roughly 64 KiB per interpreter call frame, so the default 2 MiB test
        // thread stack is too small. Run on a larger stack and document that
        // the effective safe depth depends on the host stack size.
        let handle = std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(|| {
                let source = r#"
                    fn countdown(n: Int) -> Int {
                        return countdown(n + 1)
                    }
                    print(countdown(0))
                "#;
                let errors = execute(source).unwrap_err();
                assert_eq!(errors[0].code, "E0303");
            })
            .unwrap();
        handle.join().unwrap();
    }
}

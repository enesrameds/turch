//! Minimal CFG-based intermediate representation for a scalar TURCH subset.
//!
//! This is the Phase 16 prototype described in `TURCH_IR_DESIGN.md`. It is not
//! used by the production pipeline: `turch run` still walks the AST and the VM
//! still compiles from the AST. The IR exists to prove the lowering, a
//! constant-folding pass, and differential testing against the interpreter.
//!
//! Supported subset (as of Phase 50 of the 100-phase mission):
//!
//! - functions with parameters and calls (including recursion),
//! - `let`, assignment, `print`, expression statements,
//! - `if`/`else`, `while`, `return`,
//! - Int/Bool literals, variables, arithmetic, comparisons, unary operators.
//!
//! Rejected explicitly: structures, collections, closures, enums, `match`,
//! `Result`/`Option` constructors, `for` loops, method calls, and imports.
//!
//! Analyses and passes: CFG reachability/validation, constant folding,
//! unreachable-block elimination, and a small evaluator used for differential
//! tests against the tree-walking interpreter.

use std::collections::HashMap;

use crate::ast::{BinaryOp, Block, Expr, Item, Program, Stmt, UnaryOp};

#[derive(Clone, Debug, PartialEq)]
pub enum Instruction {
    ConstInt(i64),
    ConstBool(bool),
    Load(String),
    Store(String),
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Negate,
    Not,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Print,
    Pop,
    /// Call a named function with `argc` arguments.
    Call(String, usize),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Terminator {
    Jump(usize),
    Branch {
        then_label: usize,
        else_label: usize,
    },
    Return,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BasicBlock {
    pub label: usize,
    pub instructions: Vec<Instruction>,
    pub terminator: Terminator,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IrFunction {
    pub name: String,
    /// Parameter names, bound to call arguments at entry.
    pub params: Vec<String>,
    pub blocks: Vec<BasicBlock>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IrProgram {
    pub functions: Vec<IrFunction>,
}

/// Runtime state shared by the self-contained program and the linked runtime.
const RUNTIME_STATE: &str = "int64_t stack[1024];\nint sp = 0;";

/// Checked arithmetic helpers of the TURCH C runtime (ABI v0).
const RUNTIME_HELPERS: &str = r#"int64_t turch_add(int64_t a, int64_t b) { int64_t r; if (__builtin_add_overflow(a, b, &r)) { fprintf(stderr, "turch overflow\n"); exit(1); } return r; }
int64_t turch_sub(int64_t a, int64_t b) { int64_t r; if (__builtin_sub_overflow(a, b, &r)) { fprintf(stderr, "turch overflow\n"); exit(1); } return r; }
int64_t turch_mul(int64_t a, int64_t b) { int64_t r; if (__builtin_mul_overflow(a, b, &r)) { fprintf(stderr, "turch overflow\n"); exit(1); } return r; }
int64_t turch_divide(int64_t a, int64_t b) { if (b == 0) { fprintf(stderr, "turch division by zero\n"); exit(1); } if (a == INT64_MIN && b == -1) { fprintf(stderr, "turch overflow\n"); exit(1); } return a / b; }
int64_t turch_remainder(int64_t a, int64_t b) { if (b == 0) { fprintf(stderr, "turch division by zero\n"); exit(1); } if (a == INT64_MIN && b == -1) { fprintf(stderr, "turch overflow\n"); exit(1); } return a % b; }
void turch_print(int64_t value) { printf("%lld\n", (long long)value); }"#;

impl IrProgram {
    /// Lower a checked program's functions into the IR subset.
    pub fn lower(program: &Program) -> Result<Self, String> {
        let mut functions = Vec::new();
        let mut main = Builder::new(0);
        let mut has_main = false;
        for item in &program.items {
            match item {
                Item::Function(function) => {
                    let mut builder = Builder::new(0);
                    builder.lower_block(&function.body)?;
                    builder.finish(Terminator::Return)?;
                    functions.push(IrFunction {
                        name: function.name.clone(),
                        params: function
                            .params
                            .iter()
                            .map(|param| param.name.clone())
                            .collect(),
                        blocks: builder.blocks,
                    });
                }
                Item::Statement(statement) => {
                    has_main = true;
                    main.lower_statement(statement)?;
                }
                _ => {}
            }
        }
        if has_main {
            main.finish(Terminator::Return)?;
            functions.push(IrFunction {
                name: "main".to_owned(),
                params: Vec::new(),
                blocks: main.blocks,
            });
        }
        Ok(Self { functions })
    }

    /// Execute a function of the IR and collect `print` output.
    pub fn run(&self, name: &str) -> Result<Vec<String>, String> {
        let mut output = Vec::new();
        self.call_function(name, &[], &mut output, 0)?;
        Ok(output)
    }

    /// Execute one function with arguments, returning its value (if any).
    fn call_function(
        &self,
        name: &str,
        args: &[Value],
        output: &mut Vec<String>,
        depth: usize,
    ) -> Result<Option<Value>, String> {
        if depth > 32 {
            return Err("IR call depth exceeded".to_owned());
        }
        let function = self
            .functions
            .iter()
            .find(|function| function.name == name)
            .ok_or_else(|| format!("IR function `{name}` not found"))?;
        if args.len() != function.params.len() {
            return Err(format!(
                "IR function `{name}` expects {} argument(s), got {}",
                function.params.len(),
                args.len()
            ));
        }
        let mut variables: HashMap<String, Value> = function
            .params
            .iter()
            .cloned()
            .zip(args.iter().cloned())
            .collect();
        let mut stack: Vec<Value> = Vec::new();
        let mut label = 0usize;
        let mut steps = 0usize;
        loop {
            steps += 1;
            if steps > 1_000_000 {
                return Err("IR execution step limit exceeded".to_owned());
            }
            let block = function
                .blocks
                .iter()
                .find(|block| block.label == label)
                .ok_or_else(|| format!("IR block {label} not found"))?;
            for instruction in &block.instructions {
                if let Instruction::Call(target, argc) = instruction {
                    let mut call_args = Vec::with_capacity(*argc);
                    for _ in 0..*argc {
                        call_args.push(pop(&mut stack)?);
                    }
                    call_args.reverse();
                    let result = self
                        .call_function(target, &call_args, output, depth + 1)?
                        .ok_or_else(|| format!("IR function `{target}` returned no value"))?;
                    stack.push(result);
                } else {
                    execute(instruction, &mut stack, &mut variables, output)?;
                }
            }
            match &block.terminator {
                Terminator::Jump(target) => label = *target,
                Terminator::Branch {
                    then_label,
                    else_label,
                } => {
                    let Value::Bool(condition) = pop(&mut stack)? else {
                        return Err("IR branch condition must be Bool".to_owned());
                    };
                    label = if condition { *then_label } else { *else_label };
                }
                Terminator::Return => return Ok(stack.pop()),
            }
        }
    }

    /// Emit a standalone C program for a function of the scalar subset.
    ///
    /// Experimental research prototype (`TURCH_NATIVE_BACKEND_RESEARCH.md`):
    /// checked arithmetic uses GCC/Clang overflow builtins, values are `int64_t`
    /// (Bool as 0/1), and unsupported IR fails instead of emitting wrong code.
    pub fn emit_c(&self, name: &str) -> Result<String, String> {
        let function = self
            .functions
            .iter()
            .find(|function| function.name == name)
            .ok_or_else(|| format!("IR function `{name}` not found"))?;
        let mut variables: Vec<String> = Vec::new();
        for block in &function.blocks {
            for instruction in &block.instructions {
                if let Instruction::Load(variable) | Instruction::Store(variable) = instruction {
                    if !variables.contains(variable) {
                        variables.push(variable.clone());
                    }
                }
            }
        }
        let index_of = |variable: &str| {
            variables
                .iter()
                .position(|candidate| candidate == variable)
                .unwrap_or(0)
        };

        let mut c = String::new();
        c.push_str("/* TURCH ABI 0: int64 stack machine (stack/sp), turch_* runtime helpers, exit(1) on trapped errors. See TURCH_ABI_DESIGN.md. */\n");
        c.push_str("#include <stdint.h>\n#include <stdio.h>\n#include <stdlib.h>\n\n");
        c.push_str(RUNTIME_STATE);
        c.push('\n');
        c.push('\n');
        c.push_str(RUNTIME_HELPERS);
        c.push('\n');
        c.push('\n');
        c.push_str("int main(void) {\n");
        for (index, variable) in variables.iter().enumerate() {
            c.push_str(&format!("    int64_t v{index} = 0; /* {variable} */\n"));
        }
        for block in &function.blocks {
            c.push_str(&format!("L{}:;\n", block.label));
            for instruction in &block.instructions {
                let statement = match instruction {
                    Instruction::Call(..) => {
                        return Err(
                            "C prototype does not support function calls yet".to_owned()
                        )
                    }
                    Instruction::ConstInt(value) => format!("    stack[sp++] = {value}LL;"),
                    Instruction::ConstBool(value) => {
                        format!("    stack[sp++] = {};", i32::from(*value))
                    }
                    Instruction::Load(variable) => {
                        format!("    stack[sp++] = v{};", index_of(variable))
                    }
                    Instruction::Store(variable) => {
                        format!("    v{} = stack[--sp];", index_of(variable))
                    }
                    Instruction::Add => "    { int64_t b = stack[--sp]; int64_t a = stack[--sp]; stack[sp++] = turch_add(a, b); }".to_owned(),
                    Instruction::Sub => "    { int64_t b = stack[--sp]; int64_t a = stack[--sp]; stack[sp++] = turch_sub(a, b); }".to_owned(),
                    Instruction::Mul => "    { int64_t b = stack[--sp]; int64_t a = stack[--sp]; stack[sp++] = turch_mul(a, b); }".to_owned(),
                    Instruction::Div => "    { int64_t b = stack[--sp]; int64_t a = stack[--sp]; stack[sp++] = turch_divide(a, b); }".to_owned(),
                    Instruction::Rem => "    { int64_t b = stack[--sp]; int64_t a = stack[--sp]; stack[sp++] = turch_remainder(a, b); }".to_owned(),
                    Instruction::Negate => "    { int64_t a = stack[--sp]; if (a == INT64_MIN) { fprintf(stderr, \"turch overflow\\n\"); exit(1); } stack[sp++] = -a; }".to_owned(),
                    Instruction::Not => "    stack[sp - 1] = !stack[sp - 1];".to_owned(),
                    Instruction::Eq => "    { int64_t b = stack[--sp]; int64_t a = stack[--sp]; stack[sp++] = a == b; }".to_owned(),
                    Instruction::Ne => "    { int64_t b = stack[--sp]; int64_t a = stack[--sp]; stack[sp++] = a != b; }".to_owned(),
                    Instruction::Lt => "    { int64_t b = stack[--sp]; int64_t a = stack[--sp]; stack[sp++] = a < b; }".to_owned(),
                    Instruction::Le => "    { int64_t b = stack[--sp]; int64_t a = stack[--sp]; stack[sp++] = a <= b; }".to_owned(),
                    Instruction::Gt => "    { int64_t b = stack[--sp]; int64_t a = stack[--sp]; stack[sp++] = a > b; }".to_owned(),
                    Instruction::Ge => "    { int64_t b = stack[--sp]; int64_t a = stack[--sp]; stack[sp++] = a >= b; }".to_owned(),
                    Instruction::Print => "    turch_print(stack[--sp]);".to_owned(),
                    Instruction::Pop => "    sp--;".to_owned(),
                };
                c.push_str(&statement);
                c.push('\n');
            }
            match &block.terminator {
                Terminator::Jump(target) => c.push_str(&format!("    goto L{target};\n")),
                Terminator::Branch {
                    then_label,
                    else_label,
                } => {
                    c.push_str(&format!(
                        "    if (stack[--sp]) goto L{then_label}; else goto L{else_label};\n"
                    ));
                }
                Terminator::Return => c.push_str("    return 0;\n"),
            }
        }
        c.push_str("}\n");
        Ok(c)
    }

    /// Emit only `main`, compiled against the separate runtime translation
    /// unit ([`runtime_header`] + [`runtime_source`]).
    pub fn emit_c_linked(&self, name: &str) -> Result<String, String> {
        let full = self.emit_c(name)?;
        let index = full
            .find("int main(void) {")
            .ok_or_else(|| "generated C has no main".to_owned())?;
        let mut program = String::from(
            // stdio/stdlib are needed by the inline overflow checks in the
            // generated code (Lab finding LAB-LIVE-023).
            "/* TURCH ABI 0 (linked runtime): see turch_runtime.h and TURCH_ABI_DESIGN.md. */\n#include \"turch_runtime.h\"\n#include <stdio.h>\n#include <stdlib.h>\n\n",
        );
        program.push_str(&full[index..]);
        Ok(program)
    }

    /// Declarations of the TURCH C runtime (ABI v0) for a separately compiled
    /// runtime translation unit.
    pub fn runtime_header() -> String {
        let mut header = String::from(
            "#ifndef TURCH_RUNTIME_H\n#define TURCH_RUNTIME_H\n\n#include <stdint.h>\n\nextern int64_t stack[1024];\nextern int sp;\n\n",
        );
        for line in RUNTIME_HELPERS.lines() {
            if let Some((signature, _)) = line.split_once('{') {
                header.push_str(signature.trim());
                header.push_str(";\n");
            }
        }
        header.push_str("\n#endif\n");
        header
    }

    /// Definition of the TURCH C runtime (ABI v0).
    pub fn runtime_source() -> String {
        format!(
            "#include \"turch_runtime.h\"\n#include <stdio.h>\n#include <stdlib.h>\n\n{RUNTIME_STATE}\n\n{RUNTIME_HELPERS}\n"
        )
    }

    /// Emit a WebAssembly binary for a straight-line function of the scalar
    /// subset (experimental research prototype, `TURCH_WASM_RESEARCH.md`).
    ///
    /// The module imports `env.print` (i64 -> void) and exports `run`. Only a
    /// single block ending in `Return` without branches is supported.
    pub fn emit_wasm(&self, name: &str) -> Result<Vec<u8>, String> {
        let function = self
            .functions
            .iter()
            .find(|function| function.name == name)
            .ok_or_else(|| format!("IR function `{name}` not found"))?;
        if function.blocks.len() != 1 {
            return Err("WASM prototype supports a single straight-line block".to_owned());
        }
        let block = &function.blocks[0];
        if !matches!(block.terminator, Terminator::Return) {
            return Err("WASM prototype requires a block ending in Return".to_owned());
        }
        let mut variables: Vec<String> = Vec::new();
        for instruction in &block.instructions {
            if let Instruction::Load(variable) | Instruction::Store(variable) = instruction {
                if !variables.contains(variable) {
                    variables.push(variable.clone());
                }
            }
        }
        let index_of = |variable: &str| {
            variables
                .iter()
                .position(|candidate| candidate == variable)
                .unwrap_or(0) as u32
        };

        let mut body = Vec::new();
        if variables.is_empty() {
            leb_u32(0, &mut body);
        } else {
            leb_u32(1, &mut body); // one local group
            leb_u32(variables.len() as u32, &mut body);
            body.push(0x7e); // i64
        }
        for instruction in &block.instructions {
            match instruction {
                Instruction::ConstInt(value) => {
                    body.push(0x42);
                    leb_i64(*value, &mut body);
                }
                Instruction::ConstBool(value) => {
                    body.push(0x42);
                    leb_i64(i64::from(*value), &mut body);
                }
                Instruction::Load(variable) => {
                    body.push(0x20);
                    leb_u32(index_of(variable), &mut body);
                }
                Instruction::Store(variable) => {
                    body.push(0x21);
                    leb_u32(index_of(variable), &mut body);
                }
                Instruction::Add => body.push(0x7c),
                Instruction::Sub => body.push(0x7d),
                Instruction::Mul => body.push(0x7e),
                Instruction::Div => body.push(0x7f),
                // i64.rem_s (0x81); 0x80 is div_u, which was emitted before.
                Instruction::Rem => body.push(0x81),
                // Comparisons produce i32 in WASM; extend back to i64 so the
                // prototype stack stays single-typed. Printing a comparison
                // therefore writes 0/1, not true/false (documented).
                Instruction::Eq => body.extend([0x51, 0xad]),
                Instruction::Ne => body.extend([0x52, 0xad]),
                Instruction::Lt => body.extend([0x53, 0xad]),
                Instruction::Le => body.extend([0x57, 0xad]),
                Instruction::Gt => body.extend([0x55, 0xad]),
                Instruction::Ge => body.extend([0x59, 0xad]),
                Instruction::Negate => {
                    // value * -1 (pushing 0 after the value would compute
                    // value - 0 instead of 0 - value).
                    body.extend([0x42, 0x7f, 0x7e]);
                }
                Instruction::Print => {
                    body.push(0x10); // call
                    leb_u32(0, &mut body); // imported print
                }
                Instruction::Pop => body.push(0x1a), // drop
                other => return Err(format!("WASM prototype does not support {other:?} yet")),
            }
        }
        body.push(0x0b); // end

        let mut module = Vec::new();
        module.extend([0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00]);

        // Type section: (i64) -> () and () -> ().
        let mut types = Vec::new();
        leb_u32(2, &mut types);
        types.extend([0x60, 0x01, 0x7e, 0x00]);
        types.extend([0x60, 0x00, 0x00]);
        section(1, types, &mut module);

        // Import section: env.print of type 0.
        let mut imports = Vec::new();
        leb_u32(1, &mut imports);
        imports.extend(wasm_name("env"));
        imports.extend(wasm_name("print"));
        imports.push(0x00); // function
        leb_u32(0, &mut imports);
        section(2, imports, &mut module);

        // Function section: run has type 1.
        let mut functions = Vec::new();
        leb_u32(1, &mut functions);
        leb_u32(1, &mut functions);
        section(3, functions, &mut module);

        // Memory section: one linear memory, minimum one 64 KiB page.
        let mut memory = Vec::new();
        leb_u32(1, &mut memory);
        memory.extend([0x00, 0x01]);
        section(5, memory, &mut module);

        // Global section: immutable i64 abi_version = 0.
        let mut globals = Vec::new();
        leb_u32(1, &mut globals);
        globals.extend([0x7e, 0x00, 0x42, 0x00, 0x0b]);
        section(6, globals, &mut module);

        // Export section: run = function 1, abi_version = global 0,
        // memory = memory 0.
        let mut exports = Vec::new();
        leb_u32(3, &mut exports);
        exports.extend(wasm_name("run"));
        exports.push(0x00);
        leb_u32(1, &mut exports);
        exports.extend(wasm_name("abi_version"));
        exports.push(0x03);
        leb_u32(0, &mut exports);
        exports.extend(wasm_name("memory"));
        exports.push(0x02);
        leb_u32(0, &mut exports);
        section(7, exports, &mut module);

        // Code section.
        let mut code = Vec::new();
        leb_u32(1, &mut code);
        leb_u32(body.len() as u32, &mut code);
        code.extend(body);
        section(10, code, &mut module);

        // Data section: the ABI banner at offset 0, for hosts that read the
        // exported memory. TURCH strings are not lowered yet.
        let banner = b"TURCH ABI 0";
        let mut data = Vec::new();
        leb_u32(1, &mut data);
        leb_u32(0, &mut data); // memory 0
        data.extend([0x41, 0x00, 0x0b]); // i32.const 0; end
        leb_u32(banner.len() as u32, &mut data);
        data.extend(banner);
        section(11, data, &mut module);

        Ok(module)
    }

    /// Fold constant arithmetic and comparisons in every block.
    pub fn fold_constants(&mut self) {
        for function in &mut self.functions {
            for block in &mut function.blocks {
                loop {
                    let mut folded = false;
                    let mut index = 0;
                    while index + 2 < block.instructions.len() {
                        let window = &block.instructions[index..index + 3];
                        if let (Instruction::ConstInt(left), Instruction::ConstInt(right), op) =
                            (&window[0], &window[1], &window[2])
                        {
                            if let Some(value) = fold_int(*left, *right, op) {
                                block
                                    .instructions
                                    .splice(index..index + 3, [Instruction::ConstInt(value)]);
                                folded = true;
                                continue;
                            }
                        }
                        index += 1;
                    }
                    if !folded {
                        break;
                    }
                }
            }
        }
    }
}

fn leb_u32(mut value: u32, out: &mut Vec<u8>) {
    loop {
        let mut byte = (value & 0x7f) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if value == 0 {
            break;
        }
    }
}

fn leb_i64(mut value: i64, out: &mut Vec<u8>) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        let sign = byte & 0x40 != 0;
        if (value == 0 && !sign) || (value == -1 && sign) {
            out.push(byte);
            break;
        }
        out.push(byte | 0x80);
    }
}

fn section(id: u8, payload: Vec<u8>, out: &mut Vec<u8>) {
    out.push(id);
    leb_u32(payload.len() as u32, out);
    out.extend(payload);
}

fn wasm_name(text: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    leb_u32(text.len() as u32, &mut bytes);
    bytes.extend(text.as_bytes());
    bytes
}

/// Short name of an AST construct from its Debug rendering (`For { .. }` ->
/// `For`), so error messages do not dump a whole AST.
fn construct_kind(debug: &str) -> &str {
    debug.split([' ', '{']).next().unwrap_or("construct")
}

fn fold_int(left: i64, right: i64, op: &Instruction) -> Option<i64> {
    match op {
        Instruction::Add => left.checked_add(right),
        Instruction::Sub => left.checked_sub(right),
        Instruction::Mul => left.checked_mul(right),
        Instruction::Div => left.checked_div(right),
        Instruction::Rem => left.checked_rem(right),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Int(i64),
    Bool(bool),
}

fn pop(stack: &mut Vec<Value>) -> Result<Value, String> {
    stack.pop().ok_or_else(|| "IR stack underflow".to_owned())
}

fn execute(
    instruction: &Instruction,
    stack: &mut Vec<Value>,
    variables: &mut HashMap<String, Value>,
    output: &mut Vec<String>,
) -> Result<(), String> {
    match instruction {
        Instruction::ConstInt(value) => stack.push(Value::Int(*value)),
        Instruction::ConstBool(value) => stack.push(Value::Bool(*value)),
        Instruction::Load(name) => stack.push(
            variables
                .get(name)
                .cloned()
                .ok_or_else(|| format!("IR undefined variable `{name}`"))?,
        ),
        Instruction::Store(name) => {
            let value = pop(stack)?;
            variables.insert(name.clone(), value);
        }
        Instruction::Print => {
            let value = pop(stack)?;
            output.push(match value {
                Value::Int(value) => value.to_string(),
                Value::Bool(value) => value.to_string(),
            });
        }
        Instruction::Pop => {
            pop(stack)?;
        }
        Instruction::Negate => {
            let Value::Int(value) = pop(stack)? else {
                return Err("IR `-` expects Int".to_owned());
            };
            stack.push(Value::Int(
                value
                    .checked_neg()
                    .ok_or_else(|| "IR overflow".to_owned())?,
            ));
        }
        Instruction::Not => {
            let Value::Bool(value) = pop(stack)? else {
                return Err("IR `!` expects Bool".to_owned());
            };
            stack.push(Value::Bool(!value));
        }
        other => {
            let right = pop(stack)?;
            let left = pop(stack)?;
            let (Value::Int(left), Value::Int(right)) = (left, right) else {
                return Err(format!("IR {other:?} expects Int operands"));
            };
            let value = match other {
                Instruction::Add => left.checked_add(right),
                Instruction::Sub => left.checked_sub(right),
                Instruction::Mul => left.checked_mul(right),
                Instruction::Div => left.checked_div(right),
                Instruction::Rem => left.checked_rem(right),
                Instruction::Eq => return push_bool(stack, left == right),
                Instruction::Ne => return push_bool(stack, left != right),
                Instruction::Lt => return push_bool(stack, left < right),
                Instruction::Le => return push_bool(stack, left <= right),
                Instruction::Gt => return push_bool(stack, left > right),
                Instruction::Ge => return push_bool(stack, left >= right),
                _ => return Err(format!("IR unsupported instruction {other:?}")),
            };
            stack.push(Value::Int(
                value.ok_or_else(|| "IR integer overflow".to_owned())?,
            ));
        }
    }
    Ok(())
}

fn push_bool(stack: &mut Vec<Value>, value: bool) -> Result<(), String> {
    stack.push(Value::Bool(value));
    Ok(())
}

struct Builder {
    blocks: Vec<BasicBlock>,
    instructions: Vec<Instruction>,
    label: usize,
    next_label: usize,
}

impl Builder {
    fn new(label: usize) -> Self {
        Self {
            blocks: Vec::new(),
            instructions: Vec::new(),
            label,
            next_label: label + 1,
        }
    }

    fn fresh_label(&mut self) -> usize {
        let label = self.next_label;
        self.next_label += 1;
        label
    }

    fn finish(&mut self, terminator: Terminator) -> Result<(), String> {
        if self.blocks.iter().any(|block| block.label == self.label) {
            return Err(format!("IR duplicate block {}", self.label));
        }
        self.blocks.push(BasicBlock {
            label: self.label,
            instructions: std::mem::take(&mut self.instructions),
            terminator,
        });
        Ok(())
    }

    fn start(&mut self, label: usize) {
        self.label = label;
    }

    fn lower_block(&mut self, block: &Block) -> Result<(), String> {
        for statement in &block.statements {
            self.lower_statement(statement)?;
        }
        Ok(())
    }

    fn lower_statement(&mut self, statement: &Stmt) -> Result<(), String> {
        match statement {
            Stmt::Let { name, value, .. } | Stmt::Assign { name, value, .. } => {
                self.lower_expr(value)?;
                self.instructions.push(Instruction::Store(name.clone()));
                Ok(())
            }
            Stmt::Expr { expr, .. } => {
                if let Expr::Call { name, args, .. } = expr {
                    if name == "print" {
                        if let Some(arg) = args.first() {
                            self.lower_expr(arg)?;
                            self.instructions.push(Instruction::Print);
                            return Ok(());
                        }
                    }
                }
                self.lower_expr(expr)?;
                self.instructions.push(Instruction::Pop);
                Ok(())
            }
            Stmt::If {
                condition,
                then_block,
                else_block,
                ..
            } => {
                self.lower_expr(condition)?;
                let then_label = self.fresh_label();
                let else_label = self.fresh_label();
                let end_label = self.fresh_label();
                self.finish(Terminator::Branch {
                    then_label,
                    else_label,
                })?;
                self.start(then_label);
                self.lower_block(then_block)?;
                self.finish(Terminator::Jump(end_label))?;
                self.start(else_label);
                if let Some(else_block) = else_block {
                    self.lower_block(else_block)?;
                }
                self.finish(Terminator::Jump(end_label))?;
                self.start(end_label);
                Ok(())
            }
            Stmt::Return { value, .. } => {
                if let Some(expr) = value {
                    self.lower_expr(expr)?;
                }
                let next = self.fresh_label();
                self.finish(Terminator::Return)?;
                self.start(next);
                Ok(())
            }
            Stmt::While {
                condition, body, ..
            } => {
                let condition_label = self.fresh_label();
                let body_label = self.fresh_label();
                let end_label = self.fresh_label();
                self.finish(Terminator::Jump(condition_label))?;
                self.start(condition_label);
                self.lower_expr(condition)?;
                self.finish(Terminator::Branch {
                    then_label: body_label,
                    else_label: end_label,
                })?;
                self.start(body_label);
                self.lower_block(body)?;
                self.finish(Terminator::Jump(condition_label))?;
                self.start(end_label);
                Ok(())
            }
            other => Err(format!(
                "IR does not support this statement yet: {}",
                construct_kind(&format!("{other:?}"))
            )),
        }
    }

    fn lower_expr(&mut self, expr: &Expr) -> Result<(), String> {
        match expr {
            Expr::Int { value, .. } => {
                self.instructions.push(Instruction::ConstInt(*value));
                Ok(())
            }
            Expr::Bool { value, .. } => {
                self.instructions.push(Instruction::ConstBool(*value));
                Ok(())
            }
            Expr::Var { name, .. } => {
                self.instructions.push(Instruction::Load(name.clone()));
                Ok(())
            }
            Expr::Call { name, args, .. } => {
                if name.contains('.')
                    || matches!(name.as_str(), "print" | "Ok" | "Err" | "Some" | "None")
                {
                    return Err(format!("IR does not support this call yet: {name}"));
                }
                for arg in args {
                    self.lower_expr(arg)?;
                }
                self.instructions
                    .push(Instruction::Call(name.clone(), args.len()));
                Ok(())
            }
            Expr::Unary { op, operand, .. } => {
                self.lower_expr(operand)?;
                self.instructions.push(match op {
                    UnaryOp::Negate => Instruction::Negate,
                    UnaryOp::Not => Instruction::Not,
                });
                Ok(())
            }
            Expr::Binary {
                left, op, right, ..
            } => {
                self.lower_expr(left)?;
                self.lower_expr(right)?;
                let instruction = match op {
                    BinaryOp::Add => Instruction::Add,
                    BinaryOp::Subtract => Instruction::Sub,
                    BinaryOp::Multiply => Instruction::Mul,
                    BinaryOp::Divide => Instruction::Div,
                    BinaryOp::Remainder => Instruction::Rem,
                    BinaryOp::Equal => Instruction::Eq,
                    BinaryOp::NotEqual => Instruction::Ne,
                    BinaryOp::Less => Instruction::Lt,
                    BinaryOp::LessEqual => Instruction::Le,
                    BinaryOp::Greater => Instruction::Gt,
                    BinaryOp::GreaterEqual => Instruction::Ge,
                    other => return Err(format!("IR does not support operator {other:?} yet")),
                };
                self.instructions.push(instruction);
                Ok(())
            }
            other => Err(format!(
                "IR does not support this expression yet: {}",
                construct_kind(&format!("{other:?}"))
            )),
        }
    }
}

// ---------------------------------------------------------------------------
// Control-flow analysis (Phase 49)
// ---------------------------------------------------------------------------

use std::collections::HashSet;

impl IrFunction {
    fn block(&self, label: usize) -> Option<&BasicBlock> {
        self.blocks.iter().find(|block| block.label == label)
    }

    /// CFG successors of a block.
    pub fn successors(&self, label: usize) -> Vec<usize> {
        match self.block(label).map(|block| &block.terminator) {
            Some(Terminator::Jump(target)) => vec![*target],
            Some(Terminator::Branch {
                then_label,
                else_label,
            }) => vec![*then_label, *else_label],
            _ => Vec::new(),
        }
    }

    /// CFG predecessors, keyed by block label.
    pub fn predecessors(&self) -> HashMap<usize, Vec<usize>> {
        let mut map: HashMap<usize, Vec<usize>> = HashMap::new();
        for block in &self.blocks {
            for target in self.successors(block.label) {
                map.entry(target).or_default().push(block.label);
            }
        }
        map
    }

    /// Blocks reachable from the entry block (label 0).
    pub fn reachable_blocks(&self) -> HashSet<usize> {
        let mut reachable = HashSet::new();
        let mut worklist = vec![self.blocks.first().map(|block| block.label).unwrap_or(0)];
        while let Some(label) = worklist.pop() {
            if !reachable.insert(label) {
                continue;
            }
            worklist.extend(self.successors(label));
        }
        reachable
    }

    /// Blocks that can never execute, sorted.
    pub fn unreachable_blocks(&self) -> Vec<usize> {
        let reachable = self.reachable_blocks();
        let mut unreachable: Vec<usize> = self
            .blocks
            .iter()
            .map(|block| block.label)
            .filter(|label| !reachable.contains(label))
            .collect();
        unreachable.sort();
        unreachable
    }

    /// Structural CFG validation for diagnostics.
    pub fn validate_cfg(&self) -> Result<(), String> {
        let mut seen = HashSet::new();
        for block in &self.blocks {
            if !seen.insert(block.label) {
                return Err(format!("IR duplicate block {}", block.label));
            }
        }
        for block in &self.blocks {
            for target in self.successors(block.label) {
                if !seen.contains(&target) {
                    return Err(format!(
                        "IR block {} jumps to missing block {target}",
                        block.label
                    ));
                }
            }
        }
        Ok(())
    }
}

impl IrProgram {
    /// Remove blocks unreachable from the entry of every function.
    pub fn eliminate_unreachable(&mut self) {
        for function in &mut self.functions {
            let reachable = function.reachable_blocks();
            function
                .blocks
                .retain(|block| reachable.contains(&block.label));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{check_source, run_source};

    fn lower(source: &str) -> IrProgram {
        let tokens = crate::lexer::lex(source).unwrap();
        let program = crate::parser::parse(&tokens).unwrap();
        check_source(source).unwrap();
        IrProgram::lower(&program).unwrap()
    }

    fn interpreter_output(source: &str) -> Vec<String> {
        let mut output = Vec::new();
        run_source(source, &mut output).unwrap();
        String::from_utf8(output)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn lowers_and_runs_arithmetic() {
        let source = "let x = 1 + 2\nprint(x * 3)\n";
        let ir = lower(source);
        assert_eq!(ir.run("main").unwrap(), vec!["9"]);
        assert_eq!(ir.run("main").unwrap(), interpreter_output(source));
    }

    #[test]
    fn constant_folding_replaces_arithmetic() {
        let source = "let x = 1 + 2 * 3\nprint(x)\n";
        let mut ir = lower(source);
        ir.fold_constants();
        let instructions: Vec<&Instruction> =
            ir.functions[0].blocks[0].instructions.iter().collect();
        assert!(!instructions
            .iter()
            .any(|instruction| matches!(instruction, Instruction::Add | Instruction::Mul)));
        assert_eq!(ir.run("main").unwrap(), vec!["7"]);
    }

    #[test]
    fn lowers_control_flow_and_matches_the_interpreter() {
        let source = "let total = 0\nlet i = 0\nwhile i < 3 {\n    if i == 1 {\n        total = total + 10\n    } else {\n        total = total + 1\n    }\n    i = i + 1\n}\nprint(total)\n";
        let mut ir = lower(source);
        ir.fold_constants();
        let expected = interpreter_output(source);
        assert_eq!(ir.run("main").unwrap(), expected);
        assert_eq!(expected, vec!["12"]);
    }

    #[test]
    fn c_backend_matches_the_interpreter_when_gcc_is_available() {
        if std::process::Command::new("gcc")
            .arg("--version")
            .output()
            .is_err()
        {
            eprintln!("skipping: gcc is not installed");
            return;
        }
        let source = "let total = 0\nlet i = 0\nwhile i < 3 {\n    if i == 1 {\n        total = total + 10\n    } else {\n        total = total + 1\n    }\n    i = i + 1\n}\nprint(total)\n";
        let mut ir = lower(source);
        ir.fold_constants();
        let expected = interpreter_output(source);
        let c = ir.emit_c("main").unwrap();

        let dir = std::env::temp_dir().join(format!("turch_c_backend_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let c_path = dir.join("program.c");
        let exe_path = dir.join(if cfg!(windows) {
            "program.exe"
        } else {
            "program"
        });
        std::fs::write(&c_path, c).unwrap();
        let compile = std::process::Command::new("gcc")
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
        let executed = std::process::Command::new(&exe_path).output().unwrap();
        assert!(executed.status.success());
        let output: Vec<String> = String::from_utf8_lossy(&executed.stdout)
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(output, expected);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn emitters_reject_unsupported_constructs_explicitly() {
        // Missing function name.
        let empty = IrProgram {
            functions: Vec::new(),
        };
        assert!(empty.emit_c("main").is_err());
        assert!(empty.emit_wasm("main").is_err());

        // WASM has no branches: a while loop is an explicit error, not a
        // silently wrong module.
        let looping = lower("let i = 0\nwhile i < 3 {\n    i = i + 1\n}\nprint(i)\n");
        let error = looping.emit_wasm("main").unwrap_err();
        assert!(
            error.contains("straight-line") || error.contains("not support"),
            "{error}"
        );

        // C has no function calls in the prototype.
        let calling = lower("fn f(x: Int) -> Int {\n    return x\n}\nprint(f(1))\n");
        let error = calling.emit_c("main").unwrap_err();
        assert!(error.contains("function calls"), "{error}");
    }

    #[test]
    fn wasm_backend_validates_and_runs_in_node() {
        let source = "let x = 2 + 3\nprint(x * 2)\n";
        let parsed = run_wasm_in_node(source);
        let expected = interpreter_output(source);
        assert_eq!(parsed, expected);
    }

    #[test]
    fn wasm_backend_extended_subset_runs_in_node() {
        // Comparisons produce 0/1 (documented difference from true/false),
        // multiple prints and locals are supported.
        let parsed = run_wasm_in_node("let a = 7\nlet b = 3\nprint(a - b)\nprint(a < b)\nprint(a == b)\nprint(a >= b)\nprint(a % b)\n");
        assert_eq!(parsed, vec!["4", "0", "0", "1", "1"]);
        // Signed remainder follows the dividend (Lab finding LAB-LIVE-022).
        let parsed = run_wasm_in_node("print(-7 % 3)\nprint(7 % -3)\n");
        assert_eq!(parsed, vec!["-1", "1"]);
    }

    fn run_wasm_in_node(source: &str) -> Vec<String> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        if std::process::Command::new("node")
            .arg("--version")
            .output()
            .is_err()
        {
            eprintln!("skipping: node is not installed");
            return Vec::new();
        }
        let mut ir = lower(source);
        ir.fold_constants();
        let wasm = ir.emit_wasm("main").unwrap();
        let id = NEXT.fetch_add(1, Ordering::Relaxed);

        let dir =
            std::env::temp_dir().join(format!("turch_wasm_backend_{}_{}", std::process::id(), id));
        std::fs::create_dir_all(&dir).unwrap();
        let wasm_path = dir.join("program.wasm");
        let harness_path = dir.join("run.mjs");
        std::fs::write(&wasm_path, wasm).unwrap();
        std::fs::write(
            &harness_path,
            r#"import { readFileSync } from "node:fs";
const bytes = readFileSync(process.argv[2]);
const lines = [];
const instance = new WebAssembly.Instance(new WebAssembly.Module(bytes), {
  env: { print: (value) => lines.push(String(value)) },
});
if (instance.exports.abi_version.value !== 0n) throw new Error("unexpected ABI version");
if (typeof instance.exports.run !== "function") throw new Error("missing run export");
const memory = new Uint8Array(instance.exports.memory.buffer);
if (memory.length < 65536) throw new Error("memory page missing");
const banner = "TURCH ABI 0";
for (let i = 0; i < banner.length; i++) {
  if (memory[i] !== banner.charCodeAt(i)) throw new Error("data section banner mismatch");
}
instance.exports.run();
console.log(JSON.stringify(lines));
"#,
        )
        .unwrap();
        let output = std::process::Command::new("node")
            .arg(&harness_path)
            .arg(&wasm_path)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "node failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let parsed: Vec<String> = serde_less_parse(stdout.trim());
        let _ = std::fs::remove_dir_all(&dir);
        parsed
    }

    /// Parse a JSON array of strings without a JSON dependency.
    fn serde_less_parse(text: &str) -> Vec<String> {
        let inner = text.trim().trim_start_matches('[').trim_end_matches(']');
        if inner.trim().is_empty() {
            return Vec::new();
        }
        inner
            .split(',')
            .map(|item| item.trim().trim_matches('"').replace("\\n", "\n"))
            .collect()
    }

    #[test]
    fn function_calls_and_recursion_match_the_interpreter() {
        let source = "fn fact(n: Int) -> Int {\n    if n <= 1 { return 1 }\n    return n * fact(n - 1)\n}\nprint(fact(5))\n";
        let mut ir = lower(source);
        ir.fold_constants();
        let expected = interpreter_output(source);
        assert_eq!(ir.run("main").unwrap(), expected);
        assert_eq!(expected, vec!["120"]);
    }

    #[test]
    fn call_depth_is_limited() {
        let source = "fn down(n: Int) -> Int {\n    return down(n + 1)\n}\nprint(down(0))\n";
        let mut ir = lower(source);
        ir.fold_constants();
        let error = ir.run("main").unwrap_err();
        assert!(error.contains("call depth"), "{error}");
    }

    #[test]
    fn cfg_analysis_finds_and_removes_unreachable_blocks() {
        let mut program = IrProgram {
            functions: vec![IrFunction {
                name: "main".to_owned(),
                params: Vec::new(),
                blocks: vec![
                    BasicBlock {
                        label: 0,
                        instructions: vec![Instruction::ConstInt(1)],
                        terminator: Terminator::Return,
                    },
                    BasicBlock {
                        label: 1,
                        instructions: vec![Instruction::ConstInt(2)],
                        terminator: Terminator::Jump(0),
                    },
                ],
            }],
        };
        let function = &program.functions[0];
        assert!(function.validate_cfg().is_ok());
        assert_eq!(function.unreachable_blocks(), vec![1]);
        assert_eq!(function.successors(0), Vec::<usize>::new());
        assert_eq!(function.successors(1), vec![0]);
        assert_eq!(function.predecessors().get(&0), Some(&vec![1]));

        program.eliminate_unreachable();
        assert_eq!(program.functions[0].blocks.len(), 1);
        assert_eq!(program.functions[0].blocks[0].label, 0);
    }

    #[test]
    fn cfg_validation_reports_missing_targets() {
        let function = IrFunction {
            name: "main".to_owned(),
            params: Vec::new(),
            blocks: vec![BasicBlock {
                label: 0,
                instructions: Vec::new(),
                terminator: Terminator::Jump(9),
            }],
        };
        let error = function.validate_cfg().unwrap_err();
        assert!(error.contains("missing block 9"), "{error}");
    }

    #[test]
    fn lowered_control_flow_is_fully_reachable() {
        let source = "let total = 0\nlet i = 0\nwhile i < 3 {\n    if i == 1 {\n        total = total + 10\n    } else {\n        total = total + 1\n    }\n    i = i + 1\n}\nprint(total)\n";
        let ir = lower(source);
        for function in &ir.functions {
            assert!(function.validate_cfg().is_ok());
            assert!(function.unreachable_blocks().is_empty());
        }
    }

    #[test]
    fn lowering_is_explicit_about_the_supported_subset() {
        let supported = [
            "let x = 1\nprint(x)\n",
            "let x = 1 + 2 * 3\nx = x - 1\n",
            "if 1 < 2 {\n    print(1)\n} else {\n    print(0)\n}\n",
            "let i = 0\nwhile i < 3 {\n    i = i + 1\n}\n",
            "fn f(n: Int) -> Int {\n    if n <= 0 {\n        return 0\n    }\n    return f(n - 1)\n}\nprint(f(3))\n",
            "let p = true\nprint(!p)\n",
        ];
        for source in supported {
            let tokens = crate::lexer::lex(source).unwrap();
            let program = crate::parser::parse(&tokens).unwrap();
            crate::checker::check(&program).unwrap();
            assert!(IrProgram::lower(&program).is_ok(), "should lower: {source}");
        }
        let unsupported = [
            "struct P {\n    x: Int,\n}\nlet p = P { x: 1 }\n",
            "let a = [1, 2]\n",
            "let f = fn(x: Int) -> Int {\n    return x\n}\n",
            "enum C {\n    A,\n}\nmatch C.A {\n    A => print(1),\n}\n",
            "for i in 0..3 {\n    print(i)\n}\n",
            "import math\nprint(math.abs(-1))\n",
            "let s = \"text\"\n",
        ];
        for source in unsupported {
            let tokens = crate::lexer::lex(source).unwrap();
            let program = crate::parser::parse(&tokens).unwrap();
            // Valid TURCH (the checker may still reject stdlib calls because
            // module loading is not part of this pipeline); the IR must reject
            // them explicitly either way.
            let _ = crate::checker::check(&program);
            let error = IrProgram::lower(&program).expect_err("should be rejected explicitly");
            // Messages name the construct, not the whole AST.
            assert!(!error.contains("Span {"), "{error}");
            assert!(error.len() < 100, "{error}");
        }
    }

    #[test]
    fn unsupported_constructs_are_rejected() {
        let tokens = crate::lexer::lex("struct P { x: Int }\nlet p = P { x: 1 }\n").unwrap();
        let program = crate::parser::parse(&tokens).unwrap();
        let mut builder = Builder::new(0);
        let statement = match &program.items[1] {
            Item::Statement(statement) => statement,
            _ => panic!("expected a statement"),
        };
        assert!(builder.lower_statement(statement).is_err());
    }
}

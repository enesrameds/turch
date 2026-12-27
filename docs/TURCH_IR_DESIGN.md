# TURCH Intermediate Representation Design

Phase 16 of the 30-phase mission. Date: 2026-12-13.
Status: DESIGN plus a minimal prototype (`src/ir.rs`) for a small scalar
subset. The production pipeline (interpreter and VM) is unchanged.

## 1. Problem

The compiler currently goes straight from the checked AST to two consumers:

```text
lexer -> parser -> AST -> checker -> checked AST
                                      ├── interpreter (walks the AST)
                                      └── VM compiler (AST -> flat bytecode)
```

There is no shared middle layer. Optimizations and future backends (native,
WASM) would each have to re-analyze the AST. The VM's bytecode is already a
low-level linear IR, but it is produced directly from the AST with no
optimization pass and no control-flow structure.

## 2. Options evaluated

| Option | Pros | Cons |
| --- | --- | --- |
| A. Typed AST | No new layer, minimal work | No CFG, no optimization hooks, backends re-analyze |
| B. High-level IR (HIR) with structured control flow | Close to source, easy lowering | Still structured; needs a CFG pass later |
| C. CFG with basic blocks | Standard optimization unit, backend-friendly | More code: blocks, terminators, phi-less SSA later |
| D. SSA | Best for real optimization | Premature: needs dominance, phi nodes, verifier |

**Decision: C for the prototype, with a path to D.** A CFG of basic blocks is
the smallest structure that supports constant folding, dead-code elimination,
and future register allocation. It is built only for a subset, behind a
standalone module, so nothing in the current pipeline changes.

## 3. Minimal IR (implemented in `src/ir.rs`)

```text
IrProgram
  └── IrFunction { name, params: Vec<String>, blocks: Vec<BasicBlock> }

BasicBlock { label: usize, instructions: Vec<Instruction>, terminator: Terminator }

Instruction
  ConstInt(i64) | ConstBool(bool) | ConstString(String)
  Load(String) | Store(String)
  Add | Sub | Mul | Div | Rem | Negate | Not
  Eq | Ne | Lt | Le | Gt | Ge
  Print
  Pop

Terminator
  Jump(label) | Branch { condition_on_stack, then_label, else_label }
  Return | Halt
```

Values are stack-based inside a block (like the VM), so the IR is easy to
lower from the existing VM compiler later.

## 4. Lowering rules (prototype subset)

Supported: a top-level or named function whose statements are `let` of Int/Bool
literals or arithmetic, reassignment, `print`, `if`/`else`, and `while`.
Everything else (structures, collections, closures, `Result`, enums, match,
for-each, imports) is rejected with an explicit error, not mis-lowered.

- `if` and `while` open new basic blocks and end with `Branch` / `Jump`.
- Every block ends in exactly one terminator.
- The last block ends with `Return`.

## 5. Passes

Implemented in the prototype:

- **Constant folding.** Arithmetic and comparisons over two `ConstInt`/`ConstBool`
  operands are evaluated at compile time and replaced by a constant.
Planned, not implemented: trivial jump cleanup, dead-code elimination, copy
propagation, register allocation (when moving from the stack form to a register
form), and SSA construction with phi nodes.

## 6. Verification strategy

The prototype IR has a tiny evaluator (`IrProgram::run`). Tests lower small
programs, run them through the IR, and compare the output with the tree-walking
interpreter (`run_source`) on the same source. If the two disagree, the test
fails. This is a semantic check of the lowering, not just of the IR's shape.

## 7. Integration plan (not done)

1. Extend the lowering to the full scalar VM subset.
2. Replace the VM compiler's direct AST walk with IR lowering + a bytecode
   emission pass.
3. Add optimization passes with benchmark evidence.
4. Only then consider native/WASM backends from the same IR.

## 8. Non-goals

- No IR is used by `turch run` in this phase.
- No SSA, no dominator analysis, no register allocation.
- No claim that the IR supports the whole language: it supports a documented
  scalar subset.

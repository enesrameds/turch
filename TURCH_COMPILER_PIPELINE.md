# TURCH Compiler Pipeline

Phase 41 of the 100-phase mission. Date: 2026-12-13.
Status: the pipeline is already staged; this document records its contracts and
the modularity guarantee added in this phase.

## 1. Stages

```text
source text
   │
   ▼ lexer::lex(source) -> Result<Vec<Token>, Vec<Diagnostic>>      (E00xx)
   ▼ parser::parse(tokens) -> Result<Program, Vec<Diagnostic>>      (E01xx)
   ▼ module loader (lib::load_source): resolves imports, flattening  (E02xx)
   ▼ checker::check(program) -> Result<(), Vec<Diagnostic>>         (E02xx)
   ▼ interpreter::run(program) | vm::compile(program) + vm::run      (E03xx/E04xx)
```

- Each stage is a pure function of its input (the loader performs file I/O for
  imports).
- Errors are `Vec<Diagnostic>` with a stable code family, a span, and help.
- The compiler stops at the first failing stage: a lexical error preempts
  syntax errors, which preempt type errors.

## 2. Public API

| Function | Stage |
| --- | --- |
| `turch::lexer::lex` | lexing |
| `turch::parser::parse` | parsing |
| `turch::checker::check` | checking |
| `turch::compile` | lex + parse + load + check (no execution) |
| `turch::check_source` / `check_file` | compile without running |
| `turch::run_source` / `run_file` | compile + interpreter |
| `turch::compile_vm` / `run_vm_source` | compile + VM |
| `turch::package`, `turch::lsp`, `turch::repl`, `turch::lint`, `turch::ir` | independent tools built on the stages |

## 3. Modularity guarantee (new)

`tests/pipeline.rs` asserts that, for a corpus covering every major construct:

1. `compile(source)` returns exactly the AST (or the same diagnostic codes)
   produced by composing `lex` -> `parse` -> `check` manually.
2. Each stage reports its own error codes (`E0001`, `E0102`, `E0202`).
3. `compile` stops at the first failing stage.

This means the stages stay independently usable (as the LSP, REPL, linter, and
tests already rely on) and cannot silently diverge from the combined entry
point.

## 4. Known limits

- Error recovery exists only in the parser (`parse_recovering`), not in the
  checker (which already collects multiple diagnostics).
- The module loader is part of `lib.rs`, not a separate stage; it performs
  filesystem access and flattens module aliases.
- There is no IR stage in the production path (the IR prototype is standalone).
- The VM consumes the checked AST directly.

## 5. Verification

`cargo test --test pipeline`: 3 passed. Full suite: 588 passed.

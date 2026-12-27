# Contributing to TURCH

TURCH is an early, single-maintainer-scale codebase. Contribution processes
are intentionally lightweight, but correctness, test coverage, and honest
documentation are not optional.

## Project structure

```
turch/
├── Cargo.toml / Cargo.lock   crate definition (no third-party dependencies)
├── README.md, CHANGELOG.md, LICENSE, CONTRIBUTING.md
├── src/                      compiler: lexer, parser, checker, interpreter,
│                             bytecode VM, IR/native/WASM backends, CLI,
│                             LSP, REPL, debugger, package tooling, polyglot
├── tests/                    integration and regression suites
├── lab/                      separate test crate (path dependency on turch)
├── examples/                 complete runnable programs
├── benchmarks/               workloads and measurement scripts
├── polyglot/                 host-language example programs
├── research/                 public research notes (future directions)
├── docs/
│   ├── index.html            generated single-file documentation site
│   ├── guides/               Markdown guides
│   └── *.md                  language/compiler specification and design docs
├── website/                  documentation site sources and tests
└── target/                   Cargo build output (not committed)
```

## Development setup

- Rust 1.75 or newer. Nothing else is required to build or test TURCH.
- The crate has no third-party dependencies; building and testing work
  offline. Node.js is only needed to regenerate the documentation site.

```sh
cargo test   # confirm the baseline before changing anything
```

## Required commands

Run all four before declaring a change complete:

```sh
cargo fmt --check      # formatting must be clean
cargo check            # compiler must be warning-free
cargo test             # all unit and integration tests must pass
cargo build --release  # optimized binary
```

A failing test must be fixed or explained as a real blocker; it must never
be deleted or weakened to make the suite green.

## Testing rules

- Add a regression test for every bug fix.
- Tests should assert observable behavior and diagnostic codes, not private
  implementation details unless the detail is the contract.
- Every `website/snippets/*.turch` is executed by `tests/docs.rs` and its
  output compared with the matching `.out`; every `examples/*.turch` is
  executed with asserted output.
- Tests that need Node/Python/`tsc`/`gcc` skip with a message when the tool
  is absent; with `TURCH_REQUIRE_TOOLCHAINS` set they fail instead, so a
  missing toolchain in CI cannot silently drop a coverage layer.

## Documentation workflow

The published site is one self-contained file, `docs/index.html`, generated
from `website/` — never edit it by hand. After editing site content,
snippets, styles, or page metadata:

```sh
node website/build.mjs
node website/test-demo.mjs
node website/test-a11y.mjs
node website/test-examples.mjs
node website/test-guides.mjs
```

Specification and design documents live in `docs/*.md`; update them together
with the behavior they describe.

## Changing the language

A language change is complete only when:

1. The grammar and semantics are decided and written down before implementation.
2. Lexer, parser, AST, checker, and interpreter changes are consistent.
3. New diagnostics have stable codes, useful spans, and documented help text.
4. Positive, negative, and regression tests cover the change.
5. The language reference, tour, and changelog are updated.
6. Examples still execute and their asserted outputs are correct.
7. `cargo fmt --check`, `cargo check`, and `cargo test` pass.

## Code and diagnostic style

- Keep modules focused; do not grow `main.rs` into the compiler.
- Prefer explicit data structures over string-based parsing.
- Avoid `unsafe`. Do not panic for user-triggerable conditions; return a
  diagnostic.
- Every diagnostic should answer: what failed, where, and what to try next.
- Do not add a dependency for a small utility; justify any dependency in
  the change description. Offline-first is a project constraint.

## Honesty requirements

- Never describe a planned feature as implemented.
- Never hide failing tests or present fabricated benchmark numbers.
- Never claim memory management, backends, sandboxing, or platform support
  that does not exist. TURCH is not sandboxed and is not production-ready.
- When a feature is too large, ship a smaller coherent version and document
  the limitation.

## License

TURCH is released under the MIT License. By contributing, you agree that
your contribution may be distributed under the same license.

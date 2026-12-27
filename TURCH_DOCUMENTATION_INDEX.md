# TURCH Documentation Index

Phase 98 of the 100-phase mission. Date: 2026-12-15.
The single entry point for the documentation system: each topic points at
where it is actually documented.

## Learning path

| Step | Document |
| --- | --- |
| Getting started / installation | `README.md`; website page `getting-started.html` (built into `docs/index.html`) |
| Language tutorial | website `language-tour.html` |
| Syntax reference | `TURCH_LANGUAGE_SPECIFICATION.md`; website `language-reference.html` |
| Type system | `TURCH_TYPE_SYSTEM.md`; `TURCH_LANGUAGE_SPECIFICATION.md` sections 2-9 |
| Standard library | `TURCH_LANGUAGE_SPECIFICATION.md` section 12; website `language-reference.html#stdlib` |
| Modules | `TURCH_LANGUAGE_SPECIFICATION.md` section 11 |
| Error model | `TURCH_ERROR_MODEL.md` |
| Polyglot | `POLYGLOT_ARCHITECTURE.md`, `POLYGLOT_COMPATIBILITY_MATRIX.md`, `POLYGLOT_BRIDGE_PROTOCOL.md`, `POLYGLOT_REMAINING_LIMITATIONS.md` |
| Backends | `TURCH_BACKEND_MATRIX.md`, `TURCH_VM_COMPATIBILITY.md`, `TURCH_BYTECODE_SPECIFICATION.md`, `TURCH_ABI_DESIGN.md`, `TURCH_WASM_RESEARCH.md`, `TURCH_NATIVE_BACKEND_RESEARCH.md` |
| CLI | `turch help`; website `cli.html` |
| Package manager | `TURCH_PACKAGE_MANAGER_DESIGN.md` |
| Testing | website `cli.html`; `testing` module in the language reference |
| Examples | `examples/`, `examples/apps/`, `polyglot/examples/showcase/`, `polyglot/apps/` |
| Site build | `node website/build.mjs` produces one offline `docs/index.html` |

## Contributing and architecture

`TURCH_ARCHITECTURE_AUDIT.md`, `TURCH_COMPILER_PIPELINE.md`,
`TURCH_MEMORY_MODEL_SPECIFICATION.md`, `TURCH_SERIALIZATION_DESIGN.md`,
`TURCH_SECURITY_BOUNDARIES.md`, and the website `contributing.html` page.

## Troubleshooting

| Symptom | Cause and fix |
| --- | --- |
| `E0106` / `E0239` nesting limit | Very deep expressions/blocks/types. Split into smaller `let` bindings or helper functions. |
| `E0241` module not found | `import name` looks for `name.turch` next to the importing file. Check the name and location. |
| `while loading module ...` note on a syntax error | The error is in the imported module, not the importing file. Fix the named module. |
| `E0303` maximum call depth | Recursion deeper than 32 frames. Rewrite iteratively or reduce depth. |
| `E0400` from the VM | The construct is not supported by the experimental VM. Use `turch run` (the interpreter). |
| `E0336` host callback failed | The host function threw or returned an unsupported value. Check the message. |
| `E0337` host reference failed | Unknown or released reference, or a missing field on the host object. |
| `E0509` collision | A host declaration and a TURCH declaration share a name. Rename one. |
| `the TURCH bridge protocol is incompatible` | Rebuild `turch` so the generated module and the bridge match. |
| `could not run python` | Set `PYTHON` to a spawnable interpreter (the Windows Store alias is not). |
| `tsc` not found | TypeScript type checking is skipped; install `tsc` for type errors. |
| `gcc` not found | `turch native` and the C backend tests need a C compiler. |
| Stack overflow in a debug build | Deep recursion needs more stack than a 2 MiB test thread provides; the 32-frame limit assumes a reasonably sized host stack. |
| Unexpected output encoding on Windows | Set `PYTHONIOENCODING=utf-8` for Python hosts; the bridge itself is UTF-8. |

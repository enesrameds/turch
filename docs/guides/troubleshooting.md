# Troubleshooting

Diagnostics have stable codes, a source span, and usually a help line. This
guide lists the problems encountered most often, with verified fixes.

## Compiler errors

| Code | Meaning | Typical fix |
| --- | --- | --- |
| `E0101` | Expected something (expression, method signature) | Check the line named by the caret; a missing `}` or `)` often reports on a later line |
| `E0102` | Unexpected end of file | A block, match, or function body is not closed |
| `E0105` | Semicolon found | Remove `;` - TURCH separates statements by line breaks and braces |
| `E0201` | Undefined variable | Declare it with `let` before use |
| `E0202` | Type mismatch | Read expected vs found in the message; there are no implicit conversions |
| `E0203` | Undefined structure | Declare `struct Name { ... }` before constructing it (module structures are not visible to importers) |
| `E0204` | Wrong argument count | Check the function or standard-library signature |
| `E0207` | Duplicate import alias | Rename one import with `as` |
| `E0213` | Function may finish without returning | End every path with `return`; loops do not guarantee a return |
| `E0238` | `?` used outside a let/assignment/return value | Write `let value = call()?` |
| `E0240` | Circular import | Move shared declarations into a third module |
| `E0241` | Module not found | The file must be next to the importing file (and not shadowed by a stdlib name) |

## Runtime errors

| Code | Meaning | Typical fix |
| --- | --- | --- |
| `E0301` | Division by zero | Check the divisor first |
| `E0308` | Undefined variable at runtime | Often a module function calling another module's function; keep modules independent and call from the entry file |
| `E0315` | Runtime type error | Often a REPL snippet that was never type-checked; run the code through `turch check` in a file |
| `E0336` | Standard-library misuse | Wrong argument type/count, unknown stdlib function, or a bad index |
| `E0338` | Assertion failed | A `testing.assert*` condition was false |
| `E0400` | Unsupported by the bytecode VM | Re-run without `--vm`, or use the interpreter |

## Tool problems

**`turch fmt` refuses my file.**
`fmt` runs the full checker first. Fix type errors, or format before they were
introduced. It also rewrites CRLF to LF.

**`turch deps --check` says up to date after I added a dependency.**
`--check` only verifies entries already in the lock; it does not detect new or
removed manifest entries. Run `turch deps` to rewrite the lock.

**`turch add` failed but the dependency is in `turch.pkg`.**
`add` writes the manifest before refreshing the lock. If resolution fails (for
example the path does not exist), the manifest keeps the new line. Run
`turch remove <name>` or delete the line, then retry with a valid path.

**`turch.lock` cannot be shared between machines.**
The lock stores absolute paths (and hashes depend on path ordering). Re-run
`turch deps` on each machine; do not treat the lock as portable.

**My dependency cannot be imported.**
The package name must match the module name, and the module file must be
`<package>/<module>.turch` (for example `dependency helper = ../helper` plus
`helper/helper.turch`, then `import helper`). Run from inside the package that
declares the dependency so the compiler can find `turch.pkg` upward from the
source file.

**The REPL rejects `import`.**
Imports are not supported in a REPL session. Write a file and use
`turch run`.

**Pasting a function into the REPL fails.**
The REPL is line-based. Write the whole function on one line, or use a file.

**LSP reports a module missing, but the file exists.**
The server resolves imports from its own working directory, not the document's.
Start `turch lsp` from the project directory (a server fix is pending).

**`turch native` cannot find a compiler.**
It shells out to `gcc`. Install a C toolchain or use `turch run`.

**`turch polyglot run` fails.**
It needs Node.js for JavaScript/TypeScript hosts and Python for `.py` hosts.

## Open defects reported by the Lab (not fixed)

These are confirmed or suspected in `TURCH_LAB_50_PHASE_FINDINGS.md`; this
documentation pass did not change production code.

| ID | Severity | Effect |
| --- | --- | --- |
| `LAB50-002` | MEDIUM | FIXED (Lab wave 2): the debug CLI now reports `E0303` instead of overflowing the stack |
| `LAB50-003` | MEDIUM | FIXED (Lab wave 2): lock round-trip with spaces in dependency paths passes |
| `LAB50-004` | MEDIUM | FIXED (Lab wave 2): `turch.pkg` parsing strips a UTF-8 BOM |
| `LAB50-005` | MEDIUM | FIXED (Lab wave 2): `math.lcm(MIN, 1)` reports `E0302` |
| `LAB50-007` | MEDIUM | FIXED (Lab wave 2): package dependencies are importable |
| `LAB50-010` | LOW | FIXED (Lab wave 2): `Map[Int, ...]` keys iterate numerically |
| `LAB50-012` | LOW | FIXED (Lab wave 2): LSP caps `Content-Length` at 16 MiB |
| `LAB50-013` | LOW | FIXED (Lab wave 2): a non-`Bool` `test_*` function reports `E0300` |
| `LAB50-006` | MEDIUM | OPEN: root limitation documents still contradict the implementation (not owned by this mission) |
| `LAB50-008` | MEDIUM | DEFERRED: no CI / cross-platform matrix (repository-level, outside this mission's file ownership) |

`LAB50-014` (formatter normalizes CRLF to LF) is verified behavior and is
documented in the formatting guide.

## Getting more help

- `turch help`, `turch <command>` with no arguments.
- `docs/index.html` - language reference and diagnostic codes.
- `TURCH_OVERNIGHT_ECOSYSTEM_AUDIT.md` - known ecosystem weaknesses with
  evidence.
- `COMPILER_LIMITATIONS.md` - language and backend limits.

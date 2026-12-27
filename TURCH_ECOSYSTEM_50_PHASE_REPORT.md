# TURCH Ecosystem 50-Phase Report

Date: 2026-12-16
Mission: documentation, examples, onboarding, tutorials, and website content.
Ownership: `docs/**`, `examples/**`, `website/**` only.

## 1. Result at a glance

- **Fully completed:** 28 phases.
- **Partially completed:** 8 phases (documented below).
- **Blocked:** 0. Several phases are partial because the language reference
  sections were not individually re-edited, not because of another agent.
- **Production code changed:** none.
- **Tests or manifests changed:** none.
- **New examples:** 6 flat programs + a 3-file module program + an integrated
  multi-file project with 5 passing tests.
- **New guides:** 10 Markdown files in `docs/guides/`.
- **Website pages corrected:** 6 of 10.

## 2. Completed phases

Track A (documentation audit): phases 1-6, 9, 10.
Track B (language reference): phases 11, 18.
Track C (developer guides): phases 21-30.
Track D (examples): phases 31-40.
Track E (ecosystem quality): phases 41, 43-46, 48-50.

## 3. Partial phases and why

| Phase | Status | Reason |
| --- | --- | --- |
| 07 Syntax documentation review | PARTIAL | Types, operators, structures, and modules were reviewed; every grammar section was not re-read. |
| 08 Type-system documentation review | PARTIAL | The type table was checked against `src/types.rs` and `Option[T]` was added; the full type-rule prose was not re-audited. |
| 12-17 Variables, functions, control flow, collections, structs/enums, matching | PARTIAL | Behavior was verified through runnable examples and the green conformance suite; those reference sections were not individually edited. |
| 19 Generics and traits | PARTIAL | Verified with a runnable probe (generic `Box`, bounds, trait dispatch); reference not re-edited. |
| 20 Error handling | PARTIAL | `Result`, `?`, `match`, and the `error` module verified via an example; reference section not re-edited. |
| 42 Cross-links | PARTIAL | Added in the module, stdlib, and troubleshooting guides; not every guide links back. |
| 47 Advanced-user gaps | PARTIAL | Identified and recorded in section 8 instead of written as guides. |

## 4. Documentation and examples created

### New examples (all executed with the current compiler)

| File | Shows |
| --- | --- |
| `examples/enums.turch` | Payload enums, exhaustive match, guards |
| `examples/errors.turch` | `Result`, `?`, match, `error` context |
| `examples/closures.turch` | Returning closures, function parameters, `map_int`/`filter_int`/`fold_int` |
| `examples/stdlib.turch` | math, string, collections, path, json, testing, error |
| `examples/modules/` | `geometry.turch`, `report.turch`, `main.turch` - multi-file program |
| `examples/project/` | Manifest, data files, four source modules, a five-test suite, README |

### New guides (`docs/guides/`)

`index.md`, `project-structure.md`, `cli-usage.md`, `repl.md`, `testing.md`,
`formatting-and-linting.md`, `modules.md`, `standard-library.md`,
`troubleshooting.md`, `migration-and-compatibility.md`.

### Website pages updated (in place; no page added)

| Page | Change |
| --- | --- |
| `examples.html` | Six new verified example sections with exact output; honest note about which examples the integration suite runs |
| `cli.html` | Full command surface (run/check/build/test/fmt/polyglot/clean/doc/debug/native/backends/deps/repl/lint/lsp), corrected "commands that do not exist", corrected polyglot adapter status |
| `getting-started.html` | Removed stale "no REPL" claims; added an "Everyday workflow" section; corrected the limits list |
| `language-reference.html` | Modules section rewritten (imports are transitive; `E0242` claim removed; cross-module runtime limit); stdlib table rebuilt from the current surface; `Option[T]` row added |
| `home.html` | Package manager/LSP status now "Experimental" instead of "Planned" |
| `roadmap.html` | Row statuses and notes corrected |

`docs/index.html` was regenerated with `node website/build.mjs`.

## 5. Verification evidence

```text
node website/build.mjs     -> Pages: 10 · snippets used: 17/17 · examples: 13
node website/test-demo.mjs -> Browser demo: all checks passed
cargo test --test docs     -> 3 passed
turch run examples/*.turch -> all exit 0
turch run examples/modules/main.turch -> 25, 7, squared=25 manhattan=7
examples/project: turch run src/main.turch -> Ok(0)
examples/project: turch test src/expense_test.turch -> 5 passed, 0 failed
```

## 6. Unverified examples

- **None are presented as working without evidence.** The only unexecuted code
  shown in the website changes is the `report.turch`/`main.turch` excerpt in the
  Modules section, which is reproduced from the verified `examples/modules/`
  files; the full program was executed as a unit.
- The stdlib table lists the current static surface and the interpreter
  dispatch. One representative call per module was executed
  (`math`, `string`, `collections`, `path`, `json`, `testing`, `error`,
  `time`, `net`), but **every individual function was not executed**.
- The interactive `turch debug` flow was not exercised beyond its usage error.
- All validation was on Windows 11; Linux/macOS behavior is unverified.

## 7. Confirmed implementation/documentation mismatches

1. **Imports are transitive** (verified `a -> b -> c`, `c` usable in `a`), but
   the reference said they are not and that `E0242` rejects a module with
   imports.
2. **CLI reference listed 7 commands and denied `repl`, `clean`, `lsp`**, which
   exist (and omitted `lint`, `deps`, `doc`, `debug`, `native`, `backends`).
3. **Getting Started said there is no REPL and no package manager**; `repl`
   exists and `deps` resolves local packages.
4. **Home/roadmap said package manager and LSP were "Planned"**; both are
   experimental implementations.
5. **Cross-module calls inside a module**: the checker accepts, the runtime
   fails with `E0308 Undefined variable`.
6. **`collections.contains(Map, key)`**: checker accepts, runtime `E0336`.
7. **`string.keys` and `string.array_length`**: checker accepts, runtime
   `E0336 Unknown standard library function`.
8. **`io.write_file` returns `Ok(0)`** regardless of bytes written.
9. **`system.args()`** is typed `[String]` but always empty.
10. **`turch check --vm`** silently accepts and ignores `--vm`.
11. **Built-in `turch help`** lists 8 of the 16 entry points.
12. **`turch fmt` refuses type-invalid files** and rewrites CRLF to LF.
13. **BOM in diagnostics**: a leading BOM is shown in the snippet and shifts the
    caret (Core-owned lexer/diagnostics).
14. **`turch.lock`** stores absolute paths (Windows `\\?\` form) and
    `deps --check` does not detect added manifest dependencies.

Items 1-4 and 12 were corrected in the website content. Items 5-11, 13, 14 are
recorded in the troubleshooting guide or this report because they belong to
Core-owned implementation, not documentation.

## 8. Blocked phases

None. The following remain open opportunities rather than blockers:

- A project scaffolder (`turch new`) and workspace docs - the commands do not
  exist.
- Editor-extension documentation - no extension exists.
- A debugger guide - the interactive flow is unverified.
- A standard-library conformance page - the surface changes frequently.

## 9. Prioritized ecosystem roadmap

1. **Keep the reference true** (HIGH): re-verify phases 12-17, 19-20; make
   `tests/docs.rs` validate every runnable block, including README.
2. **Stabilize the stdlib surface** (HIGH): fix the checker/runtime drift
   (`collections.contains`, `string.keys`/`array_length`), add a conformance
   suite, then freeze the table.
3. **Make packages usable** (HIGH): import search paths so `turch deps` affects
   compilation; portable lock files.
4. **REPL imports and checking** (MEDIUM-HIGH): the interactive story is the
   weakest onboarding tool.
5. **LSP import root + completion + formatting** (MEDIUM-HIGH), then an editor
   extension.
6. **Tooling docs** (MEDIUM): LSP setup, debugger, workspace, `turch doc`.
7. **Examples growth** (MEDIUM): JSON/file-processing app and a polyglot demo
   when the adapters settle.
8. **CI for documentation** (MEDIUM): rebuild the site and run `tests/docs.rs`
   in every pipeline.

## 10. Files changed by this mission

- `website/content/{examples,cli,getting-started,language-reference,home,roadmap}.html`
- `docs/index.html` (regenerated), `docs/guides/*.md` (10 files)
- `examples/{enums,errors,closures,stdlib}.turch`
- `examples/modules/{geometry,report,main}.turch`
- `examples/project/{turch.pkg,README.md,data/expenses.jsonl,data/summary.txt}`
- `examples/project/src/{main,expense,money,expense_test}.turch`
- `TURCH_ECOSYSTEM_50_PHASE_PROGRESS.md`, `TURCH_ECOSYSTEM_50_PHASE_REPORT.md`

No file outside the mission's ownership was modified.

## 11. Addendum - cross-agent cycle (2026-12-16, after the first report)

Core's 100-phase mission has no pending phases, and its 50-phase hardening
mission reports a green 681-test baseline (686 after adding `src/pretty.rs`).
The Lab's 50-phase findings were reviewed.

Documentation corrections made after re-verifying the current binary:

- `system.args()` now returns the arguments passed after the source file
  (`[alpha, beta]` for `turch run app.turch alpha beta`, program name excluded).
  This was previously documented as always empty in seven places; all were
  corrected.
- The LSP now has `documentSymbol` and `completion` handlers (keywords plus
  document identifiers), though neither is advertised in the server
  capabilities. The tooling guide and CLI reference say so.

New in this cycle: `docs/guides/tooling-and-editors.md`, related-link sections
in every guide (all links checked), `examples/README.md`, and a table of open
Lab defects in the troubleshooting guide.

Open Lab defects relevant to this documentation (not fixed here):
`LAB50-002` debugger stack overflow, `LAB50-003` lock paths with spaces,
`LAB50-004` manifest BOM, `LAB50-005` `math.lcm` overflow, `LAB50-007`
package/import disconnect, `LAB50-010` lexicographic Int map iteration,
`LAB50-012` unbounded LSP body allocation (suspected), `LAB50-013` test runner
silently ignoring non-`Bool` `test_*` functions.

Stale root documents reported by the Lab (`COMPILER_LIMITATIONS.md`,
`TURCH_LANGUAGE_SPECIFICATION.md`, `TURCH_VM_COMPATIBILITY.md`) are outside
this mission's ownership; their owners should regenerate them.

### Language-reference corrections (second wave)

An independent read-only audit of the reference against the parser, checker,
and tests found and the mission corrected:

- assignment targets (fields and indexed elements are assignable);
- `for` over collections (array elements, uniform tuple elements, map keys),
  verified by running it;
- tuple indexing (`E0229` out of range, `E0230` non-literal), verified;
- enum payloads, `match` on structures/tuples/`Result`/`Option`, binding,
  structure and tuple patterns, and guards;
- generic structures (`struct Box[T]`);
- function signatures with generic parameters and forward-declared types;
- the limitations list (generics/traits and enum payloads were wrongly listed
  as missing; explicit type arguments at call sites are the real limit).

`examples/generics.turch` was added and run (`42`, `label(hi)`, `label(a)`,
`count(3)`); the site now embeds 14 examples.

## 12. Requests to Core (proposed, not yet filed in a shared document)

The shared `TURCH_CORE_INTEGRATION_REQUESTS.md` has no writer assignment for
this agent, so requests are recorded here as the protocol requires.

### ECO-CORE-001 - Doc comments on the first line of a BOM file are dropped

- **Originating agent:** Ecosystem.
- **Responsible agent:** Core.
- **File/component:** `src/docgen.rs::doc_for`.
- **Expected behavior:** a `///` comment on the first line of a UTF-8-BOM file
  documents the following declaration, as it does without a BOM.
- **Actual behavior:** the entry prints `_No documentation._`.
- **Cause (evidence):** `doc_for` trims each candidate line with `trim_start()`,
  which does not remove a UTF-8 BOM, so `strip_prefix("///")` fails for line 1.
  Verified:
  - BOM + first-line `/// Single line.` -> `_No documentation._`
  - no BOM + first-line `/// Single line.` -> `Single line.`
  - BOM + `///` on a later line -> shown.
- **Priority:** LOW (cosmetic; affects only BOM-prefixed files' first line).
- **Verification criteria:** `turch doc` on a BOM-prefixed file shows the first
  doc comment; a regression test covers BOM and non-BOM input.
- **Status:** OPEN (reported; production not modified by this agent).

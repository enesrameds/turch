# TURCH Polyglot Security Boundaries

Date: 2026-12-12
Audience: anyone running `.turch`, `.js`, `.ts`, or `.py` files through TURCH.

## 1. Core statement

**TURCH Polyglot is not a sandbox.** It does not isolate host code, TURCH
code, or the bridge. A host file executed by `polyglot run` is ordinary
JavaScript, TypeScript, or Python running with your permissions, plus TURCH
segments executed by the TURCH interpreter in a child process with the same
permissions.

No claim of thread safety, memory isolation, or capability restriction is made
anywhere in this project.

## 2. Trust model

| Input | Trusted? | Why |
| --- | --- | --- |
| Host program (JS/TS/PY) | Must be trusted | It is executed natively |
| TURCH blocks | Must be trusted | Executed by the TURCH interpreter |
| `TURCH_BIN` environment variable | Trusted configuration | Selects which binary runs the bridge |
| `PYTHON` environment variable | Trusted configuration | Selects which interpreter runs Python |
| Imported module names | Untrusted, constrained | Must be identifiers; no paths |
| Bridge JSON requests | Untrusted structure | Parsed with depth limits and error handling |
| Host values passed to TURCH | Untrusted data | Converted explicitly; null and functions rejected |

## 3. Attack surface review

### 3.1 Arbitrary host code execution
By design. `polyglot run` executes the host file. There is no policy layer.

### 3.2 Filesystem access
- TURCH's `io.read_file` / `io.write_file` reach any path the user can
  (documented in `SECURITY_REVIEW.md`).
- The polyglot CLI reads the input file and writes `<name>.polyglot.mjs`,
  `<name>.polyglot.mjs.map`, or `<name>.polyglot.py` next to it. Output paths
  are derived from the input path; no user-controlled path template exists.
- Generated artifacts are written with truncate-in-place, not atomic
  rename. A pre-existing file at the artifact path is overwritten. Residual
  risk: low (same user, same directory), noted for future hardening.

### 3.3 Process execution
- The JS/TS adapter starts `$TURCH_BIN bridge` through `execFileSync` with an
  argument array: no shell, no string interpolation.
- The Python adapter uses `subprocess.run([...])` with a list: no shell.
- The TURCH CLI uses `Command::new("node")` / `Command::new("python")` with
  separate arguments.
- No user value is ever concatenated into a command line.

### 3.4 Environment variables
- `TURCH_BIN` and `PYTHON` are read as configuration (see the trust model).
- TURCH programs cannot read the environment: `system.args` returns an empty
  array and there is no environment API. `system.platform` exposes only the OS
  name.

### 3.5 Path traversal
- `import ../evil` is rejected by the parser (`E0101`, module names are
  identifiers). Module resolution joins the identifier to the source
  directory.
- `io` paths are unrestricted by design; that is file access, not traversal
  within a sandbox.
- Polyglot artifact paths are derived from the input path only.

### 3.6 Input parsing
- JSON bridge input: nesting limited to 64 levels, malformed input answers
  with an error and the session continues (tested).
- Host source: the scanner is line-oriented and bounded; random input is
  fuzzed (`tests/polyglot_fuzz.rs`).
- Parser and checker nesting is limited to 32 levels.

### 3.7 Resource exhaustion
- No CPU, wall-clock, or memory limit exists. An infinite loop in TURCH or the
  host runs until killed. This is a known limitation, documented in
  `SECURITY_REVIEW.md` and `POLYGLOT_REMAINING_LIMITATIONS.md`.
- The bridge caps a single response at 64 MB (`maxBuffer`); larger values fail
  with an error rather than growing without bound.
- Value export is depth-limited, so cyclic TURCH values cannot overflow the
  stack.

### 3.8 Malformed bridge requests
`turch bridge` answers with `{"ok":false,"errors":[...]}` and continues. Tested
with invalid JSON, null host values, and missing fields.

### 3.9 Unexpected subprocess termination
If the bridge binary is missing, the adapter reports
`cannot start the TURCH bridge (...); set TURCH_BIN to the turch executable`
instead of a raw `ENOENT` stack (fixed in this audit, regression-tested). If
the bridge crashes, the host sees a non-zero `execFileSync` error; no recovery
is attempted.

### 3.10 Generated-code injection
All strings embedded in generated code are JSON-encoded (`json_string`), not
concatenated raw. TURCH source text and host identifiers are data, not code.
The generated `host[name] = value` uses a JSON literal for `name`.

## 4. What has been verified

- Random host-like input across all 16 presets never panics.
- Random JSON text never panics the parser.
- JSON values round-trip exactly (including unicode, escapes, and integral
  floats).
- A cyclic host value fails with a clear error instead of an unhandled crash.
- A missing bridge binary fails with a clear error.
- `import ../evil` is a parse error.
- No shell is used anywhere in the execution paths.

## 5. Residual risks (accepted, documented)

1. Untrusted code has full user permissions.
2. No execution limits; a hostile program can hang or exhaust memory.
3. `TURCH_BIN` / `PYTHON` can point at any executable; the user controls them.
4. Artifact files overwrite existing files at predictable paths.
5. The host-declaration collision scan is heuristic; a missed declaration can
   let a TURCH binding shadow a host one. The generated assignment is still
   deterministic, and no memory-unsafe behavior results.
6. Reference cycles in TURCH values leak.
7. Node/Python versions may change runtime behavior; tests pin what this
   machine verified.

## 6. Guidance

- Run only code you trust, exactly as you would for a shell script.
- If you need isolation, use an OS container, a restricted user, or a VM.
  TURCH provides none.
- Keep `TURCH_BIN` and `PYTHON` pointing at binaries you control.

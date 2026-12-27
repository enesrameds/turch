# TURCH Interpreter/VM Parity

Phase 02 of the integration marathon. Date: 2026-12-13.
Status: differential harness implemented (`tests/parity.rs`), one confirmed
discrepancy fixed, one documented.

## 1. Harness

`tests/parity.rs` runs a 29-program corpus through both engines and classifies:

| Outcome | Meaning |
| --- | --- |
| identical | Interpreter and VM both succeed with byte-identical output |
| explicit rejection | VM fails only with `E0400` (documented unsupported) |
| both failed | Both reject the program; codes compared after normalizing the known `E0302`/`E0401` overflow split |
| divergence | Everything else - fails the test |

The harness asserts zero divergences and that it actually compared at least
10 programs and rejected at least one construct (so it can never pass vacuously).

## 2. Corpus coverage

Primitives (Int/Float/String/Bool), arithmetic and checked errors, float
arithmetic, division by zero, integer overflow, boolean logic and
short-circuiting, variables, scope shadowing, functions, recursion, generic
functions, casts, `while`, range `for`, break/continue, structs, arrays, maps,
tuples, collection iteration, enums with `match`, payload matching with guards,
`Result`/`?` propagation, standard-library access, and trait dispatch.

## 3. Results

| Class | Count |
| --- | ---: |
| Identical output | 16 |
| Explicit `E0400` rejection | 11 |
| Both failed | 1 |
| Divergences | 0 (after the fix below) |

Rejected constructs match `TURCH_VM_COMPATIBILITY.md`: structures, arrays,
maps, tuples, iteration, enums/`match`, `Result`, stdlib imports, traits,
closures, and nested-scope shadowing.

## 4. Discrepancy found and fixed

**VM division by zero reported `E0401` instead of `E0301`.** The interpreter
reports `E0301`. The VM now emits `E0301` with the message "Division by zero"
(`Op::Divide`/`Op::Remainder` integer and float paths). Regression: the
`division_by_zero` corpus case fails the parity test if the codes diverge again.

## 5. Documented remaining difference

Integer overflow: interpreter `E0302`, VM `E0401` (internal VM failure). The
harness normalizes this pair and `TURCH_ERROR_MODEL.md` records it. It was not
changed in this phase because the VM's overflow diagnostics are also used by
its internal checks, and aligning them is a separate, test-visible change.

## 6. Verification

`cargo test --test parity`: pass. Full suite: 388 passed, 0 failed.

# TURCH Lab - Live Core QA Checkpoint

Resumable checkpoint for continuous Core-driven quality assurance.
Ownership: this file, Lab reports, and `lab/**` only.

## Cycle 1 - 2026-12-16

### Core checkpoint read

`TURCH_CORE_50_PHASE_PROGRESS.md` (updated 02:17) records, most recently:

- trait default method bodies;
- inherent impls and associated functions (`impl S { fn new(...) -> S }`);
- trait objects `dyn Trait` with dynamic dispatch in bindings, arguments, and
  arrays; documented gap: `dyn` as a structure field type;
- fixes for Lab findings LAB50-001, 002, 005, 007, 009 (mitigated), 010, 011,
  012, 013; LAB50-008 deferred to Ecosystem.

### Independent verification

| Claim | Method | Result |
| --- | --- | --- |
| Full suite | `cargo test --all-targets --no-fail-fast` | **707 passed, 0 failed, 0 ignored** |
| VM loop divergence fixed | same TURCH program in both engines | interpreter `0,1`; VM `0,1` - **FIXED** |
| Debug recursion fixed | debug CLI on unbounded recursion | `E0303` - **FIXED** |
| `math.lcm` overflow fixed | `lcm(MIN, 1)` | `E0302` - **FIXED** |
| Int map order fixed | `Map[10, 2, -1]` iteration | `-1, 2, 10` - **FIXED** |
| Help completeness | all 16 entry points | none missing - **FIXED** |
| Non-Bool test diagnostic | `fn test_bad() -> Int` | `E0300` - **FIXED** |
| Package import path | temp package + `deps` + `run` | prints `42` - **FIXED** |
| LSP message cap | source + existing test | 16 MiB cap and oversized-header test - **FIXED** |
| Formatter wired to printer | temp files | messy source canonicalized and idempotent; comments/parse errors leave the file untouched; string braces preserved; module-aware format still runs - **VERIFIED** |
| Stdlib signature/dispatch static cross-check | source text extraction | only `string.keys` and `string.array_length` are signature-only (other differences are checker special cases) - **OPEN (W2-001)** |
| `check --vm` | CLI probe | still silently ignored - **OPEN (W2-003)** |
| Lockfile spaces | source inspection | still whitespace-delimited - **OPEN** |
| Manifest BOM | source inspection | still not stripped - **OPEN** |
| Limitation docs | `COMPILER_LIMITATIONS.md` | still says no generics/REPL/etc. - **OPEN** |

### New feature validation

`lab/tests/core_live_traits.rs` (8 tests: 7 pass, 1 ignored):

- default trait method calling an overridden method;
- inherent associated function, zero-argument constructor, and method;
- trait associated function through `Type.member()` (primitive return type);
- `dyn Trait` dispatch through an array, a `for` loop, and a function
  parameter;
- non-implementing type rejected (`E0202`);
- `dyn` as a struct field now dispatches on the runtime type (Core implemented
  the previously documented gap);
- associated function called through an instance is currently allowed
  (receiver ignored) - recorded as a LOW/SUSPECTED design inconsistency;
- **IGNORED regression:** a trait signature naming a same-file structure now
  fails with `E0219 Unknown type` after the traits-before-structures ordering
  change.

## Cycle 2 - 2026-12-16 (package versioning and trait ordering)

### New confirmed defects

**HIGH - trait signatures cannot name a same-file structure.**

```turch
struct S { n: Int }
trait T { fn make() -> S }
impl T for S { fn make() -> S { return S { n: 1 } } }
print(S.make().n)
```

Observed: `E0219: Unknown type 'S'` at the trait signature. The same happens for
a struct-typed method parameter. Structures used as ordinary fields still work.
This is a regression risk from collecting traits before structures so that
`dyn Trait` fields can resolve. Owner: Core. Evidence: ignored lab test
`core_live_traits.rs::trait_signature_can_name_a_same_file_struct`.

**MEDIUM - a failed `turch add` leaves a half-written manifest.**

- Reproduction: a helper package at version `1.4.2`, then
  `turch add helper helper ^2.0`.
- Observed: exit 1 with a constraint error, but `turch.pkg` still gains
  `dependency helper = helper ^2.0` and no lock refresh happens.
- Expected: the manifest is unchanged when the command fails.
- Impact: a failed command leaves an unresolvable project state.
- Owner: Core (package CLI).
- Evidence: ignored lab test
  `cli_regressions.rs::failed_add_does_not_modify_the_manifest`.

**LOW - a quoted path plus a version constraint is parsed incorrectly.**

`dependency helper = "my dependency" ^1.0` becomes path `"my` and constraint
`dependency" ^1.0`. This extends the path-space issue. Evidence: ignored lab test
`package_versioning.rs::quoted_path_with_constraint_round_trips`.

### Package versioning primitives - independently verified

`lab/tests/package_versioning.rs`: 5 pass, 1 ignored.

- `^`, `~`, `>=`, `>`, `=`, bare and `v`-prefixed versions satisfy the
  documented rules; malformed constraints error.
- `select_version` chooses the highest satisfying candidate and returns `None`
  for conflicting constraints.
- Manifest path + constraint parsing works for a plain path.
- `add_dependency` then `remove_dependency` restores the exact original text;
  duplicate add and missing remove are errors.
- Resolution accepts a matching declared version and rejects a conflicting
  constraint.
- **IGNORED:** a quoted path containing a space plus a version constraint is
  split incorrectly (`"my dependency" ^1.0` -> path `"my`, constraint
  `dependency" ^1.0`). This extends the open path-space issue.

### Package CLI status

- `turch add <name> <path> [constraint]` and `turch remove <name>` were exercised
  end to end: add wrote the manifest and lock (`helper 1.4.2`), `import helper`
  then ran (`42`), and remove deleted the declaration and refreshed the lock.
- The registry, download cache, and a real solver over a registry remain absent;
  Core assigns them to Ecosystem. Core's `select_version` primitive is the
  solver-ready part and passed independent tests.
- The failure rollback is not atomic (MEDIUM finding above).

### Checkpoint state

- Production: **707 passed, 0 failed, 0 ignored**.
- Lab: **61 passed, 0 failed, 9 ignored** (open regressions: 2 package path/BOM,
  2 CLI package/`check --vm`, 2 stdlib contract, 1 trait-ordering, 1
  quoted-path constraint, 1 failed-`add` rollback).
- Open confirmed issues: trait-ordering `E0219`, lockfile paths with spaces,
  manifest BOM, quoted path + constraint parsing, `check --vm`, missing
  `string.keys`/`array_length` dispatch, `deps --check` added-dependency blind
  spot, stale limitation docs, no CI, runtime-test skip visibility
  (mitigated).
- Next Core work to watch: the trait collection-order fix, registry/CLI package
  work, and any new trait/`dyn` changes.
- Next Lab work if Core is idle: re-test the trait-ordering fix when it lands,
  re-run package edge probes, and defer performance re-measurement until Core
  is not building.

# TURCH Consolidation Checkpoint

Date: 2026-12-28 (baseline re-verified)
Authority: TURCH CORE (single engineering authority; the former Core,
Ecosystem and Lab missions are unified).

## Verified baseline

| Check | Result |
| --- | --- |
| `cargo test --all-targets` | **788 passed, 0 failed** (re-verified 2026-12-28 after slot-locals) |
| `cargo test --manifest-path lab/Cargo.toml` | **66 passed, 0 failed** (5 ignored) |
| `cargo fmt` | clean (run this session) |
| Version | `0.2.0-beta` in `Cargo.toml`/`LANGUAGE_VERSION`, **published 2026-12-28** (tag `v0.2.0-beta`); previous release `0.1.0-beta` (2026-11-30) |
| CI | `.github/workflows/ci.yml` (Windows+Ubuntu, host toolchains, lab); **green on all jobs** — master run 52183390549 and tag `v0.2.0-beta` run 52183414265 success (2026-12-28); repo `github.com/enesrameds/turch`, release `releases/tag/v0.2.0-beta` |
| Git | `master` with no commits yet; everything untracked; no other branches or worktrees |

## Repository state

- One working tree: `C:\Users\User\Desktop\Projects\turch`.
- No unintegrated branch or worktree exists - all three former agents worked in
  the same tree, so their work is already present.
- The separate `lab/` crate (path dependency on `turch`) is preserved.
- 85 root documents record the history (audits, phase progress, specifications).

## Preservation

Nothing was deleted. Historical multi-agent documents remain for
traceability; `TURCH_MULTI_AGENT_INTEGRATION.md` now carries a "CONSOLIDATED"
note stating that ownership restrictions are historical.

## Authoritative status

The current development state is documented in:
- `TURCH_LANGUAGE_SPECIFICATION.md` - language semantics
- `TURCH_BACKEND_MATRIX.md` - backend capabilities
- `COMPILER_LIMITATIONS.md` - known limits
- `TURCH_CORE_50_PHASE_PROGRESS.md` and `TURCH_100_PHASE_PROGRESS.md` - phase records
- `CHANGELOG.md` - changes

## Roadmap (from the master directive) and current position

| Stage | State |
| --- | --- |
| 1 Consolidation and baseline | DONE (this checkpoint) |
| 2 Language correctness | Largely done; open items: deferred constructor unification (Ok/Err/Some inference), associated-type resolution in impl signatures |
| 3 Runtime reliability | Largely done; open: cycle collection (leaks), VM memory model |
| 4 Compiler and backend maturity | In progress; slot-based VM locals DONE 2026-12-28; open: IR as the production path |
| 5 Ecosystem maturity | In progress; open: network registry protocol (local index+cache implemented), comment-position-perfect formatting (comments are preserved, position may canonicalize) |
| 6 Real-world validation | Started (`polyglot/apps`, `examples/project`) |
| 7 Release readiness | 0.2.0-beta published 2026-12-28 with green remote CI; ongoing per-release process |

## Next actions

1. ~~Deferred constructor unification~~ - DONE (2026-12-23): `Ok`/`Err`/`Some`/`None`
   in argument position unify after the other arguments; mismatched payloads are
   `E0202`. Tests: `tests/generics.rs`.
2. ~~Associated-type resolution inside impl method signatures~~ - DONE:
   `tests/traits.rs::associated_types_resolve_in_impl_signatures`.
3. ~~Slot-based VM locals~~ - **DONE 2026-12-28** (finding `F-576c2fa218`
   resolved): `Op::Load(usize)`/`Store(usize)`, `Chunk.locals` slot count,
   `Vec<Value>` frames (params in slots `0..argc`), validator rejects
   out-of-range slots (`local_slot_out_of_range_is_rejected`), globals map
   removed. Benchmarks (release, median of 7, two consecutive runs):
   `loop_1m` interpreter 258.1 ms vs VM 102.1 ms (was 357.9);
   `calls_100k` 98.4 vs 68.6 (was 112.9); `fib_25` 148.9 vs 141.8 (was 212.7).
   VM now beats the interpreter on all measured workloads; interpreter
   remains the semantic reference and default engine. Suite: 788 passed.
4. ~~Comment-preserving formatter~~ - DONE with caveat: comments preserved by
   the canonical printer; expression-internal comments may move to block end.
5. ~~Establish CI~~ - DONE 2026-12-28: repo pushed (user-authorized),
   remote CI green on all jobs for both `master` and tag `v0.2.0-beta`;
   release published at `releases/tag/v0.2.0-beta`. CI exposed and fixed:
   native `.exe`/`.out` test paths, missing `tsc` on Windows runners,
   `--strict false` for tsc on generated prelude, atomic native artifact
   writes (parallel-build race on shared `turch_runtime.c`), CRLF-safe
   README example test + `.gitattributes` LF pinning.
6. Positional `--vm` flag regression (`vm_flag_is_positional`) - DONE
   2026-12-28 (test corrected to `check --vm <file>`; after-file `--vm` stays a
   program argument). Full suite then 787 passed, lab 66 passed.
7. ~~Website 0.2 content pass~~ - DONE 2026-12-28: content updated to the
   `0.2.0-beta` prepared tree (`0.1.0-beta` kept only as last-published
   history), WASM/native marked experimental, `docs/index.html` regenerated
   via `node website/build.mjs` (10 pages, 465.9 KiB); website tests
   a11y/demo/examples(16)/guides(50 links) all pass.

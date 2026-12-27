# TURCH 100-Phase Decisions

Architectural decisions for the 100-phase mission, newest first.
Each entry: decision, alternatives, rationale, evidence.

## D-001 - The interpreter remains the semantic reference

- Decision: new language features are implemented in the interpreter first;
  the VM either implements them or rejects them with `E0400`.
- Alternatives: VM-first (would slow down language work and break programs),
  or a mandatory shared IR (not mature).
- Rationale: the interpreter is complete; the VM is experimental and
  documented as a subset (`TURCH_VM_COMPATIBILITY.md`).
- Evidence: the interpreter/VM parity harness (`tests/parity.rs`) treats an
  `E0400` rejection as explicit and everything else as a divergence.

## D-002 - No release is created by this mission

- Decision: version stays `0.1.0-beta`; all work goes under Unreleased.
- Rationale: the mission says not to bump the published version; a release is
  a separate, deliberate decision (`RELEASE_HISTORY_AUDIT.md` recommends
  `0.2.0-beta` when prepared).

## D-003 - No new third-party Rust dependencies without written justification

- Decision: keep the zero-dependency posture of the crate.
- Rationale: offline-first, lightweight, and supply-chain safety.
- Alternatives: a TOML parser, a regex engine, a JSON crate - each rejected
  so far because small hand-written implementations cover the needs.

## D-004 - Research-only phases are marked RESEARCH, not DONE

- Decision: a phase that produces a design document without an implementation
  is `RESEARCH`; a phase with a tested subset is `PARTIAL`.
- Rationale: the mission forbids marking a phase DONE from documentation.

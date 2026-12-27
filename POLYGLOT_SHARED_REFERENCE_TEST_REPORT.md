# TURCH Shared Reference Test Report

Date: 2026-12-12
Machine: Windows 11, Intel i5-13400F, rustc/cargo 1.100.0, Node v22.23.5,
Python 3.12.10

All tests below ran with real host runtimes. Copy semantics and all earlier
tests remain intact.

## 1. Summary

`cargo test`: **232 passed, 0 failed, 0 ignored** (229 before this phase plus 3
reference integration tests).

| Command | Result |
| --- | --- |
| `cargo fmt --check` | clean |
| `cargo check` | clean, no warnings |
| `cargo test` | 232 passed |
| `cargo test --test polyglot` | 80 passed |
| `cargo build --release` | succeeded |

## 2. Prototype tests (`tests/polyglot.rs`)

### JavaScript: `js_shared_references_preserve_identity_and_mutation`

Program (executed by Node):

```javascript
const user = { name: "Enes", age: 17, address: { city: "Istanbul" }, tags: ["a", "b"] };
const userRef = turchRef(user);

// @turch
let name = userRef.name
userRef.age = 18
let city = userRef.address.city
userRef.address.city = "Ankara"
userRef.tags[0] = "z"
let first = userRef.tags[0]
let same = userRef.address == userRef.address
let exported = userRef
// @endturch
```

Actual output:

```text
host sees: 18 Ankara z
turch saw: Enes Istanbul z identity: true
export identity: true
```

This demonstrates: host object into TURCH, property reads, property writes
visible in the host, nested object identity, array element writes, repeated
reads giving the same handle, and the handle exported back as the original
object (`===`).

### Python: `py_shared_references_preserve_identity_and_mutation`

Same program in Python with `turch_ref`, `user["..."]`, and `is`. Actual
output:

```text
host sees: 18 Ankara z
turch saw: Enes Istanbul z identity: True
export identity: True
```

### Invalid reference: `js_unknown_reference_is_reported`

A fabricated `{__ref: 999}` handle produces the explicit host error
`unknown reference 999` (asserted through the caught `E0337` message).

## 3. Manual probes

```text
100 reference property reads: 64 ms
100 local copy reads:           8 ms
```

One bridge round trip per remote access is the cost of real identity and
mutation. This is why references stay opt-in.

## 4. What is not tested

- Explicit release (`ref_release`) is not implemented.
- Concurrent access from multiple host threads.
- Method calls with a bound `this`.
- Rust/C adapters (research only).
- Long-running programs that accumulate handles (registry growth is bounded by
  distinct objects but never released before exit).

## 5. Regression

The complete pre-existing suite (229 tests, including callbacks, persistent
bridge, one-shot fallback, TypeScript and Python execution) still passes. No
existing test was changed or removed.

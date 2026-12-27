# TURCH Serialization Architecture

Phase 78 of the 100-phase mission. Date: 2026-12-15.
Status: DESIGN plus one implemented improvement (`Json::render_pretty` and
`json.stringify_pretty`).

## 1. Current serialization paths

```text
TURCH value ──► value_to_json (interpreter.rs) ──┬──► bridge response "bindings"
                                                └──► json.stringify / stringify_pretty
host JSON  ──► json_to_value (interpreter.rs)  ──►  TURCH value (bridge "host")
```

`value_to_json` is the single source of truth for the TURCH -> JSON mapping and
`json_to_value` for the reverse. Both are depth-limited (64) so cycles and very
deep values become explicit errors instead of stack overflows.

| TURCH | JSON |
| --- | --- |
| Int | integer (exact i64) |
| Float | number (`.0` kept for integral values) |
| Bool | boolean |
| String | string |
| Void | null |
| Array / Tuple | array |
| Map | object (keys rendered as strings) |
| Struct | object (fields sorted by name) |
| Enum | `{enum, variant, payload}` |
| Result | `{ok, value}` / `{ok, error}` |
| Option | `{option, value}` / `{option: false}` |
| Host function / closure | not serializable (reported in `unconvertible`) |
| Host reference | `{__ref, label}` |

## 2. Extensibility options considered

| Option | Idea | Verdict |
| --- | --- | --- |
| A. `Serialize` trait with static dispatch | `json.stringify` would need a generic parameter; stdlib has no generics | Not expressible today |
| B. User helper functions | The author writes `to_json(point) -> String` | Works, no language support needed |
| C. Convention hook | `json.stringify` looks up a `Struct.to_json` method at runtime and calls it | Implementable, but it is implicit magic and would disagree with bridge export (which cannot call back into the interpreter) |
| D. Dedicated `Encoder` value | A struct with methods accumulating JSON | Needs closures/methods on generic structs; future work |
| E. Typed JSON module (current) | Explicit `parse_*` / `get` / `at` functions | Implemented; keeps static typing |

**Decision:** keep A/E as the architecture, document B as the user pattern,
and reject C for now because two serialization paths (stdlib vs bridge) would
then disagree. Revisit D once generic methods exist.

## 3. Implemented improvement

`Json::render_pretty()` (two-space indentation) and the stdlib function
`json.stringify_pretty(value) -> String`. It is:
- deterministic (structure fields are sorted before conversion),
- valid JSON (tested by re-parsing with `json.is_valid`),
- falls back to the compact form for scalars and empty containers.

## 4. Guarantees

1. Bridge export and `json.stringify` use the same conversion, so they never disagree.
2. Numbers keep i64 precision; floats always keep a decimal point.
3. Non-serializable values are reported by name with a reason, never dropped silently.
4. Depth is limited; cycles are detected as "nested too deeply".

## 5. Remaining work

- Custom per-type serialization (needs generic methods or trait objects).
- Deserialization into user-defined structures (needs a dynamic value type or codec generation).
- A binary serialization format.
- Pretty printing in the bridge protocol (not needed: the host parses JSON).

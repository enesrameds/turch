# TURCH Polyglot Compatibility Matrix

Status: what actually works in the current build, verified by `tests/polyglot.rs`.
Legend: **IMPLEMENTED** (tested), **PARTIAL** (works with documented limits),
**PLANNED** (designed, not built), **UNSUPPORTED** (out of scope).

## 1. Host languages

The scanner is implemented for 16 preset names. A preset only means the file
can be scanned with the right comment syntax; it does not mean the host language
is integrated.

| Preset (aliases) | Comment wrapper | Scan | Check TURCH | Host execution |
| --- | --- | --- | --- | --- |
| `javascript` (`js`, `ts`, `tsx`, ...) | `//` | IMPLEMENTED | IMPLEMENTED | IMPLEMENTED (limited, see section 6) |
| `python` (`py`) | `#` | IMPLEMENTED | IMPLEMENTED | IMPLEMENTED (limited, see section 6) |
| `rust` (`rs`) | `//` | IMPLEMENTED | IMPLEMENTED | PLANNED |
| `c` (`cpp`, `h`, ...) | `//` | IMPLEMENTED | IMPLEMENTED | PLANNED |
| `html` (`xml`, `svg`) | `<!-- -->` | IMPLEMENTED | IMPLEMENTED | PLANNED |
| `css` | `/* */` | IMPLEMENTED | IMPLEMENTED | PLANNED |
| `sql` | `--` | IMPLEMENTED | IMPLEMENTED | PLANNED |
| `shell` (`sh`, `bash`) | `#` | IMPLEMENTED | IMPLEMENTED | PLANNED |
| `ruby`, `lua`, `haskell`, `yaml`, `markdown`, `ini`, `powershell` | per preset | IMPLEMENTED | IMPLEMENTED | PLANNED |
| `plain` (`txt`) | bare directive | IMPLEMENTED | IMPLEMENTED | PLANNED |

JavaScript has a working adapter (`polyglot build/run`), including TypeScript
(`.ts`/`.mts` are type-checked with `tsc` and executed by Node type stripping).
Python has a working adapter (`polyglot build/run`). Rust and C have no adapter
yet; their design research is in `research/polyglot-rust-and-c.md`. A scanned
file is not an integrated file, and this project does not claim otherwise.

## 2. Block syntax

| Feature | Status | Notes |
| --- | --- | --- |
| `@turch` / `@endturch` markers | IMPLEMENTED | Configurable in `MarkerConfig` |
| Optional trailing `{` on the opening marker | IMPLEMENTED | Compatibility with earlier drafts |
| Multiple blocks per file | IMPLEMENTED | One shared TURCH top-level scope |
| Empty blocks | IMPLEMENTED | |
| Unicode source | IMPLEMENTED | Columns counted in characters |
| UTF-8 BOM | IMPLEMENTED | Ignored on the first line, offsets preserved |
| CRLF and LF | IMPLEMENTED | |
| Braces and multiline expressions in blocks | IMPLEMENTED | Content copied verbatim |
| Marker-like text in host strings | PARTIAL | JS template strings, Python triple quotes, single-line quotes |
| Marker-like text in unrelated comments | IMPLEMENTED | Only a line whose first text is the directive counts |
| Nested blocks | UNSUPPORTED | `E0503` |
| Missing closing marker | UNSUPPORTED | `E0501` |
| Closing marker without opening | UNSUPPORTED | `E0502` |
| Configurable marker text | IMPLEMENTED | Via `MarkerConfig` in the library; CLI exposes presets only |

## 3. Host imports and exports

| Feature | Status | Notes |
| --- | --- | --- |
| `@import name: Int/Float/String/Bool` | IMPLEMENTED (IR + check) | `host.name` in TURCH; real values not passed |
| `@import` composite types | UNSUPPORTED | `E0507` |
| `@export name`, `@export name as hostName` | IMPLEMENTED (IR + check) | Validated as TURCH bindings |
| Duplicate import/export names | UNSUPPORTED | `E0506` |
| Actual value transfer | IMPLEMENTED for JavaScript | JSON values through `turch bridge`; no shared object identity |

## 4. Mixed syntax

| Feature | Status |
| --- | --- |
| TURCH statements and host statements interleaved inside one block | IMPLEMENTED (`--mixed`) |
| Host values usable inside TURCH expressions | PLANNED (needs the bridge) |
| TURCH declarations visible after the block | IMPLEMENTED for JavaScript (`var` bindings) |
| Automatic TURCH/host classification | IMPLEMENTED (deterministic rule set, `E0508` when ambiguous) |
| Explicit `@host` / `@turch-code` disambiguation | IMPLEMENTED |

Current behavior: without `--mixed`, everything inside a block is TURCH. With
`--mixed`, statements are classified by the documented rule set; host segments
are excluded from the TURCH check and preserved for a future adapter. The host
program is not executed.

## 5. CLI

| Command | Status |
| --- | --- |
| `turch polyglot scan <file>` | IMPLEMENTED |
| `turch polyglot check <file>` | IMPLEMENTED |
| `turch polyglot extract <file> [--map]` | IMPLEMENTED |
| `turch polyglot languages` | IMPLEMENTED |
| `turch polyglot build <file>` | IMPLEMENTED |
| `turch polyglot run <file>` | IMPLEMENTED |
| `--lang <name>` override | IMPLEMENTED |
| `--bridge persistent` (default) | IMPLEMENTED: one bridge process per program |
| `--bridge oneshot` | IMPLEMENTED: one bridge process per segment (fallback) |
| Existing commands (`run`, `check`, `build`, `test`, `fmt`) | UNCHANGED |

## 6. Value conversion (JavaScript adapter)

Values cross as JSON through `turch bridge`; they are copies, not references.
The adapter is implemented; the table states exactly what converts.

| TURCH | JavaScript | Direction | Status and rule |
| --- | --- | --- | --- |
| `Int` | `number` | both | IMPLEMENTED. The bridge keeps `i64` exact; JavaScript numbers above 2^53 lose precision on the host side, so the adapter does not claim exactness there |
| `Float` | `number` | both | IMPLEMENTED |
| `Bool` | `boolean` | both | IMPLEMENTED |
| `String` | `string` | both | IMPLEMENTED, UTF-8 |
| `Void` | `null` | TURCH -> host | IMPLEMENTED |
| `[T]` | `Array` | both | IMPLEMENTED, element-wise copy; arrays are index-only in TURCH |
| `(A, B)` | `Array` | TURCH -> host | EXPORT ONLY; host arrays import as `[T]`, never as a tuple |
| `Map[K, V]` | object | TURCH -> host | IMPLEMENTED with keys rendered as strings; host objects import as structures, not maps |
| `S` (struct) | plain object | both | IMPLEMENTED field-wise; nominal type name is not preserved |
| `Result[T, E]` | `{ ok, value }` / `{ ok, error }` | TURCH -> host | IMPLEMENTED; host values cannot construct a `Result` |
| `fn(..)` | function | both | PARTIAL: TURCH functions become host wrappers. Host functions cannot be passed into TURCH yet (explicit error) |
| `null` / `undefined` | `null` | host -> TURCH | UNSUPPORTED: TURCH has no null type; the bridge reports an error |
| Host object | struct `HostObject` | host -> TURCH | IMPLEMENTED: fields are accessible with `obj.field` |

### Mutability and identity

There is no shared mutability. A host object passed to TURCH is serialized; a
TURCH mutation of it is **not** visible in JavaScript afterwards, and vice
versa. Only the final value of every TURCH binding is written back to the host
by name. Cyclic host values are rejected by `JSON.stringify`; cyclic TURCH
values are rejected by the export depth limit (`E0400`).

## 7. Scope rules

| Situation | Rule |
| --- | --- |
| Multiple blocks | Share one TURCH top-level scope |
| Host variables named inside TURCH | JavaScript adapter: any in-scope host identifier; other adapters: `@import` |
| TURCH names exported to host | JavaScript adapter: every top-level TURCH binding; `@export` remains for `check` |
| Duplicate TURCH declaration across blocks | Last declaration wins in the bridge; the strict checker reports a duplicate |
| Shadowing inside a block | Normal TURCH block scoping |
| Never overwrite an existing host variable | A host declaration with a TURCH name is rejected with `E0509` before any code runs |

## 8. Lexical limitations (honest list)

- Heredocs in shell/Ruby are not modeled; a marker line inside one could be
  misdetected.
- Rust and C++ raw strings are not modeled.
- JavaScript regex literals containing `//` or quotes can confuse the scanner on
  the same line; they do not persist state across lines.
- Nested block comments (`/* /* */ */`) are not supported by the scanner; the
  first `*/` ends the comment.
- The HTML preset treats `<!--` as a comment opener everywhere outside quotes.
- Marker lines must contain nothing but the directive (plus an optional `{`).

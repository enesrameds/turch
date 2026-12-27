# Standard-library navigation

Import a module to use it: `import string`, then `string.trim(...)`.
The list below is the verified surface (interpreter dispatch and checker
signatures) at the time of writing.

| Module | Purpose | Verified functions |
| --- | --- | --- |
| `math` | Integer and float math | `abs`, `sqrt`, `sqrt_float`, `min`, `max`, `pow`, `clamp`, `sign`, `gcd`, `lcm`, `floor`, `ceil`, `round` |
| `string` | Text | `length`, `upper`, `lower`, `contains`, `trim`, `starts_with`, `ends_with`, `replace`, `split`, `index_of`, `chars`, `char_at`, `reverse`, `repeat`, `parse_int` |
| `collections` | Collections and higher-order helpers | `len`, `contains`, `reverse`, `map_int`, `filter_int`, `fold_int`, `sum`, `sort_int`, `index_of_int`, `join` |
| `io` | Files | `read_file`, `write_file` |
| `time` | Clock and duration | `now`, `sleep`, `elapsed_millis`, `format_duration` |
| `system` | Host information | `platform`, `args` |
| `path` | Path strings | `join`, `file_name`, `parent`, `extension`, `exists` |
| `testing` | Assertions | `assert`, `assert_eq`, `assert_eq_str` |
| `json` | JSON text | `stringify`, `stringify_pretty`, `is_valid`, `get`, `at`, `keys`, `array_length`, `parse_int`, `parse_float`, `parse_bool`, `parse_string` |
| `error` | Error context values | `context`, `message`, `cause`, `render` |
| `net` | URL helpers (no sockets) | `parse_url`, `format_url` |

## Choosing a module

- Reading or writing a file: `io`.
- Splitting JSON text into fields: `json.get` then `json.parse_int` /
  `json.parse_string` / ...
- Transforming arrays of integers: `collections.map_int`, `filter_int`,
  `fold_int`, `sum`, `sort_int`.
- Combining strings: `string.replace`, `string.split`, `collections.join`.
- Measuring time: `time.now` for a timestamp, `time.elapsed_millis(start)`
  for a duration, `time.format_duration`.
- URL parsing: `net.parse_url` returns a `Result` of
  `(scheme, host, port, path)`.

## Error styles

The standard library mixes two styles; check each function:

- **`Result` values** (catchable): `io.read_file`, `io.write_file`,
  `string.parse_int`, `json.get`, `json.at`, `json.keys`, `json.array_length`,
  `json.parse_*`, `net.parse_url`.
- **Runtime diagnostics** (abort the program): wrong argument types,
  `math.sqrt(-1)`, `string.char_at` out of range, `string.repeat` with a
  negative or huge count, a missing `path.file_name`.

## Known quirks (verified)

- `system.args()` returns the arguments passed after the source file
  (`turch run app.turch one two` gives `["one", "two"]`); the program name is
  not included. There is no option-parsing helper.
- `io.write_file` returns `Ok(0)` even when it wrote bytes.
- `collections.contains(map, key)` passes the checker but fails at runtime
  with `E0336`.
- `string.keys` and `string.array_length` are accepted by the checker but are
  not implemented at runtime (`E0336`). Use the `json` module instead.
- `json.get`/`json.at` return the *rendered JSON text* of a value, not a typed
  value: a JSON string keeps its quotes, so pass it to `json.parse_string`.
- `math.sqrt(Int)` returns the integer floor; use `math.sqrt_float` for a
  `Float`.
- `net.parse_url` accepts some malformed input (for example a host containing
  a space), and `format_url` always writes the port (`http://host:80/`), so the
  pair is not round-trip identical. Valid inputs parse correctly and default the
  port from the scheme.
- Empty-string arguments follow Rust semantics: `string.split(s, "")` returns
  the characters with empty first and last parts (`[, a, b, c, ]` for "abc"),
  `string.replace(s, "", "-")` inserts between characters (`-a-b-c-`),
  `string.index_of(s, "")` is 0, and `string.contains(s, "")` is true.

## Verified examples

- `examples/stdlib.turch` - a call path through math, string, collections,
  path, json, testing, and error.
- `examples/json-report.turch` - JSON key listing, typed extraction, array
  length, and pretty printing.
- `examples/wordcount.turch` - `system.args()`, file I/O, and string counting.

## Related

- [Language reference](../index.html) - open `docs/index.html` and search for
  "Standard library".
- [Testing](testing.md), [Formatting and linting](formatting-and-linting.md),
  [Troubleshooting](troubleshooting.md).

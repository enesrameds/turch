# TURCH Bridge Protocol (v1)

Status: IMPLEMENTED. Applies to `turch bridge` and to the generated host
clients in the JavaScript and Python adapters.

## 1. Transport

- One process, two byte streams: requests on **stdin**, responses on
  **stdout**, diagnostics on **stderr**.
- Line-delimited JSON: one request object per line, one response object per
  line.
- UTF-8, `\n`-terminated (CRLF is tolerated by the parser's trailing
  whitespace rule).
- Requests and responses are strictly ordered: the Nth response line answers
  the Nth non-empty request line.
- stdout carries nothing but responses. TURCH `print` output is captured and
  returned inside the response (`output` field); it is never written directly
  to stdout.
- Blank lines are ignored.

## 2. Requests

### 2.0 Hello / capability negotiation

```json
{"id": 0, "hello": true}
```

Responds with the protocol version and capabilities (optional; clients may skip it):

```json
{"id": 0, "ok": true, "protocol": 1, "capabilities": ["callbacks", "references", "shutdown"]}
```

### 2.1 Execute TURCH code

```json
{"id": 1, "code": "let x = 10\nprint(x)", "host": {"name": "Enes"}}
```

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | any JSON | no | Echoed in the response; defaults to `null` |
| `code` | string | yes* | TURCH statements to execute in the session |
| `host` | object | no | Host values to bind before execution |

*`code` or `call` is required.

### 2.2 Call a TURCH function

```json
{"id": 2, "call": "double", "args": [21], "host": {}}
```

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `call` | string | yes* | Function name declared earlier in the session |
| `args` | array | no | Positional arguments (default empty) |

### 2.3 Shutdown

```json
{"id": 3, "shutdown": true}
```

The bridge answers `{"id":3,"ok":true,"shutdown":true}` and exits with code 0.
End-of-file on stdin has the same effect without a response.

### 2.4 Nested callback exchange

When TURCH calls a host function during a request, the bridge emits a nested
request and waits for a nested response before finishing the original one:

```json
// bridge -> host
{"type": "callback", "token": 1, "callback": 7, "args": [21]}
// host -> bridge
{"token": 1, "ok": true, "value": 42}
// or
{"token": 1, "ok": false, "error": "host message"}
```

The token must match the pending invocation. `ok:false` becomes a TURCH
`E0336`. Nested messages are only valid while the bridge is executing a
request; a stray callback response is not accepted as a new request. This
exchange requires the persistent client; one-shot mode has no way to answer it.

## 3. Responses

### 3.1 Success

```json
{"id": 1, "ok": true, "output": "10\n", "bindings": {"x": 10}, "unconvertible": []}
```

| Field | Meaning |
| --- | --- |
| `output` | Captured TURCH `print` output for this request |
| `bindings` | Convertible top-level TURCH bindings (all of them, not a delta) |
| `unconvertible` | `[{"name": ..., "reason": ...}]` for bindings that cannot be JSON |
| `value` | Only for `call`: the converted return value |

### 3.2 Failure

```json
{"id": 1, "ok": false, "errors": [{"code": "E0308", "message": "...", "line": 1, "column": 11}]}
```

| Field | Meaning |
| --- | --- |
| `code` | TURCH diagnostic code (`E03xx`, `E0400`, ...) |
| `message` | Human-readable message |
| `line`, `column` | Position inside the `code` string, when known |
| `help` | Optional suggestion |

A failed request does **not** terminate the process and does not corrupt the
session: the next valid request is executed normally. A malformed JSON line
gets a failure response with `"id": null`.

## 4. Session semantics

- One process = one session. Variables and functions persist across requests
  in that process and are lost when it exits.
- A new process starts with an empty session. Independent host programs use
  independent processes, so they never share variables or functions.
- `host` values are declared into the session's top-level scope before the
  code runs. A later `let` of the same name replaces the value.
- `bindings` are copies. Mutating a returned object does not affect the
  session.

## 5. Error and lifecycle rules

| Situation | Behavior |
| --- | --- |
| Malformed JSON | Failure response, `id: null`, session continues |
| Missing `code` and `call` | Failure response, session continues |
| `host` value cannot convert (null, function) | Failure response, session continues |
| TURCH runtime error | Failure response, session continues |
| `args` not an array | Failure response, session continues |
| Unknown `call` name | Failure response (`E0307`), session continues |
| stdin closed | Process exits 0 |
| Bridge killed | Host client sees a broken pipe / missing response and raises a clear error |
| Response larger than the client buffer | Host client raises an explicit size error |

## 6. Versioning

The protocol has no version field yet. It is experimental and may change with
the language version; both ends are shipped in the same binary, so they always
match. The stable parts are the field names above; additive fields are allowed
and clients must ignore unknown fields (the current clients do).

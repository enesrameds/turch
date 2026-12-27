# TURCH Host Callback Architecture

Status: IMPLEMENTED for JavaScript, TypeScript, and Python through the
persistent bridge. Host callbacks are **not** available in one-shot mode.
Compatibility: `POLYGLOT_CALLBACK_COMPATIBILITY.md`. Evidence:
`POLYGLOT_CALLBACK_TEST_REPORT.md`.

## 1. Principle

A callback is supported only when the original host function actually executes
and its result returns to TURCH. No callback is ever simulated from a
serialized description: if the host cannot be reached, the TURCH program gets
an error, never a fake return value.

## 2. Representation

- A host function is registered in the host process and gets a numeric id,
  scoped to that host program's registry.
- To TURCH it is a `HostFunction` value (`src/interpreter.rs`) carrying the id
  and a display name. It is callable like any other TURCH value.
- Host values sent to the bridge use `{"__callback": <id>, "name": "<name>"}`.
  The bridge converts that object into a `HostFunction` value.
- Callback ids never cross program boundaries: each host program has its own
  registry and its own bridge process.

## 3. Invocation protocol

The bridge protocol is extended with a nested exchange
(`POLYGLOT_BRIDGE_PROTOCOL.md` §2.4):

```text
host -> bridge:  {"id":1,"code":"let a = cb(21)","host":{"cb":{"__callback":7,"name":"cb"}}}
bridge -> host:  {"type":"callback","token":1,"callback":7,"args":[21]}
host -> bridge:  {"token":1,"ok":true,"value":42}
bridge -> host:  {"id":1,"ok":true,"output":"","bindings":{"a":42},...}
```

- The bridge writes the callback request to stdout and blocks reading one
  response line from stdin. The TURCH session is not re-entered; it is suspended
  until the host answers.
- The token increments per invocation and must be echoed; a mismatched token is
  an error.
- Arguments are converted TURCH values (JSON subset). A value that cannot cross
  (for example a TURCH closure) fails the callback with `E0336` instead of being
  dropped.
- The host response `{"ok":false,"error":...}` becomes a TURCH diagnostic
  `E0336` with the original TURCH call span (`Host callback failed: ...`).

## 4. Host-side registries

### JavaScript / TypeScript

- `__callbacks: Map<number, Function>` and `__callbackIds: Map<Function, number>`.
- The same function object reuses its id across segments, so the registry is
  bounded by the number of distinct host functions, not by the number of
  blocks.
- Async functions are rejected at registration (`Async host callback ... is not
  supported`); a promise is never awaited.

### Python

- `__turch_callbacks: dict[int, callable]` keyed by the callable object, with
  the same deduplication.
- `inspect.iscoroutinefunction` is rejected at registration.

## 5. Reentrancy

TURCH → host callback → TURCH is **rejected**: the bridge client uses one
request/response buffer and one pending operation, so a nested TURCH call from
inside a callback would corrupt the exchange. The client detects it and raises
`reentrant TURCH call from a host callback is not supported`, which surfaces in
TURCH as `E0336`.

Nested callbacks in the other order (TURCH → callback → the callback calls
another host function) are plain host code and work normally. A callback that
calls the *same* host function again is also plain host recursion.

## 6. Lifetime and cleanup

- Registries live in the host process and die with it. Nothing is retained
  after the owning program exits, and no state is written to disk.
- The bridge process ends when the host program exits (pipe EOF) or on the
  `shutdown` request; no callback can outlive it.
- A failed callback does not remove the registration; the function remains
  callable until the program ends.
- Registry growth is bounded by distinct function objects (see §4).

## 7. Errors

| Situation | Result |
| --- | --- |
| Host exception | `E0336` with the host message, original TURCH span |
| Unknown callback id | `E0336: unknown callback <id>` |
| Async callback | Rejected at registration |
| Unsupported argument value | `E0336` before the request is sent |
| Unsupported return value | `E0336: Host callback returned an unsupported value` |
| Host returns null | `E0336: TURCH has no null value` |
| Reentrant TURCH call | `E0336: reentrant TURCH call ... not supported` |
| Bridge terminated during callback | `E0336: The host terminated while a callback was pending` |
| Token mismatch | `E0336: ... does not match the pending token` |

## 8. What is not implemented

- Async callbacks (promises/coroutines) in either direction.
- Callback values returned from TURCH back to the host.
- Callbacks in one-shot mode.
- Concurrent invocation from multiple host threads (the bridge is
  single-threaded).
- Passing host objects with methods as TURCH callables (only function values
  are registered).

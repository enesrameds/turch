# TURCH Persistent Bridge

Status: IMPLEMENTED for the JavaScript/TypeScript and Python adapters.
Fallback: `--bridge oneshot` keeps the previous process-per-segment design.
Protocol: `POLYGLOT_BRIDGE_PROTOCOL.md`. Measurements:
`POLYGLOT_BRIDGE_PERFORMANCE.md`.

## 1. Problem

Every TURCH segment used to start a new `turch bridge` process. Process
startup is about 24 ms on the audit machine, so a file with 50 segments paid
more than a second of pure startup, and repeated TURCH function calls paid it
per call.

## 2. Design

One bridge process per host program execution, not per segment.

```text
Host program (Node or Python)
  └── bridge client (one per program)
        └── turch bridge process (one session)
              └── persistent TURCH Session (variables + functions)
```

- The bridge process is a normal `turch bridge` reading JSON lines
  (`POLYGLOT_BRIDGE_PROTOCOL.md`).
- The client keeps the process alive for the whole host program and sends one
  request per TURCH segment or TURCH function call.
- TURCH state lives in the bridge session, so the adapter no longer has to
  re-inject every binding on every request (the one-shot mode still does).
- Independent programs are independent OS processes: no shared state is
  possible between them.
- On host exit the pipe closes, the bridge reads end-of-file and exits with
  code 0. Python additionally registers an `atexit` handler that closes stdin
  and waits up to five seconds.

## 3. JavaScript client

Node has no synchronous pipe API, so the client uses a worker thread:

- The main thread owns two `SharedArrayBuffer`s (16 MiB request, 64 MiB
  response) and a control `Int32Array`.
- A worker module (`<name>.polyglot.bridge.mjs`, generated next to the main
  module) owns the bridge child process and performs the asynchronous pipe I/O.
- For each request the main thread writes the bytes, calls
  `worker.postMessage`, and blocks in `Atomics.wait` (allowed on Node's main
  thread, verified). The worker writes the response into the shared buffer and
  calls `Atomics.notify`.
- A 30-second wait timeout turns a hung bridge into an error instead of a hang.
- The worker and the child are `unref`ed so they never keep the host alive.

Failure handling:

- If the bridge binary cannot be started, the worker turns the child `error`
  event into a bridge-shaped failure response, which the adapter reports as
  `cannot start the TURCH bridge (...)` with the host line.
- If the bridge dies mid-request, the pending response never arrives and the
  timeout reports `the TURCH bridge did not respond`.

## 4. Python client

`subprocess.Popen([bin, "bridge"], stdin=PIPE, stdout=PIPE, text=True)` is kept
in a module global. Each request writes one JSON line, flushes, and reads one
response line. `BrokenPipeError`, `OSError`, or an empty read raise
`RuntimeError("the TURCH bridge terminated unexpectedly")`.

## 5. Isolation

| Concern | Guarantee |
| --- | --- |
| Two separate `polyglot run` invocations | Independent processes and sessions; verified by a test that the second program cannot see the first one's variable |
| Two blocks in one program | Intentionally share one session (the documented scope rule) |
| Failed request followed by a valid one | The session survives; verified |
| Host program crashes | Bridge sees EOF and exits; no session is reused |
| Worker threads | One worker per program; no cross-program sharing |

## 6. Fallback

`turch polyglot run|build file --bridge oneshot` generates the previous design:
one `execFileSync` / `subprocess.run` per segment, with full state re-injection.
It remains tested (`oneshot_bridge_fallback_still_works`) and is useful when the
worker-based client is unavailable or when debugging generated code.

## 7. Limitations

- The bridge is synchronous from the host's point of view: the host blocks
  while TURCH runs.
- The JavaScript client requires `SharedArrayBuffer`, `Atomics.wait` on the main
  thread, and worker threads. Node 22 supports all three; other runtimes are
  not tested.
- A request or response larger than the shared buffers (16 MiB / 64 MiB) is an
  explicit error.
- TypeScript mode still type-checks with `tsc` before running; the persistent
  client works identically because the generated module is the same shape.
- The bridge session is not thread-safe: one host thread drives it at a time.
  The generated code is single-threaded; a host that calls TURCH from several
  threads at once is not supported.
- No protocol version negotiation yet.

# TURCH Networking Design

Phase 79 of the 100-phase mission. Date: 2026-12-15.
Status: RESEARCH plus a validated pure subset (`net.parse_url`,
`net.format_url`). No sockets are exposed.

## 1. Principles

1. **No ambient capabilities.** Networking must be explicit in the program and
   in the host's permissions.
2. **Errors are values.** Every operation returns `Result`; nothing panics.
3. **Offline by default.** Tests must not depend on the internet.
4. **No new dependencies.** `std::net` would cover TCP/UDP if sockets are added.
5. **Honest scope.** A design is not an implementation.

## 2. Blockers for real sockets

| Requirement | Current state |
| --- | --- |
| Byte buffers | TURCH has no `Bytes` type; strings are UTF-8. A `[Int]` byte-array convention or a new type is needed first. |
| Timeouts and cancellation | Synchronous bridge/runtime, no cancellation channel. |
| Concurrency | No threads or async in the language. |
| Validation | Integration tests would need loopback servers; the mission is offline-first (loopback is possible, external network is not). |
| Security | Exposing sockets changes the trust model (documented in `TURCH_SECURITY_BOUNDARIES.md`). |

## 3. Proposed API (design only)

```turch
// Addresses (pure)
net.parse_url(text: String) -> Result[Url, String]      // implemented as a tuple
net.format_url(scheme: String, host: String, port: Int, path: String) -> String

// Sockets (not implemented)
net.tcp_connect(host: String, port: Int) -> Result[TcpStream, String]
net.tcp_send(stream: TcpStream, bytes: [Int]) -> Result[Int, String]
net.tcp_receive(stream: TcpStream, max: Int) -> Result[[Int], String]
net.tcp_close(stream: TcpStream) -> Void
```

A `TcpStream` would be an opaque host resource (like a host reference) with an
explicit close, following the resource-lifetime rules in
`TURCH_MEMORY_MODEL_SPECIFICATION.md`.

## 4. Implemented and validated

`net.parse_url(text) -> Result[(String, String, Int, String), String]` returns
`(scheme, host, port, path)`:

- `https://example.com:8443/api/x` -> `(https, example.com, 8443, /api/x)`
- `http://example.com/` -> default port 80 (`https` defaults to 443)
- `no scheme`, `https://:443/`, `https://example.com:99999/`,
  `https://example.com:abc/` -> `Err(...)` with a specific message

`net.format_url(scheme, host, port, path) -> String` renders the tuple form.

These are pure functions: no network access, fully testable offline
(`tests/stdlib.rs`).

## 5. Roadmap

1. Decide the byte-buffer representation.
2. Add opaque resource handles with deterministic close.
3. Implement blocking TCP with timeouts as `Result` values.
4. Add loopback-only integration tests.
5. Only then consider HTTP and TLS (TLS would need a dependency - a deliberate
   decision under the zero-dependency rule).

## 6. Non-claims

TURCH has no networking today. `net` only parses and formats URLs.

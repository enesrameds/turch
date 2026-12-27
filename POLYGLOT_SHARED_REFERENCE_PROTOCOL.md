# TURCH Shared Reference Protocol

Status: implemented in the persistent bridge prototype (v1, experimental).
This extends `POLYGLOT_BRIDGE_PROTOCOL.md`.

## 1. Representation

A host reference travels as a JSON object:

```json
{"__ref": 1, "label": "object"}
```

- `__ref` is a non-negative integer id.
- `label` is optional display text.
- The TURCH side converts it to a `HostRef` value; the host side keeps the
  actual object in a registry keyed by id.

## 2. Registration

Host-side helper, exposed in the generated program:

- JavaScript/TypeScript: `turchRef(value)`
- Python: `turch_ref(value)`

Registration is idempotent per object: the same object always gets the same
id (a `Map` in JS, an `id()`-keyed dict in Python). Ids start at 1 and are
monotonic within one program.

## 3. Operations

TURCH field/index access sends one nested request:

```json
{"type": "ref_get", "token": 3, "ref": 1, "key": {"field": "age"}}
{"type": "ref_set", "token": 4, "ref": 1, "key": {"index": 0}, "value": 42}
```

Host reply:

```json
{"token": 3, "ok": true, "value": 18}
{"token": 4, "ok": true, "value": 42}
{"token": 5, "ok": false, "error": "unknown reference 9"}
```

- `key` is `{"field": "<name>"}` or `{"index": <int>}`.
- The token echoes the request; a mismatch is an error.
- `ok:false` becomes a TURCH `E0337` diagnostic.
- Values in `value` use the normal bridge conversion; objects/arrays are
  returned as new handles.

## 4. Ownership and lifetime

- The host process owns the referenced objects.
- The registry keeps them alive (no release before program exit).
- Release is implicit: the registry dies with the host process. There is no
  `ref_release` message yet (planned).
- Session shutdown: bridge EOF ends the session; handles become unusable.
- Ids are scoped to one program's registry. A handle from another program
  cannot resolve, because registries are per process.

## 5. Errors

| Situation | Result |
| --- | --- |
| Unknown id | `E0337: Host reference operation failed: unknown reference N` |
| Property missing | Host-dependent: JS `undefined` becomes an error; Python raises `KeyError` -> `E0337` |
| Host exception during get/set | `E0337` with the host message |
| Unsupported value written | `E0337` before the request is sent |
| Bridge terminated | `E0337: The host terminated while a reference operation was pending` |
| Token mismatch | `E0337: ... does not match the pending token` |
| Reference in one-shot mode | `E0337: Host references are not available in this session` |

## 6. Isolation

Each host program has its own registry and its own bridge process. Ids are
meaningless outside the program that created them. There is no persistence to
disk.

## 7. Nested and circular references

Reading a property that is an object registers it and returns a handle; a
cycle (`a.parent = a`) is therefore representable as repeated handles with the
same id and does not recurse. Nothing is serialized eagerly, so circular
structures are not an error (unlike the copy mode).

## 8. Versioning

Experimental, no version field. The message shapes above are the stable part
of the prototype; additional fields must be ignored by clients.

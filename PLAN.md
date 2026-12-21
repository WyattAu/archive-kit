# PLAN: archive-kit ledger

| ID | Milestone | Status | Evidence |
|---|---|---|---|
| A0 | Envelope + writer + reader + Layout (hand-written) | **doing** | v0.1 slice; golden vectors and malformed corpus in tests/archive.rs |
| A1 | Derive macro (`#[derive(Archive)]` via archive-macros) | done | structs with named fields; `#[archive(schema=..., kind=...)]`; default schema is module_path::Type.v1; Field codecs for u8/u16/u32/u64/i64/bool/String/Vec<u8>; 5 derive tests (roundtrip, defaults, mismatch, invalid UTF-8, explicit attrs) |
| A2 | Zero-copy view (aligned fast path, bounded copy fallback) | done | `MessageView` over zerocopy scalars for 8-aligned payloads; `access_message` returns `MessageAccess::{View, Owned}` (unaligned buffers copy); 3 tests (aligned view, unaligned fallback, truncation) |
| A3 | Schema evolution rules | done | trailing `Option<T>` fields are additive: `None` encodes as zero bytes (old payloads byte-identical, old readers accept them); `Some` is tag 1 + payload and old readers reject it. 4 tests |
| A4 | wasm + WASI CI legs | todo | pure logic: expected clean |
| A2b | Generic zero-copy view (GAT + derive-generated view types) | done | `ArchiveView` trait with `type View<'a>`; derive generates `TypeView<'a>` with per-field accessors (borrowed `&str`/`&[u8]`, scalar copies) plus a `payload()`; opaque fields (e.g. `Option`) validated via their `Field` impl; `read_view` checks the envelope. Tests: borrowed-string pointer stays inside the archive, opaque-field validation |
| A5 | Migration of one rkyv consumer (actor-kit zero-copy) | done | actor-kit PR #16 merged: same public API over archive-kit (aliases kept), 8 zero-copy tests, dependency from crates.io 0.1.0 |
| A6 | Publish gates | **doing** | archive-kit and archive-macros 0.1.0 published; consumer suite pins it |

## Design decisions

- Versioned envelope by construction (estate.data discipline).
- Validation is mandatory; unchecked access must be explicit.
- Little-endian on the wire.
- `unsafe` forbidden in the core; zero-copy fast paths use `zerocopy`
  when A2 lands.

## Resume block

Next action: A2 (zero-copy aligned fast path with a bounded copy fallback), then A5 (migrate actor-kit's zero-copy path as the consumer proof).

# PLAN: archive-kit ledger

| ID | Milestone | Status | Evidence |
|---|---|---|---|
| A0 | Envelope + writer + reader + Layout (hand-written) | **doing** | v0.1 slice; golden vectors and malformed corpus in tests/archive.rs |
| A1 | Derive macro (`#[derive(Archive)]` via archive-macros) | done | structs with named fields; `#[archive(schema=..., kind=...)]`; default schema is module_path::Type.v1; Field codecs for u8/u16/u32/u64/i64/bool/String/Vec<u8>; 5 derive tests (roundtrip, defaults, mismatch, invalid UTF-8, explicit attrs) |
| A2 | Zero-copy view (aligned fast path, bounded copy fallback) | todo | `from_aligned` / `from_unaligned` |
| A3 | Schema evolution rules (add optional fields without a version bump) | todo | needs A1 |
| A4 | wasm + WASI CI legs | todo | pure logic: expected clean |
| A5 | Migration of one rkyv consumer (actor-kit zero-copy) | todo | the consumer proof |
| A6 | Publish gates | todo | after A5 |

## Design decisions

- Versioned envelope by construction (estate.data discipline).
- Validation is mandatory; unchecked access must be explicit.
- Little-endian on the wire.
- `unsafe` forbidden in the core; zero-copy fast paths use `zerocopy`
  when A2 lands.

## Resume block

Next action: A2 (zero-copy aligned fast path with a bounded copy fallback), then A5 (migrate actor-kit's zero-copy path as the consumer proof).

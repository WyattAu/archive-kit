# PLAN: archive-kit ledger

| ID | Milestone | Status | Evidence |
|---|---|---|---|
| A0 | Envelope + writer + reader + Layout (hand-written) | **doing** | v0.1 slice; golden vectors and malformed corpus in tests/archive.rs |
| A1 | Derive macro (`#[derive(Archive)]` via archive-macros) | todo | structs first, enums later |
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

Next action: read the v0.1 test result, fix, push, then A1 (derive macro).

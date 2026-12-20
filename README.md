# archive-kit

The estate's zero-copy archive format: versioned envelope, mandatory
validation, portable endianness.

Where it departs from `rkyv` (the estate's current archive engine, used in
actor-kit, api-types, aether-core and more):

| Concern | rkyv default | archive-kit |
|---|---|---|
| Format stability | archives are version-fragile | 32-byte envelope with format version + schema hash + kind, checked before any payload byte is interpreted |
| Validation | optional (`bytecheck` feature); unchecked access is easy | mandatory: reads go through a bounds-checked view; the escape hatch would be explicitly named |
| Endianness | native | normalized to little-endian on write |
| Alignment | zero-copy requires alignment | aligned buffers get zero-copy; unaligned ones decode through a bounded copy (planned) |

Not a goal: rkyv API parity. This is the estate's format, shaped by the
estate.data versioning discipline.

## Status (v0.1)

- Envelope: magic, format version, flags, schema hash, kind hash,
  endianness tag, payload length (FNV-1a schema/kind hashes, computed
  const).
- Deterministic writer over `&mut [u8]` (header reserve + patch,
  little-endian scalars, length-prefixed byte strings).
- Validated reader: header + schema check, payload bounded by the declared
  length, exact-consumption `finish`.
- `Layout` trait with a hand-written `Message` layout (the derive macro is
  next).
- Tests: golden header vector, roundtrip, schema mismatch, truncation at
  every boundary, trailing bytes, bad magic/version, full-buffer writes,
  length-prefix overflow.

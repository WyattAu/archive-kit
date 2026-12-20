# AGENTS.md: archive-kit

<!-- gen-agents-md v1 managed: begin (regenerate with scripts/gen-agents-md.py) -->
Generated 2026-12-19 from engineering-standards/estate.yml.

**What this is**: the estate zero-copy archive format (versioned envelope, mandatory validation).

| Registry | |
|---|---|
| area | conc |
| status | draft |
| crates.io | unpublished |
| docs tier | k |

**Canon**: validation ladder and invariants live in engineering-standards/
AGENTS.md; fleet rules in ~/.config/opencode/instructions/; key pattern
in the estate-keys skill. Dogfood before writing: `gh search code --owner WyattAu`.
<!-- gen-agents-md v1 managed: end -->

<!-- hand-authored: preserved on regeneration -->
## Hard rules

- The envelope is the contract: format version + schema hash are checked before any payload byte.
- Validation is mandatory on read; no unchecked access without an explicitly named escape hatch.
- Scalars are little-endian on the wire; the header is always LE.
- No `unsafe`: zero-copy fast paths use `zerocopy` when they land.

## Known traps

- A schema string is a wire commitment: changing field order or meaning requires a new version string.
- Tests must pin golden header bytes, not just roundtrips (a bug in both writer and reader would pass a roundtrip).

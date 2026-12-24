## Why

NFR-REL-001 requires that a power loss loses no published shot. The tests only killed the station process. The operating system then keeps all written data, so such a test cannot find a missing sync. `openspec/GAPS.md` listed the power-cut test as open.

## What Changes

- `tools/vm/power-cut.mjs` cuts the power of a virtual machine while a station records, and compares the library after the next boot.
- NFR-REL-001 has a scenario for the power cut.

## Capabilities

### Modified Capabilities
- `nfr-reliability`: NFR-REL-001 has the scenario "Power cut".

## Impact

Test tool, specification and gaps list. The product does not change.

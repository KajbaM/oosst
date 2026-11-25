# Proposal

## Why

NFR-SEC-006 asks that physiological data (future sensors) stays out of exports unless the user opts in (docs/18 §7). The stream registry already tags the heart and respiration kinds with `physiology`, but the `.oosst` export copied every stream.

## What Changes

- `StreamKind::is_physiology` in the core (A2).
- `GET /api/v1/history/sessions/{id}/export.oosst` leaves out the streams of physiology kinds and their chunks unless `include_physiology=true` (`crates/oosst-station/src/history/archive.rs`, `archive_api.rs`, `docs/17`).
- No UI control yet: no source produces physiology streams. The export dialog gets the option with the first physiology sensor (A11: no placeholder control).
- A concrete scenario replaces the placeholder. `LIMIT` goes down by 1.

## Capabilities

### Modified Capabilities

- `nfr-security`: NFR-SEC-006.

## Impact

Core `stream/mod.rs`, station `history/archive.rs`, `archive_api.rs`, tests, `docs/17`, `openspec/specs/nfr-security/spec.md`.

# Proposal

## Why

The project owner decided Q-PAR-1 on 2026-11-27 (`oosst-spec/docs/21`). The "ballistic lead coefficient" of commercial trainers is the time from the click to the pellet exit (lock time and barrel time). `shot.delay_us.<fire_mode>` models this time already, with the recorded trace at the later time (`09` §6.1), and FR-PAR-014 changes it after the session. The setting `shot.velocity_lead_ms` is a second model of the same time. No part of the product reads it, so it is an ignored setting (A10, `openspec/GAPS.md`).

## What Changes

- **BREAKING** Remove the setting `shot.velocity_lead_ms` from the settings schema.
- A stored settings document, equipment layer or settings import that has `shot.velocity_lead_ms` loads without an error. The station removes the key, logs one entry with the old value, and saves the document without the key on the next save (A10, A12).
- Remove FR-PAR-013 from the open change `m8-analytics-history-exports-tools` (its delta adds the requirement; it is not in `openspec/specs/` yet).
- Remove `shot.velocity_lead_ms` from the settings coverage exemptions (`web/src/settingsCoverage.test.ts`) and from `openspec/GAPS.md`.
- Docs: `03` (feature row and FR-PAR-013 row), `11` §3.3 (points to `shot.delay_us`), appendix A, `21` Q-PAR-1 (status Closed).

Requirement ids: FR-PAR-013 (removed), FR-PAR-014 and FR-SHOT-007 (unchanged; they model the delay), FR-SET-001 (settings coverage).

Out of scope:
- No change to `shot.delay_us.<fire_mode>`, its default 0, or FR-PAR-014.
- No new default delay per fire mode. Q-SHOT-1 (validation of the 0 ms default) stays open.
- No general settings migration framework. The change adds one list of retired keys.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. FR-PAR-013 is not in `openspec/specs/`. The change removes it from the delta of the open change `m8-analytics-history-exports-tools`. The change sets `skip_specs: true`.

## Impact

- `crates/oosst-core/src/settings/shot.rs`, `settings/mod.rs` (retired keys), settings tests.
- `crates/oosst-station/src/app_settings.rs` (file load, equipment layer, import).
- `web/src/generated/settings.schema.json`, `web/src/settingsCoverage.test.ts`.
- `openspec/changes/m8-analytics-history-exports-tools/specs/analysis-parity/spec.md`, `openspec/GAPS.md`.
- `oosst-spec/docs/03`, `11`, `21`, appendix A.

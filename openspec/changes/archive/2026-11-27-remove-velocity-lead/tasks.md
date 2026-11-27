# Tasks

## 1. Core (FR-PAR-013 removal, A12)

- [x] 1.1 Write the tests first: `strip_retired` removes `shot.velocity_lead_ms` from a document and returns it with its value; a document without the key is unchanged; `Settings::schema()` has no `velocity_lead_ms`. Verify: the tests fail before 1.2.
- [x] 1.2 Add `RETIRED_KEYS` and `strip_retired` to `oosst_core::settings`. Remove `velocity_lead_ms` from `ShotSettings` and its default. Verify: `cargo test -p oosst-core settings`.
- [x] 1.3 Regenerate `web/src/generated/settings.schema.json`. Verify: no `velocity_lead_ms` in the file; the `cargo xtask ci` settings checks pass.

## 2. Station (A10)

- [x] 2.1 Write the station tests first: a `settings.v1.json` with `shot.velocity_lead_ms` = 12 and one other changed key loads without `load_error` and keeps the other key; an equipment layer and a settings import with the key also load; each logs one retired-key entry. Verify: the tests fail before 2.2.
- [x] 2.2 Call `strip_retired` in `parse`, `set_equipment_layer` and the settings import, and log each removed key. Verify: `cargo test -p oosst-station`.

## 3. Web and gaps (FR-SET-001)

- [x] 3.1 Remove `shot.velocity_lead_ms` from the exemptions in `web/src/settingsCoverage.test.ts`. Verify: `npm --prefix web test` passes.
- [x] 3.2 Remove `shot.velocity_lead_ms` (Q-PAR-1) from the FR-SET-001 gap entry in `openspec/GAPS.md`. Verify: `grep velocity_lead openspec/GAPS.md` is empty.

## 4. Specs and docs

- [x] 4.1 Delete the FR-PAR-013 block from `openspec/changes/m8-analytics-history-exports-tools/specs/analysis-parity/spec.md`. Verify: `openspec validate m8-analytics-history-exports-tools --strict` passes.
- [x] 4.2 Update `03` (feature row: the F coefficient maps to `shot.delay_us.<fire_mode>`; the FR-PAR-013 row says removed by Q-PAR-1), `11` §3.3 (the lead is the click-to-exit time, modelled by `shot.delay_us`), appendix A (remove the row), and `21` Q-PAR-1 (status Closed). Verify: `grep -rn velocity_lead oosst-spec/docs` shows only `21`.

## 5. Gates

- [x] 5.1 Run `cargo xtask ci`, `npm --prefix web test` and `openspec validate --all --strict`. Verify: all pass.

## Workflow follow-up

- Tick task 3.2 of `close-open-questions` when this change is archived.

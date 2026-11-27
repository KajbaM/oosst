# Tasks

## 1. Core preset and settings (FR-PAR-002, NFR-MAIN-007)

- [x] 1.1 Change the tests first: `settings/tests.rs` `nfr_main_007_legacy_classic_preset_value_still_loads` expects `OosstDefault` for the legacy value and for `classic`, and saves `oosst_default`; the `time_colors.rs` classic test becomes `fr_par_002_one_preset_oosst_default`. Verify: the tests fail before 1.2.
- [x] 1.2 Remove `TraceColorPreset::Classic`. The deserializer reads `classic` and `*_classic` as `OosstDefault`. Verify: `cargo test -p oosst-core settings`.
- [x] 1.3 Remove the `classic` argument from `TimeColorModel::preset`, `release_band_us`, `DisplaySettings::time_colors`, `style_trace`, `ColorContext`, `trace::time_color`, `time_color_with`, `render` and `render_at`, and update their callers and tests. Verify: `cargo test -p oosst-core`.
- [x] 1.4 Remove the `classic` argument from the WASM exports `render_json`, `replay_json`, `render_styled_json` and `preset_trace_colors_json`. Verify: `cargo clippy -p oosst-wasm --target wasm32-unknown-unknown -- -D warnings`.
- [x] 1.5 Regenerate `web/src/generated/settings.schema.json`. Verify: the enum is `oosst_default`, `custom`, and `cargo xtask ci` settings checks pass.

## 2. Station migration log (A10)

- [x] 2.1 Write a station test: a settings file with `display.trace_color_preset` = `classic` loads, the setting is `oosst_default`, and the log has one migration entry. Verify: the test fails before 2.2.
- [x] 2.2 Log the migration in the station settings load. Verify: `cargo test -p oosst-station` passes.

## 3. Web client

- [x] 3.1 Change the tests first: `colorCycle.test.ts` cycles without `classic`; a new `displayPreferences` test reads a stored `classic` as the station default; `TraceColorEditor.test.ts` calls `preset_trace_colors_json(1000)`. Verify: `npm --prefix web test` fails before 3.2.
- [x] 3.2 `TracePalette` = `'oosst' | 'custom'`; remove `classic` from `PRESETS`, the C-key cycle, the "Trace colors" select and `i18n.ts` (`target.timeClassic`); remove the `classic` argument in `App.tsx`, `TargetView.tsx`, `HistoryView.tsx`, `recordedShot.ts`, `recordedEpisode.ts` and `coach/ShotDrawer.tsx`. Verify: `npm --prefix web test`, typecheck and lint pass.
- [x] 3.3 Update `web/e2e/live.spec.ts` and `web/e2e/ui.spec.ts`: no `classic` option in the select; the E2E-17 probe keeps the "OOSST default" checks. Verify: `npm --prefix web run e2e -- live.spec.ts ui.spec.ts` passes.

## 4. Docs

- [x] 4.1 `13` §1 (`live.trace_palette` values), §10.2 (one preset; a note that custom intervals can reproduce blue from −200 ms and red after; the C-key cycle), `03` rows FR-PAR-002 and the colours row, `19` E2E-17, appendix A `display.trace_color_preset` values. Verify: `grep -rn '"classic"\|classic\b' oosst-spec/docs` shows no trace-preset hit outside `04`, `05`, `traceability.md` and `21`.
- [x] 4.2 Set `21` Q-UX-2 to Closed. Verify: the row reads Closed with the date.

## 5. Gates

- [x] 5.1 Run `cargo xtask ci`, `npm --prefix web test` and `openspec validate --all --strict`. Verify: all pass.

## Workflow follow-up

- Tick task 3.1 of `close-open-questions` when this change is archived.

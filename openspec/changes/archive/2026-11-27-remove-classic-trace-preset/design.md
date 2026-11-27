# Design

## Context

The preset choice exists at three levels:

- Station setting `display.trace_color_preset` (`oosst_default` | `classic` | `custom`, scope Client, appendix A). It gives the default of each client. The deserializer in `crates/oosst-core/src/settings/analysis.rs` also reads a legacy value that ends in `_classic` as `classic` (NFR-MAIN-007).
- Client view setting `oosst.v1.view.live.trace_palette` (`oosst` | `classic` | `custom`) in `web/src/displayPreferences.ts`. An invalid value already reads as the station default.
- The core receives only a `classic: bool`: `TimeColorModel::preset`, `DisplaySettings::time_colors`, `style_trace`, `trace::time_color`, `render`, `render_at`. The WASM exports `render_json`, `replay_json`, `render_styled_json` and `preset_trace_colors_json` forward it. Nearly all core tests pass `false`.

The station does not render traces. Only the WASM layer uses the flag.

## Goals / Non-Goals

**Goals:**
- One preset in the core, with no flag in any signature.
- Old stored values load without an error and are visible as a migration.

**Non-Goals:**
- No change to the "OOSST default" colours, the custom intervals or the colour-vision-safe palette.
- No change of the settings file version. The value migration happens in the deserializer, as the legacy `_classic` alias does now.

## Decisions

1. **Remove the `classic` argument, do not ignore it.** A kept argument that the core ignores is an ignored input (A10). The WASM module and the web client ship together in one build, so a signature change needs no compatibility shim. Alternative: keep the argument and ignore it. Rejected (A10, dead code).

2. **Migrate in the deserializer.** `TraceColorPreset` loses the `Classic` variant. The deserializer reads `classic` and every legacy value that ends in `_classic` as `OosstDefault`. The schema enum then lists `oosst_default` and `custom` only, so a client can not write `classic` again. Alternative: keep a hidden `Classic` variant that the renderer maps to the default. Rejected: the schema would still offer the value.

3. **Make the migration visible (A10).** The core is pure and can not log. The station looks at the raw stored value of `display.trace_color_preset` when it loads the settings. When the value is `classic` or ends in `_classic`, it logs one `info` entry with the old and the new value. The next save writes `oosst_default`. Alternative: a counter in diagnostics. Rejected: the migration happens at most once per installation, so a log entry is sufficient.

4. **Client view setting.** `TracePalette` becomes `'oosst' | 'custom'`. `readPalette` already returns the station default for an unknown value, so a stored `classic` needs no special code. A unit test checks this case.

5. **Tests.** The tests that check the classic colours change to check the removal (the project owner approved this through the Q-UX-2 decision on 2026-11-27):
   - Core: the `time_colors.rs` classic test and the `trace.rs` tests with `true` check the fallback or go with the argument. The legacy test in `settings/tests.rs` expects `OosstDefault` and also reads a plain `classic`.
   - Web: `colorCycle.test.ts` cycles without `classic`.
   - E2E: `live.spec.ts` and `ui.spec.ts` select `custom` or `oosst` in place of `classic`, and check that the select has no `classic` option. The E2E-17 pixel probe keeps its "OOSST default" part (blue band, magenta after) and drops the classic part.

## Risks / Trade-offs

- [A user preferred the classic colours] → The custom colour intervals can reproduce them (blue from −200 ms, red after). `docs/13` §10.2 says so.
- [Golden datasets or replay output contain preset colours] → `cargo xtask ci` runs the golden gate. The station does not render, so no golden change is expected. If one changes, stop and ask (AGENTS.md rule 7).
- [Other sessions edit the same e2e files] → Commit explicit paths only.

## Migration Plan

1. The first start after the update reads a stored `classic` as `oosst_default` and logs it.
2. The next settings save writes `oosst_default`.
3. Rollback: an older build reads `oosst_default` correctly. No data is lost.

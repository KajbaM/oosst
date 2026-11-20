# Proposal

## Why

The schema has the client display keys `display.shot_marker` (true calibre or fixed px) and `display.trace_heading_ms` (highlight the newest part of the live trace), but no view reads them, and the settings coverage test lists them as gaps (docs/13 §7.4, FR-SET-006, A10). This change adds the two controls to the target display options and makes the target view use them. The theme (FR-UI-006) needs a colour token migration and follows in `m8-light-theme`.

## What Changes

- The core display settings (`oosst.v1.view.target.display`) get `shot_marker` and `trace_heading_ms`, with the schema defaults and the schema ranges (A3).
- The target view draws a shot with the projectile diameter at the current scale (`true_calibre`), or with a fixed radius in screen pixels (`fixed_px`).
- With `trace_heading_ms` > 0, the live trace draws its newest `trace_heading_ms` with a double line width.
- The target display options have a "Shot marker" select and a "Trace heading (ms)" input.
- The two keys leave the exemption list of `settingsCoverage.test.ts`.

Requirement ids: FR-SET-006 (Trace and display part, without the theme).

Out of scope:
- The theme control and the light theme (`m8-light-theme`, FR-UI-006).
- A setting for the fixed marker size. The fixed radius is 8 px, so the shot number inside stays readable. docs/21 gets an entry.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None in this change (FR-SET-006 stays in the umbrella).

## Impact

- `crates/oosst-core/src/display.rs` and its tests.
- `web/src/displayPreferences.ts`, `TargetView.tsx`, i18n, `settingsCoverage.test.ts`, Playwright test.
- `oosst-spec/docs/13` §5.1 / §7.4 and `docs/21`.

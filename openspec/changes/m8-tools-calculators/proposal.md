## Why

Users train at a reduced distance with a scaled target. The UI has no Tools view, so users cannot calculate the print scale, the target size or the mounting height. The core has the formulas (`geometry/calibration.rs`), but the UI cannot use them, and the formulas ignore the distance from the eye to the muzzle. At 3 m that error makes the target look 13 % smaller than on the range.

## What Changes

- Add a **Tools** tab to the top bar, after History (docs/13 §2). Every role can open it, because the tools send no station command.
- Add the **Reduced distance** tool. It covers FR-TOOL-002 and FR-TOOL-003 on one page:
  - Inputs: discipline, practice distance, eye offset, eye height.
  - Outputs: print scale k, card size, black diameter, 10-ring diameter, mounting height of the target centre, elevation angle, and the largest practice distance for one A4 or A3 sheet.
- Add the **eye offset** to the reduced-distance formulas: `k = (D + e) / (D_nom + e)`. D is the practice distance from the muzzle to the target face. e is the horizontal distance from the eye to the muzzle, default 0.7 m. With e = 0 the result is the old formula.
- Add the **Lens / FOV** tool (FR-TOOL-004):
  - Inputs: discipline, practice distance, eye offset, pixel pitch, image width, and a wanted black diameter in px or a focal length.
  - Outputs: focal length or black diameter in px, scale in px per nominal mm, and the horizontal field of view.
- Export the formulas through `oosst-wasm`. The UI does not compute a formula in TypeScript (A2).
- Add client settings keys `tools.*` for the tool inputs (A3, appendix A).
- Refine docs/10 §7, docs/06 §3 and §5.2, docs/13 §9 and appendix A with the eye offset and the merged tool.
- Move FR-TOOL-002, FR-TOOL-003 and FR-TOOL-004 out of `m8-analytics-history-exports-tools`.

Requirement ids: FR-TOOL-002, FR-TOOL-003, FR-TOOL-004.

Out of scope:
- The target print tool, its paper layout and the PDF output. `m8-target-print` adds them (FR-TOOL-001, FR-PAR-010).
- Storage of the practice distance in the session or the calibration profile. The `distance_m` and `print_scale` columns stay `NULL`.
- The latency test (FR-TOOL-005, M9) and the tap test shortcut.
- Click-value, MOA, mil and ballistic calculators.

## Capabilities

### New Capabilities

- `tools`: FR-TOOL-002, FR-TOOL-003, FR-TOOL-004 (ADDED; moved from `m8-analytics-history-exports-tools`).

### Modified Capabilities

None.

## Impact

- `crates/oosst-core/src/geometry/calibration.rs`: `print_scale` and `mounting_height_mm` get the eye offset. New pure functions for the elevation angle, the sheet fit and the lens values.
- `crates/oosst-core/src/settings`: new `tools.*` client keys.
- `crates/oosst-wasm/src/lib.rs`: new JSON exports.
- `web/src/App.tsx`: the Tools tab. New `web/src/tools/` components, i18n strings and tests.
- `oosst-spec/docs/06`, `10`, `13`, appendix A.
- `openspec/changes/m8-analytics-history-exports-tools`: its `specs/tools/spec.md` loses FR-TOOL-002, FR-TOOL-003 and FR-TOOL-004.

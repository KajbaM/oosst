## Context

See `proposal.md` for the reason.

Current state:
- `crates/oosst-core/src/geometry/calibration.rs` has `print_scale`, `mounting_height_mm`, `expected_px_per_mm` and `field_of_view_mm`. Only the test `fr_tool_002_003_004_reduced_distance_formulas_match_docs_10_example` calls them. `oosst-wasm` does not export them.
- `oosst-spec/data/disciplines.json` has `nominal_distance_m`, `center_height_m` and `target_id` for each discipline. The target files have the ring diameters, the black diameter and the card size.
- `web/src/App.tsx` has the views `live`, `coach`, `settings`, `history` and `diagnostics`. docs/13 §2 shows a Tools tab between History and Settings.
- The calibration wizard has the step `scale_lock` (`web/src/CalibrationWizard.tsx`). docs/13 §7.5 wants a link from it to the lens calculator.
- `settingsCoverage.test.ts` makes sure that a control uses each settings key (A10, A11).
- The library tables `session` and `calibration_profile` have `distance_m` and `print_scale` columns. They stay `NULL` in this change.

## Goals / Non-Goals

**Goals:**
- One implementation of each formula, in the core (A2). The UI calls WASM only.
- The calculator and the target print tool (`m8-target-print`) use the same sheet-fit rule.
- The eye offset does not change a result when e = 0, so the old docs/10 example stays valid.

**Non-Goals:**
- A station API for the tools. The tools work in the browser only.
- Persistence of the tool values in the library.

## Decisions

1. **The practice distance is measured from the muzzle, and the eye offset is added.** D is the distance from the muzzle to the target face, because the user can measure it easily and the camera is near the muzzle. e is the horizontal distance from the eye to the muzzle. The sight picture and the wobble amplitude depend on the distance from the eye, because the pivot of the hold is near the eye. Thus `k = (D + e) / (D_nom + e)`. The mounting height keeps `h = h_eye + (H − h_eye) · k`, which gives the same elevation angle `atan((H − h_eye) / (D_nom + e))` at both distances. The lens values use the camera distance D: `s = f · k / (D · p)`. Alternative: keep `k = D / D_nom` and tell the user to measure D from the eye. Rejected: the lens formula needs the camera distance, and the user would need two distances.
2. **The formulas move to a new core module `geometry::reduced`.** `print_scale` gets the parameter `eye_offset_mm`. New pure functions:
   - `elevation_angle_deg(eye_height_mm, centre_height_mm, nominal_distance_mm, eye_offset_mm)`, with `libm::atan` (A15).
   - `max_single_sheet_distance_mm(card, paper, nominal_distance_mm, eye_offset_mm)`.
   - `focal_for_black_px(...)` and `black_px_for_focal(...)`.
   - One function `reduced_distance(input) -> ReducedDistance` gives all values of the calculator in one struct, and one function `lens(input) -> LensResult` gives the lens values.
   `calibration.rs` keeps `expected_px_per_mm` and `field_of_view_mm` and re-exports the moved functions, so other callers do not change.
3. **The page layout constants live in the core.** The sheet fit needs the paper sizes, the printer margin and the band for the rulers and the footer. The module `geometry::reduced` defines the paper sizes A4 (210 × 297 mm), A3 (297 × 420 mm) and Letter (215.9 × 279.4 mm), a margin of 6 mm on each side and a bottom band of 30 mm. The page can turn 90°. The card does not turn, because the print layout cannot turn it (the rapid-fire aiming lines are horizontal). `m8-target-print` uses the same constants for its layout. Alternative: constants in TypeScript. Rejected: the calculator and the print layout must give the same fit, and the rule is a formula (A2).
4. **WASM has two JSON functions.** `reduced_distance_json(input_json)` and `lens_json(input_json)` take the inputs in SI-based units (mm, µm, px) and the target JSON. They return the result JSON or a field error, as `validate_setting_json` does. The UI shows the error on the field that it names.
5. **The tool inputs are client settings keys (A3).** New keys, scope Client, apply L:
   - `tools.discipline`: discipline id, default `10m_air_pistol`.
   - `tools.practice_distance_m`: 1.0–50.0, default 5.0.
   - `tools.eye_offset_m`: 0.0–2.0, default 0.7.
   - `tools.eye_height_m`: 0.2–2.2, default 1.60.
   - `tools.lens.pixel_pitch_um`: 0.5–20.0, default 3.0.
   - `tools.lens.black_px`: 20–600, default 100.
   The lens calculator starts from `lens.pixel_pitch_mm`, `lens.focal_mm` and `camera.width` of the equipment profile when they have a value. A change in the tool does not write the profile. The coverage test maps each `tools.*` key to its control in the Tools view.
6. **One Tools view with a tool list.** `web/src/tools/ToolsView.tsx` shows a list on the left and the selected tool on the right. On a phone it shows one column. The selected tool goes in the URL hash (`#tools/reduced`, `#tools/lens`), so the wizard can link to `#tools/lens`. `m8-target-print` adds `#tools/print` to the same list. App.tsx only routes. The view uses no station command, so every role can open it.
7. **No new ADR.** The change adds no dependency and no new architecture pattern.

## Risks / Trade-offs

- [The default eye offset of 0.7 m does not fit every shooter and position] → The field is editable and kept per client. The help text tells the user how to measure it.
- [Printers have different margins] → 6 mm fits common laser printers. `m8-target-print` shows the margin on the page, and the user can select a larger paper.
- [The change can pass 800 changed lines with the UI and its tests] → Accepted by the owner on 2026-11-19: the change has about 1,400 lines of production code and 700 lines of tests. The lens calculator stays in this change.

# Proposal: settings-layout

## Why

The project owner reports that the Settings view is too crowded (2026-12-11). The view is one page with about 17 sections. At 1366 × 768 the page is about 14 200 px high. The sections are not in a logical order: the trace settings come before the camera device, and the microphone comes after the camera controls. A generic settings form puts each field on its own row, so a form with eight short numbers takes eight rows.

## What Changes

- The Settings view has seven groups: **Camera**, **Detection**, **Calibration**, **Sound**, **Scoring and display**, **Library** and **Station**. A vertical tab list at the left selects the group. The view shows one group at a time.
- The tab list uses the WAI-ARIA tabs pattern: `tablist` with `aria-orientation="vertical"`, a roving tabindex, the arrow keys, Home and End.
- The URL hash `#settings/<group>` shows the selected group. A link with that hash opens the Settings view at the group. Leaving the view removes the hash, as for `#tools/<id>`.
- The per-client view setting `oosst.v1.view.settings.group` keeps the last group of this browser (FR-UI-002). A value that is not valid gives `camera`.
- "Open settings" of a readiness item and of a camera or calibration banner opens the group that fixes the item: camera → Camera, microphone → Sound, calibration → Calibration, disk → Station.
- The groups Camera, Detection and Calibration share the camera preview band. The band stays mounted between these groups, so the preview stream continues. In the other groups the band is hidden and the stream stops.
- In the Detection group, the detector parameters (D2, D3, the D1 blob form and the tracking filter form) are in a closed "Advanced parameters" part.
- A generic settings form puts its fields in a grid of columns (at least 220 px each). The section spacing is smaller.
- Below 860 px width, the tab list is a row above the panel.
- The Settings page heading shows the group name and a short help text. "Rescan devices" is in the heading of the Camera group.
- User guide: a new page `docs/user/use/settings.md` lists the groups. The Help link of the Settings view opens it. The pages that name a Settings section use the group names.

Requirement ids: FR-SET-013 (new), FR-PRO-003 (modified: the settings link opens the matching group), NFR-USA-003 (modified: the Settings view opens with the heading "Camera"). FR-SET-001 to FR-SET-012 keep their text; their controls move into the groups. FR-UI-002 keeps its text; docs/13 §1.1 lists the new key.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `settings`: ADDED FR-SET-013 Settings view in groups.
- `profiles`: MODIFIED FR-PRO-003, scenario "Next step and settings link".
- `nfr-usability`: MODIFIED NFR-USA-003, scenario "Behaviour matches the referenced specification".

## Out of scope

- No setting, default or station route changes. The settings schema does not change.
- No new "advanced" flag in the settings schema. Only the detector parameters of the Detection group are closed by default. A schema flag for basic and advanced fields is a possible follow-up (docs/21).
- No search field in the Settings view.
- The content of each section does not change, except the grid of the generic forms.

## Impact

- Web: `web/src/settingsGroups.ts` (new, pure), `web/src/SettingsNav.tsx` and `web/src/SettingsNav.css` (new), `web/src/CameraSettings.tsx` (the page), `web/src/App.tsx` (hash and "Open settings"), `web/src/ReadinessChecklist.tsx`, `web/src/DetectionSettings.tsx`, `web/src/HelpLink.tsx`, `web/src/i18n.ts`.
- Tests: `web/src/settingsGroups.test.ts`, `web/e2e/settingsGroups.spec.ts`, the helper `web/e2e/settingsNav.ts`. The e2e tests that open a Settings section select its group first. E2E-07, the settings coverage test and the accessibility test go through each group.
- Docs: `docs/design/13-ui-ux-specification.md` §1.1, §7; `docs/user/`.

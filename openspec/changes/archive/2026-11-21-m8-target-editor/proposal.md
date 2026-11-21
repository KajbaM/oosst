# Proposal

## Why

FR-SCO-008 asks for a custom target editor with validation, a live preview, import and export (docs/13 §7.4 Targets: rings, black area, inner ten, calibre, card size, preview, validation, import/export JSON). `m8-custom-targets` added the storage and the API. Settings → Targets still lists every target as read-only and has no editor.

## What Changes

- Settings → Targets lists built-in and custom targets with their source. Built-in rows have Copy and Export. Custom rows have Edit, Copy, Export and Delete (with a confirmation). The section has "Import target file".
- A target editor (`TargetEditor.tsx`) with two tabs. Form: name, card width and height, black diameter, inner-ten diameter, projectile diameter, gauging, and the ring list (score and diameter, add and remove). JSON: the document as text. A live preview draws the edited target. The core validator (`validate_target_json`, WASM) checks each change and the editor shows its message. Save sends `POST /api/v1/targets` (a copy) or `PATCH /api/v1/targets/{id}` (an edit) and shows the station message of a refusal.
- The New session dialog lists the custom targets (it reads `/api/v1/targets`).
- Move FR-SCO-008 from the umbrella delta spec `scoring` to this change with concrete scenarios.

Requirement ids: FR-SCO-008.

Out of scope:
- Editing the decimal scoring model, the labels and the detection reference in the form. The JSON tab edits them.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `scoring`: FR-SCO-008 (ADDED).
- `settings`: FR-SET-007 (MODIFIED: the Targets page scenario now has the editor actions).

## Impact

- `web/src/`: `TargetLibrary.tsx`, `TargetEditor.tsx` (new), a pure module for the form and document mapping, i18n, Library.css, Vitest and Playwright tests.
- `oosst-spec/docs/13` §7.4 (the Targets row). No station or core change.

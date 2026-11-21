# Design

## Context

`TargetLibrary.tsx` lists the targets with a canvas preview (`drawTargetFace`). `PresetLibrary.tsx` and `PresetEditor.tsx` are the model for a library with an editor (Copy, Edit, Export, Import, Delete; form and JSON tabs; core validation in WASM). The station API is in `targets_api.rs` (`m8-custom-targets`).

## Decisions

1. **Document model.** The editor holds the full target document as JSON. The form edits a fixed set of fields with a pure mapping (`targetForm.ts`: `formFields(document)` and `applyForm(document, fields)`); other fields stay as they are. The JSON tab edits the whole document. Both tabs show the same document.
2. **Validation.** Each change runs `validate_target_json` (core, A2). A refused document disables Save and shows the core message. The preview draws the last document that the core accepted.
3. **Save.** A copy is `POST /api/v1/targets` with the document (the station gives the id). An edit is `PATCH /api/v1/targets/{id}` with the document as the merge patch. A refusal shows the station message and each text of `details.problems`.
4. **Rows.** A row shows the source tag ("Built-in" or "Custom") and the version of a custom target. The New session dialog reads the list again each time it opens, so a new custom target shows there.

## Risks / Trade-offs

- The form does not edit the decimal model. The JSON tab covers it.

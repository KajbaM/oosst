# Target names in the History list

## Why

The History list shows the id of the target. A session with a custom target shows "custom 0193a…", because the id of a custom target is `custom_<uuid>`. The user cannot see which target it was, and the search does not find the name of the target.

The list, the live view, the coach view and the diagnostics show the stored words for the status and the input source of a session. These words are not in the text catalogue, so a translation of the UI cannot change them.

## What Changes

- The station gives the name of the target with each session of the list. The name comes from the copy of the target that the session stores, so it is there after a delete of the custom target too.
- The list shows the name, and the search finds it. The search finds the id too, as before.
- All these pages take the status and the input source of a session from the text catalogue. A word without a text shows as it is.

## Capabilities

### Modified Capabilities

- `replay`: new requirement FR-REP-013.

## Impact

`history/read.rs` (one more field of `GET /api/v1/history/sessions`), `HistoryView.tsx`, `App.tsx`, `DiagnosticsView.tsx`, `diagnostics.ts`, `coach/panels.tsx`, new `sessionWords.ts`, `i18n.ts`; docs/17 §4. The stored data does not change.

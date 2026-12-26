## Why
The forms of the library and the coach notes keep their text only while they show. A user who edits a preset or a target and then clicks a different view, a different settings group or Back loses all changes without a question. The same occurs with a reload. A preset has many fields, so this can be the work of some minutes.

## What Changes
- New requirement FR-UI-015: an open form keeps its text until the user saves or cancels it, also after a reload. The page asks no question.
- This applies to the forms for a shooter, an equipment profile, a preset (also the copy form) and a target, and to the text of a coach note.

The drafts are in the `sessionStorage` of the browser tab. They do not go to the station or to a different tab, and the browser deletes them when the tab closes. A draft of a different OOSST version does not count, because the form can be different.

## Impact
Capability: ui-general. Code: `web/src/useDraft.ts` (new), and `useState` becomes `useDraft` in seven components.

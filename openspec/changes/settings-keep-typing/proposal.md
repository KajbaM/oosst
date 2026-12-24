# Proposal: settings-keep-typing

## Why

A settings form sends a change when its field loses the focus. The answer of the station then replaced the text of the field. When the user typed a new value before the answer came, the form put the former value back, and the new value was lost without a message (AGENTS.md A10). CI run 51433231252 showed it: a typed gap of 150 ms was stored as 10 ms. The shot detection form cleared the typed text of all its fields. A quick change back to the former value was not sent, because the form compared it with the old stored value.

## What Changes

- The answer to a patch does not replace a text that the user edited after the patch.
- A text that differs from a waiting patch is sent, also when it is equal to the old stored value.
- An old answer that comes after a newer answer does not change the shown settings.

## Capabilities

### Modified Capabilities

- `settings`: FR-SET-001.

## Impact

- `web/src/pendingEdits.ts` (new), used by the generic settings form, the tracking form, the D2 and D3 parameters and the shot detection form.
- Docs: `docs/design/13` §7.4.
- No change of the station or of a format.

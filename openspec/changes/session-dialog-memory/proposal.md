## Why

The New session dialog starts with the default target (air pistol), no shooter and no discipline after each reload of the page or restart of the station. The user must then make the same choices again before each training. The owner reported this on 2026-12-28.

## What Changes

- The browser keeps the choices of the last session that it created: session name, target, preset, shooter and discipline. The next dialog starts with them.
- A choice that does not exist any more has the usual start value.
- A new value of the setting "Default session preset" takes the place of the last preset.
- The input source stays Camera at each start, as decided on 2026-12-24. The notes, tags and conditions belong to one session and stay empty.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `sessions`: the start values of the New session dialog (FR-SES-012, new requirement).

## Impact

- Web: `sessionMemory.ts` (new), `App.tsx`, `SessionSetupFields.tsx`. One new view setting, `live.last_session`.
- No change of the station or of its interface.

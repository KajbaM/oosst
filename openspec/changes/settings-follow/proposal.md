## Why

A review of the sound and detection settings on 2026-12-27 found these defects:

- An import of a settings file replaces the A/V offset of the tap test, for all targets. The file of a station without a tap test sets it to 0. Then each shot time is wrong.
- The note "Saved to equipment profile" can name the wrong profile after a new session, and it does not show before the user opens the Library page.
- The settings sections read the values one time. A change in another browser does not show, and the shot delay field can write the old value back.
- A new threshold or refractory time on the Sound page does not set the audio preset to `custom` (FR-PAR-009).
- An export with equipment profiles has the id of the microphone. On another computer the microphone is then missing.
- A refused value shows the JSON text of the answer.

## What Changes

- The A/V offset and the microphone of a profile stay on their computer.
- The station applies the rule of the preset to each settings patch.
- The settings sections show the values that the status poll finds. An edit that is not sent yet stays.
- The settings view reads the current equipment profile when it opens and after each change of another place.
- The sections show the text of a refusal.

## Capabilities

### Modified Capabilities
- `settings`: import and export (FR-SET-011), values of another browser (FR-SET-012).
- `analysis-parity`: the preset `custom` (FR-PAR-009).

## Impact

- Core: `gates::leaves_preset`. Station: `settings_transfer.rs`, `equipment_api.rs`.
- Web: `appSettings.ts`, the settings forms, `AudioDetectionPanel.tsx`, `EquipmentProfiles.tsx`.
- The file format does not change. An older file imports as before, without its A/V offset.

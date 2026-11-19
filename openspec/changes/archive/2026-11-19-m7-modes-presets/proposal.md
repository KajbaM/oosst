## Why

The core phase engine runs all 14 built-in presets, but the shooter cannot see or hear the timed parts of a preset. No client plays a signal, the UI shows no window state, the target-swap break has no dialog, and users cannot make their own presets. E2E-09 of the M7 acceptance needs these parts. See `openspec/changes/m7-modes-coach-network/audit.md`.

## What Changes

- Play `signal.cue` on each client at the cue time: beep, voice and light. Each client chooses play, mute or visual only. Two clients play one cue within ±20 ms (FR-MOD-004).
- Show the phase, a countdown with tenths under 10 s, the remaining shots and the window state (FR-LIVE-005).
- Show the final elimination markers (FR-MOD-006) and the ISSF-conformity reasons in the end summary and in History (FR-MOD-007).
- Complete the target-swap break: load the calibration profile of the new target, prompt a scale re-lock, and show a dialog with Confirm (FR-MOD-008).
- Store custom presets in the library. Add create, edit, delete, import and export (FR-MOD-005).
- Add a timeline preview of a preset, calculated in the core (FR-MOD-005).
- Add the Presets page and a read-only Targets page to Settings (FR-SET-007).
- Add the missing tests for the requirements that are done: FR-MOD-002, FR-MOD-003, FR-MOD-009.
- Add the E2E-09 browser test.

Requirement ids: FR-MOD-002, FR-MOD-003, FR-MOD-004, FR-MOD-005, FR-MOD-006, FR-MOD-007, FR-MOD-008, FR-MOD-009, FR-LIVE-005, FR-SET-007.

Out of scope:
- The coach view and its panels. They are in `m7-coach-view`.
- Pairing, roles, and the default signal choice of a paired client. They are in `m7-network-pairing`.
- The custom target editor (FR-SCO-008). It stays in `m8-analytics-history-exports-tools`.
- Hit/miss finals (FR-SCO-007) and the `issf_25m_finals_hit_miss` preset. They stay in M8.
- Recorded voice clips. This change uses speech synthesis, the documented fallback of docs/12 §3.3.
- Multi-target strip detection (Q-MOD-3).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `modes`: FR-MOD-002, FR-MOD-003, FR-MOD-004, FR-MOD-005, FR-MOD-006, FR-MOD-007, FR-MOD-008, FR-MOD-009 (ADDED; moved from `m7-modes-coach-network`).
- `live-view`: FR-LIVE-005 (ADDED; moved).
- `settings`: FR-SET-007 (ADDED; moved).

## Impact

- `crates/oosst-core/src/session`: timeline preview function, validation messages for the editor.
- `crates/oosst-wasm/src/lib.rs`: preset validation and timeline preview for the editor.
- `crates/oosst-station/src`: `presets.rs` (library presets), history schema migration (`mode_preset` table, docs/16 §4), session actor (target swap with profile switch and scale re-lock).
- `web/src`: cue scheduler and players, timer bar, swap dialog, Presets page, Targets page, summary and History conformity.
- `oosst-spec/docs`: 12 §3.3–§3.5, §6; 13 §5.1, §7.4; 16 §4; 17 §3.9, §4.3; 21 (Q-MOD-10).
- Depends on nothing open. `calibration-wizard` gives the scale-lock step.

## Context

See `proposal.md` for the reason. The audit (`openspec/changes/m7-modes-coach-network/audit.md`) gives the evidence.

Current state:
- The core engine (`oosst_core::session`) runs all presets, windows, policies, quotas, implicit cues, elimination points and conformity markers. `upcoming_cues` gives the cues of the next 300 ms.
- The station sends `signal.cue` 300 ms ahead (`CUE_LEAD_US`). Cues that are due at once (for example at phase start) go out without a lead. The data field is `signal_type`.
- The web stream client keeps the ping/pong clock offset and converts session `t_us` to client time (`web/src/stream.ts`).
- The station has a read-only preset list. The library has no `mode_preset` table.
- The target-swap break, `target.confirm` and the swap of the target face exist. The calibration profile and the scale do not change at the swap.

## Goals / Non-Goals

**Goals:**
- One source of cue times: the core engine. Clients only convert and play.
- Every timed preset is visible and audible on the shooter client.
- Custom presets use the same core parser and validator as the built-in presets.

**Non-Goals:**
- Recorded voice clips.
- Role-based signal defaults for paired clients (`m7-network-pairing`).
- Signal playback on the station host (no native audio output).

## Decisions

1. **Clients schedule cues; the station never plays them.** The client converts `signal.cue.t_us` to its clock with the existing offset (`t_us + session_offset_us − offset`, docs/17 §3.9). It schedules a beep on the Web Audio clock, and a voice cue or a light frame on a timer. When a better clock sample changes the offset by more than 2 ms before the cue time, the client schedules the cue again. Alternative: the station sends the cue at its due time. Rejected: network jitter then goes straight into the ±20 ms budget.
2. **Beeps with Web Audio, voice with speech synthesis.** Beep patterns follow docs/12 §3.3: `short` 100 ms at 1 kHz, `long` 500 ms, `double` 2 × 100 ms with a 100 ms gap. `triple` is not defined in docs/12. Use 3 × 100 ms with 100 ms gaps and record it in docs/21 as Q-MOD-13. Voice text comes from the i18n catalogue (FR-UI-005), keyed by the clip id. Speech synthesis has a start latency that the client cannot control. Thus the ±20 ms rule applies to the scheduled start of the beep and the light frame. Voice cues have a lower accuracy, and docs/12 §3.3 records this.
3. **Proposed ADR (next free number in docs/15): browser signal output.** Signals use the Web Audio API for beeps and the Web Speech API for voice. The product ships no clips in M7. The ADR records the autoplay rule: a browser starts audio only after a user gesture. The client shows a "Turn on sound" button until the first gesture, and it counts the cues that it cannot play (A10). Task 6.1 writes the ADR text.
4. **Per-client signal choice is a view setting.** Key `oosst.v1.view.live.signals` with the values `play`, `visual` and `mute` (docs/13 §1.1). The default comes from the settings-schema key `display.signals` (A3). `m7-network-pairing` added this key with the default null: null gives `play` on the `owner` client and `visual` on a paired `coach` or `viewer` client (docs/12 §3.3, refined 2026-11-15). This change does not change the key.
5. **Custom presets go in the `mode_preset` table of docs/16 §4.** Columns: `id`, `name`, `source` (`custom` or `imported`), `json`, `created_utc`, `updated_utc`. A numbered migration adds the table (A12). Custom ids have the form `custom_<uuid>`, so they never hide a built-in id. The station parses and validates each write with `Preset::from_json` and `validate` from the core (A2). The history writer owns the table. Sessions keep their copy in `mode_preset_json`, so a deleted custom preset does not change a stored session.
6. **The core calculates the timeline preview.** A new pure function gives the plan steps, the signal times and the total duration of a preset. Random durations give a minimum and a maximum. The schedule builder of `session/schedule.rs` is the input, so the preview and the engine agree. `oosst-wasm` exports the function and the validator, so the editor shows problems at once. The station validates again on save.
7. **The swap break switches the calibration profile and re-locks the scale.** At a `target_swap` step the session actor loads the calibration profile for (equipment, new target, distance). It creates an empty profile when none exists, as `session.new` does. In a camera session the actor offers the scale-lock step of the calibration wizard as a single step inside the break. The accepted result is a version with reason `wizard` that applies from now. This refines docs/12 §3.5: the wizard single step `scale_lock` is allowed in a `target_swap` break. Confirm is enabled when the new profile has a scale for the target. `timer.skip` always continues, writes a warning, and counts it (A10). In a simulator session the scale of the simulator applies, so no re-lock is necessary.
8. **E2E-09 uses short test presets.** The real presets take 15 to 90 minutes. The test imports copies of the bundled presets with durations of a few seconds through the presets API. The core tests keep the real durations (`tests_presets.rs`). Alternative: a simulator time factor. Rejected: it changes the session clock (A7).
9. **The snapshot keeps the elimination points and the conformity reasons.** A client that connects late or reloads gets them from the snapshot, not only from `session.event`.
10. **`signal.cue` keeps the field `signal_type`.** docs/17 §3.9 records the field name. A rename gives no benefit, and the message `type` field is already `signal.cue`.

## Risks / Trade-offs

- [Browser autoplay blocks the first cues] → The client shows "Turn on sound" and counts blocked cues. E2E uses the Chromium flag that allows autoplay.
- [Speech synthesis start delay is not known] → The ±20 ms rule applies to beeps and light frames. The manual tablet test checks voice cues by ear.
- [Two clients on one machine do not show Wi-Fi jitter] → The manual tablet test in `m7-modes-coach-network` checks a remote client.
- [The swap break in a camera session needs a scale for the new target] → `timer.skip` always continues, with a counted warning.

## Migration Plan

- One history migration adds `mode_preset`. A downgrade keeps working: older versions do not read the table.
- The settings schema already has `display.signals` from `m7-network-pairing`. Its default applies to older settings files.

## Open Questions

None. The project owner decided these items on 2026-11-12:

- Q-MOD-10: use `additionalProperties: false` in `preset.v1.schema.json`. Task 1.4 records the decision in docs/21 and closes the question.
- Voice cues use speech synthesis only. Recorded voice clips can come in a later change.

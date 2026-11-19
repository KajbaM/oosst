## Context

See `proposal.md` for the reason. The audit (`openspec/changes/m7-modes-coach-network/audit.md`) gives the evidence.

Current state:
- The web UI has the views Live, Settings, History and Diagnostics. `web/src/App.tsx` has about 1180 lines.
- Many coach parts exist as components: `TargetView`, `CompositeView`, `ShotTable`, `SessionStats`, `LiveGraphs`, `NudgePad`, `ShotCorrection`, `PreviewDebugOverlay`, `RejectedShots`, and the History replay with timeline lanes.
- The session actor logs each shot decision with its reason (`sound_events`, last 200). The audio service keeps the last 20 decisions. The core gate function is pure and reports each stage.
- The core has `ChangeKind` with an audit entry. The station has `shot.set_kind` for a live session only.
- The library has `tags_json` and `conditions_json` columns, but no write path. It has no `annotation` table.
- Fingerprints are stored in the default equipment profile only (Q-DATA-8).

## Goals / Non-Goals

**Goals:**
- The Coach view reuses the existing components. No panel has its own copy of a rule or a formula (A2).
- Every state change goes through the session actor during a live session (A5), and through the history writer for a stored session.
- Every new control is wired and has a test (A11).

**Non-Goals:**
- Changes to roles and pairing. `m7-network-pairing` added them.
- A free drag-and-resize grid.
- The binary `preview` frame of docs/17 §3.5.2.

## Decisions

1. **The Coach view is a new view with a panel registry.** `App.tsx` only routes to it (`/coach`, docs/17 §1). A registry lists each panel with its id, title, component and minimum size. The layout is data: an ordered list of panel ids with visibility and column span. The "Tablet" and "Wide" presets are two such lists in one file. The user can show, hide and move a panel up or down. The layout goes in `oosst.v1.view.coach.layout` (docs/13 §1.1). Alternative: a grid library with drag and resize. Rejected: a new dependency, weak touch support, and the spec does not ask for free sizes.
2. **Session metadata has one validator in the core.** A core function checks title, notes, tags and conditions: title 1–120 characters, notes up to 2000 characters, up to 20 tags of 1–40 characters, conditions as an object of up to 20 string values of up to 200 characters. The station uses it for `session.update` (session actor) and for `PATCH /api/v1/sessions/{id}` (history writer). docs/16 §4.3 and docs/17 §4.4 get the limits.
3. **Annotations follow docs/16 §4.3.** A numbered migration adds the `annotation` table (A12). During a live session the commands `annotation.add`, `annotation.edit` and `annotation.delete` go through the session actor, which writes them and sends them on the `notes` channel. For a stored session, `POST`, `PATCH` and `DELETE /api/v1/sessions/{id}/annotations` go through the history writer. The stored `author_role` comes from the role of the client: `owner` gives `shooter`, `coach` gives `coach`. The command classes of docs/17 §3.7 apply, so a `viewer` cannot write an annotation. The quick tags come from a new settings key `coach.quick_tags` (A3, appendix A).
4. **The `sound` message carries the envelope and the gate input.** At each decision, the decision thread copies the 500 Hz envelope from 250 ms before to 250 ms after the onset (250 values) from the envelope buffer that `audio.env.v1` uses. The audio callback does not change (A4). The station stores the envelope in `sound_event.features_json`, so History can draw the waveform. The session actor keeps the gate input of each of the last 200 decisions for the what-if. docs/17 §3.9 records the new fields. They are additive. The decision does not wait for the window after the onset, because of NFR-LAT-004. The decision thread sends the window when it is complete, and the `sound` message of the decision waits for it (1 s at most). A later change goes out as `sound.updated`. The session state does not carry the envelopes, because of their size.
5. **Reject is delete.** docs/09 §5.3 says that reject is a soft delete with an audit entry. The Reject button sends `shot.delete`. When the deleted shot has a sound event, the session actor sets the event decision to `rejected` with reason `manual_reject`. `shot.restore` sets it back to `accepted`. Thus there is one path, and E2E-04 stays valid.
6. **What-if runs the core gates again, in order.** A new pure core function takes the recorded gate inputs and new gate parameters. It replays them in time order with a fresh accepted-shot history, because G3 and G5 depend on earlier accepted shots. The G1 session state stays as recorded. The station runs it in the session actor for `POST /api/v1/audio/what-if {patch}` and returns the old and new decision of each event. The settings do not change. Apply uses the existing settings API. Alternative: run it in the browser through WASM. Rejected: the gate inputs live in the station, and the station result is the same core function.
7. **The shot drawer reads the stored session.** The station stores a live session continuously. The drawer reads the trace, lanes and metrics of a shot over the existing REST endpoints and reuses the History replay components. The kind change uses `shot.set_kind` during a live session. A new `POST /api/v1/sessions/{id}/set-kind {shot_number, kind}` changes a stored session through the history writer, as `exclude-shot` does.
8. **MPI zero outside the wizard uses the wizard core function.** `calib.mpi_zero {last_n | shot_ids, scope}` runs in the session actor. It stores a calibration version with reason `mpi` (docs/16 §4.7a). The calibration panel reuses `NudgePad` and `ShotCorrection`.
9. **The camera panel closes its stream when hidden.** The panel removes the MJPEG image element and closes the debug socket when it is hidden or off screen (`IntersectionObserver`). The station then has no preview subscriber and stops the encoding and the debug collection. A test reads the preview counters in diagnostics.
10. **Fingerprints move to the current equipment profile.** Training writes to `fingerprints_json` of the current profile. G6 reads the current profile only, with no fallback. The existing fingerprints already are in the default profile row, so no data migration is necessary. docs/21 Q-DATA-8 and docs/17 §4.3 get the change.
11. **Responsive layout uses CSS and pointer events.** A design token sets the minimum hit size of 44 px under `(pointer: coarse)`. `TargetView` gets pinch zoom and pan from two pointers and a double-tap reset. The phone layout is one column with the target, the last shot and the shot list. Playwright runs the tests at 1366×768, 1024×768, 1180×820 and 390×844 with touch on.
12. **No new ADR.** The change adds no dependency and no new architecture pattern. The protocol and data refinements go to docs/16 and docs/17.

## Risks / Trade-offs

- [The simulator sound path does not go through the core gates] → Group 6 first checks that the scenario events `neighbour_shot` and `handling_noise` reach the gates (Q-SIM-4). If not, the group adds that path before the E2E-14 test.
- [The envelope makes each `sound` message larger] → 250 u16 values are about 1.5 kB in JSON. Sound events are rare (at most a few per second).
- [`App.tsx` grows further] → The Coach view goes in new files. `App.tsx` only gets the route.
- [Live graphs on a tablet use CPU] → The panel draws only while it is visible, like the camera panel.

## Migration Plan

- One history migration adds `annotation`. Older versions do not read it.
- The settings schema gets `coach.quick_tags`. The default applies to older settings files.
- New fields in `sound` messages and in `sound_event.features_json` are additive (docs/17 §5).

## Open Questions

None. The project owner decided on 2026-11-12: layout editing gives show, hide and move only. Free resizing can come in a later change.

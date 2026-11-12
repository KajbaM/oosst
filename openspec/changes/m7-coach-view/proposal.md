## Why

docs/13 §5.2 specifies a Coach view for a second screen or a tablet. The UI has no Coach view. Notes, session metadata, the sound event log with reject and what-if, and the shot detail drawer are also missing. E2E-14 of the M7 acceptance has no browser test. See `openspec/changes/m7-modes-coach-network/audit.md`.

## What Changes

- Add the Coach view: a configurable panel grid with the layout presets "Tablet" and "Wide", saved per client (FR-COACH-001).
- Put the existing parts in the grid as panels: live target, composite, shot table, statistics, session controls.
- Add a camera preview panel with overlays and debug modes. It streams only while it is visible (FR-COACH-002).
- Add a live graphs panel with the 10-ring and 9-ring reference lines (FR-COACH-004).
- Add notes and quick tags on a shot or a time, with storage, commands and a `notes` channel (FR-COACH-005).
- Add session title, notes, tags and conditions: `session.update`, `PATCH /api/v1/sessions/{id}`, the New session dialog and History (FR-SES-008).
- Add the sound event log panel with decisions, reasons, similarity, a mini waveform, Promote and Reject (FR-COACH-006, FR-SHOT-010, FR-SHOT-011).
- Add what-if re-evaluation of recent sound events with changed thresholds (FR-SHOT-012).
- Add the shot detail drawer with a kind change (FR-COACH-007, FR-SES-011).
- Add the calibration panel with nudge, last-shot correction, MPI zero and scope (FR-COACH-008).
- Store shot fingerprints per equipment profile and fire mode (FR-SHOT-005).
- Add responsive layouts for laptop, tablet and phone viewer (FR-UI-007).
- Add the missing test for FR-PAR-009, which is done.
- Add the E2E-14 browser test.

Requirement ids: FR-COACH-001, FR-COACH-002, FR-COACH-004, FR-COACH-005, FR-COACH-006, FR-COACH-007, FR-COACH-008, FR-SES-008, FR-SES-011, FR-SHOT-005, FR-SHOT-010, FR-SHOT-011, FR-SHOT-012, FR-PAR-009, FR-UI-007.

Out of scope:
- Pairing, roles and the LAN binding. They are in `m7-network-pairing`. Until then every client is `owner`, and a note gets the author role `shooter`.
- The lane name and number (FR-PAR-019). It moved to `m7-network-pairing`.
- Timer, signals and the preset editor. They are in `m7-modes-presets`.
- Timeline lanes beyond the existing History lanes, analysis tabs and the PDF report (M8, `m8-analytics-history-exports-tools`).
- The binary `preview` frame of docs/17 §3.5.2. The panel uses the existing MJPEG preview.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `coach-view`: FR-COACH-001, FR-COACH-002, FR-COACH-004, FR-COACH-005, FR-COACH-006, FR-COACH-007, FR-COACH-008 (ADDED; moved from `m7-modes-coach-network`).
- `sessions`: FR-SES-008, FR-SES-011 (ADDED; moved).
- `shot-detection`: FR-SHOT-005, FR-SHOT-010, FR-SHOT-011, FR-SHOT-012 (ADDED; moved).
- `scatt-parity`: FR-PAR-009 (ADDED; moved).
- `ui-general`: FR-UI-007 (ADDED; moved).

## Impact

- `crates/oosst-core/src/audio`: what-if over stored gate inputs. `crates/oosst-core/src/session`: no new rules.
- `crates/oosst-station/src`: history migration (`annotation` table, fingerprints per equipment profile), session actor (`annotation.*`, `session.update`, `calib.mpi_zero`, reject with `manual_reject`), audio service (gate inputs and envelope of recent events), REST (`/annotations`, `PATCH /sessions/{id}`, what-if).
- `web/src`: Coach view, panel grid, panels, shot drawer, responsive CSS and touch zoom.
- `oosst-spec/docs`: 09 §5.1, §5.3; 13 §1.1, §5.2, §11; 16 §4.3; 17 §3.5, §3.9, §4.3, §4.4; appendix A (`coach.quick_tags`).

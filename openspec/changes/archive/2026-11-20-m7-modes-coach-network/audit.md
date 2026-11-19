# M7 audit: modes, coach and network

Date of the audit: 2026-11-12. Branch: `m7-modes-coach-network` at `fc15451`.

This file records the status of the 31 M7 requirements against the code. It also gives the new change for each requirement. Paths are relative to the repository root.

## Status values

- **done**: the code satisfies the requirement text and `oosst-spec/docs`. A test may still miss the requirement id.
- **partial**: part of the behaviour exists. The column "Missing" gives the remainder.
- **missing**: no code satisfies the requirement.

## Summary

| Status | Count |
| --- | --- |
| done | 4 |
| partial | 19 |
| missing | 8 |
| Total | 31 |

| Change | Requirements |
| --- | --- |
| `m7-modes-presets` | 10: FR-MOD-002 to FR-MOD-009, FR-LIVE-005, FR-SET-007 |
| `m7-coach-view` | 15: FR-COACH-001, -002, -004, -005, -006, -007, -008, FR-SES-008, FR-SES-011, FR-SHOT-005, -010, -011, -012, FR-PAR-009, FR-UI-007 |
| `m7-network-pairing` | 6: FR-NET-001, -003, -004, -006, FR-SET-008, FR-PAR-019 |

## Modes and presets

| Requirement | Status | Evidence | Missing | Change |
| --- | --- | --- | --- | --- |
| FR-MOD-002 All built-in presets of 12 §5 | done | 14 preset files in `oosst-spec/data/presets/`. Station embeds them: `crates/oosst-station/src/presets.rs:9`. Tests: `crates/oosst-core/src/session/tests_presets.rs:111` (`fr_mod_002_every_bundled_preset_loads_and_validates`), `:120`, `:147`; `crates/oosst-station/src/presets.rs:116`. UI preset select: `web/src/App.tsx:1091`. | A station test that starts a session from each bundled preset. | `m7-modes-presets` |
| FR-MOD-003 Window types and policies | done | Core windows and policies: `crates/oosst-core/src/session/preset.rs:182`, `shots.rs`. Tests: `tests_presets.rs:279`, `:331`, `:399`, `:431`, `:561`; `tests_engine.rs:416`. | Nothing in the core. A browser test of E2E-09 is missing (see E2E-09). | `m7-modes-presets` |
| FR-MOD-004 Signals scheduled and synchronised (±20 ms) | partial | Core cue schedule: `crates/oosst-core/src/session/summary.rs:341` (`upcoming_cues`), test `tests_engine.rs:503`. Station sends `signal.cue` 300 ms ahead: `crates/oosst-station/src/session_actor/lifecycle.rs:20`, `:326-336`, `:371-384`. Client clock offset: `web/src/stream.ts:94`, `:410`. | The web client does not play cues (no beep, voice or light). No per-client play, mute or visual-only choice. No test of ±20 ms between two clients. The data field is `signal_type`, docs/17 §3.5 says `type`. | `m7-modes-presets` (moved: the sync part stays here, see the note below) |
| FR-MOD-005 Preset editor, validation, timeline preview, JSON import/export | partial | Core semantic validation: `crates/oosst-core/src/session/validate.rs:176`, test `tests_engine.rs:557`. Read-only list and get: `crates/oosst-station/src/main.rs:417-418`. | No custom preset storage (`mode_preset` table of docs/16 §4 does not exist). No POST, PATCH or DELETE. No timeline preview. No editor UI. No import or export. | `m7-modes-presets` |
| FR-MOD-006 Elimination markers in the final | partial | Core effect `EliminationPoint`: `crates/oosst-core/src/session/events.rs:404`, `shots.rs:126-157`, test `tests_engine.rs:371`. The station sends it as `session.event`: `lifecycle.rs:388`. | The UI does not show the markers. | `m7-modes-presets` |
| FR-MOD-007 ISSF-conformity flag in summaries | partial | Core: `crates/oosst-core/src/session/summary.rs:89`, `:186`; test `tests_engine.rs:92`. End dialog shows yes or no: `web/src/SessionRuntime.tsx:113`. | The UI does not show the reasons (`nonconformities`). History does not show the flag. No test name with `fr_mod_007`. | `m7-modes-presets` |
| FR-MOD-008 Per-phase targets, target-swap break, profile switch, scale re-lock | partial | Core swap break and `change_target` cue: `crates/oosst-core/src/session/engine.rs:380`, `commands.rs:121`, test `tests_presets.rs:491`. Station swaps the target face: `lifecycle.rs:366-369`, `:478-490`. `target.confirm` command: `lifecycle.rs:224`. Shot `target_id`: `session_actor/shots.rs:351`. | The station does not load the calibration profile of the new target. No scale re-lock prompt. The UI has no swap dialog and no Confirm button (`actions.target_confirm` is not used in `web/src`). | `m7-modes-presets` |
| FR-MOD-009 Implicit cues, quotas, extra shots | done | Core: `crates/oosst-core/src/session/shots.rs`, `engine.rs`. Tests: `tests_engine.rs:427`, `tests_presets.rs:431`. | Nothing. | `m7-modes-presets` |
| FR-LIVE-005 Phase and timer display with signals | partial | Phase label and remaining time: `web/src/App.tsx:695-700`. Next phase button: `App.tsx:814`. | No tenths under 10 s. No remaining shots. No window open or closed state. No sound and no light frame. | `m7-modes-presets` |
| FR-SET-007 Profiles, targets and presets pages | partial | Profiles pages: `web/src/ShooterProfiles.tsx:34`, `web/src/EquipmentProfiles.tsx:39`, shown in `web/src/CameraSettings.tsx:779-780`. E2E: `web/e2e/profiles.spec.ts:7`, `web/e2e/equipment.spec.ts:49`. | No Presets page. No Targets page (built-in list). The custom target editor is FR-SCO-008 (M8). | `m7-modes-presets` |

## Coach view and sound events

| Requirement | Status | Evidence | Missing | Change |
| --- | --- | --- | --- | --- |
| FR-COACH-001 Configurable panel grid, Tablet and Wide presets | missing | The UI has the views live, settings, history and diagnostics only: `web/src/App.tsx:138`. | Coach view, panel grid, two layout presets, per-client layout storage. | `m7-coach-view` |
| FR-COACH-002 Camera preview with overlays and debug modes, only while visible | partial | Preview and debug overlay in Settings: `web/src/CameraSettings.tsx:514-560`, `web/src/PreviewDebugOverlay.tsx:89`. Debug modes raw, mask, edges, roi: docs/17 §3.5.3. E2E: `web/e2e/devices.spec.ts:207`. | No coach panel. No fps and confidence label on the preview. No test that the stream stops when the panel is hidden. | `m7-coach-view` |
| FR-COACH-004 Live distance and speed graphs | partial | Live graphs in the Live view: `web/src/LiveGraphs.tsx:139`. E2E: `web/e2e/live.spec.ts:969`. | No coach panel. No 10-ring and 9-ring reference lines. | `m7-coach-view` |
| FR-COACH-005 Notes and quick tags | missing | No `annotation` table in `crates/oosst-station/src/history/schema.rs`. No `annotation.*` command. | Storage (migration), commands, `notes` channel, REST list, notes panel, quick-tag setting. | `m7-coach-view` |
| FR-COACH-006 Sound event log panel with promote and reject | partial | Rejected-shot list with Promote in the Live view: `web/src/SessionRuntime.tsx:168-191`, `web/src/App.tsx:1013`. E2E-04 promote: `web/e2e/live.spec.ts:1568`. | No coach panel. No reject of an accepted shot from the log. No mini waveform. No E2E-14 browser test. | `m7-coach-view` |
| FR-COACH-007 Shot detail drawer | missing | History shot replay and timeline exist: `web/src/HistoryView.tsx:707`. | Drawer with zoomed target, trace, lanes, all metrics, notes, Replay, Delete and Restore. | `m7-coach-view` |
| FR-COACH-008 Calibration panel | partial | Nudge pad with scope: `web/src/NudgePad.tsx:12`, `:45`. Last-shot correction: `web/src/ShotCorrection.tsx:98`. MPI zero only in the wizard: `crates/oosst-station/src/wizard_api.rs`. | No coach panel. No `calib.mpi_zero` command outside the wizard. | `m7-coach-view` |
| FR-SES-008 Session title, notes, tags and conditions | partial | Columns `tags_json`, `conditions_json`: `crates/oosst-station/src/history/schema.rs:70-71`. Search on notes and tags: `history/query.rs:108`. Title in the New session dialog. | No `session.update` command. No `PATCH /api/v1/sessions/{id}`. No notes, tags or conditions fields in the dialog. History does not show them. | `m7-coach-view` |
| FR-SES-011 Change a shot's kind after the fact | partial | Core command with audit: `crates/oosst-core/src/session/commands.rs:188`, test `tests_engine.rs:313`. Station `shot.set_kind`: `crates/oosst-station/src/session_actor/lifecycle.rs:238`. | No UI. No change for an ended session in History. No test name with `fr_ses_011`. | `m7-coach-view` |
| FR-SHOT-005 Learn my shot and similarity | partial | Core fingerprint: `crates/oosst-core/src/audio/fingerprint.rs:162`. Station training: `crates/oosst-station/src/audio_tests.rs:171`. UI: `web/src/AudioDetectionPanel.tsx:271`. Similarity in the log: `web/src/audioDetection.ts:167`. | Fingerprints stay in the default equipment profile (`crates/oosst-station/src/audio.rs:851`, docs/17 §4.3). docs/09 §5.1 needs one per equipment profile and fire mode. | `m7-coach-view` |
| FR-SHOT-010 Sound event log with decisions, reasons and a waveform | partial | Decisions and reasons: `crates/oosst-station/src/session_actor/view.rs:235`, `:335`. Audio log in Settings: `web/src/AudioSettings.tsx:446-455`. Snippet endpoint: `crates/oosst-station/src/main.rs:363`. | No waveform. No features or similarity in the session log view. | `m7-coach-view` |
| FR-SHOT-011 Promote a rejected event, reject an accepted shot | partial | `shot.promote`: docs/17 §3.9, E2E-04 `web/e2e/live.spec.ts:1568`. Reason code `manual_reject` exists: `crates/oosst-core/src/audio/gates.rs:82`, `:101`. | Reject of an accepted shot does not set `manual_reject` on its sound event. No test name with `fr_shot_011`. | `m7-coach-view` |
| FR-SHOT-012 What-if re-evaluation | missing | The core gates are pure and report each stage: `crates/oosst-core/src/audio/gates.rs:6`. | No endpoint and no UI. Gate inputs of recent events are not kept. | `m7-coach-view` |
| FR-PAR-009 Ultra-sensitive audio preset | done | Core bundle and forced gates: `crates/oosst-core/src/audio/gates.rs:171-178`, test `gates.rs:680`. Corpus: `crates/oosst-core/src/audio/corpus_tests.rs:287`. UI: `web/src/audioDetection.ts:83`. E2E: `web/e2e/audio.spec.ts:91`. | No test name with `fr_par_009`. | `m7-coach-view` |
| FR-UI-007 Responsive layouts | partial | Some media queries: `web/src/styles.css:848`, `:1758`, `:1998`. One narrow-viewport test: `web/e2e/history.spec.ts:207`. | No tablet layout of the coach view. No touch pinch zoom. No 44 px hit-target rule. No phone viewer layout. No tests at 1024×768, 1180×820 and phone size. | `m7-coach-view` |

## Network and pairing

| Requirement | Status | Evidence | Missing | Change |
| --- | --- | --- | --- | --- |
| FR-NET-001 Local-only binding, LAN toggle | partial | Bind to `127.0.0.1`: `crates/oosst-station/src/main.rs:257`. Setting `network.lan_enabled`: `crates/oosst-core/src/settings/devices.rs:56-66`. | The station ignores `network.lan_enabled` (A10). No LAN host names in the Host check (`crates/oosst-station/src/security.rs:99`). No test name with `fr_net_001`. | `m7-network-pairing` |
| FR-NET-003 Pairing with PIN or QR, roles | missing | `welcome.role` is always `owner`: `crates/oosst-station/src/ws.rs:230`. `not_allowed` is reserved: docs/17 §3.9. | Roles, permission check, pairing endpoints, tokens, attempt limit, rate limit. | `m7-network-pairing` |
| FR-NET-004 mDNS, LAN URL and QR | missing | Setting `network.mdns`: `crates/oosst-core/src/settings/devices.rs`. No mDNS dependency in `crates/oosst-station/Cargo.toml`. | Advertisement, LAN URL, QR code. | `m7-network-pairing` |
| FR-NET-006 List and revoke paired clients | missing | Hub client list for diagnostics: `crates/oosst-station/src/hub_clients.rs:12`. | Paired-client storage, list, revoke. | `m7-network-pairing` |
| FR-SET-008 Network page | missing | No Network section in `web/src/CameraSettings.tsx`. | LAN toggle, URLs and QR, pairing, clients and roles, revoke. HTTPS stays in FR-NET-007 (`m9-hardening-release`). | `m7-network-pairing` |
| FR-PAR-019 Lane name and number | partial | Settings `station.lane_name`, `station.lane_number`: `crates/oosst-core/src/settings/devices.rs:35-38`. | The station does not use them. The UI does not show them. Sessions do not store them. | `m7-network-pairing` (moved, see below) |

## Requirements moved from the requested split

- **FR-MOD-004, sync part, stays in `m7-modes-presets`.** A requirement can be ADDED in one change only. Synchronisation needs the cue lead time and the client clock offset (FR-NET-005, done). It does not need pairing. Two local browser contexts can test it. `m7-network-pairing` only checks that a paired client receives the cues.
- **FR-PAR-019 moves to `m7-network-pairing`.** The lane is part of the station identity. The station sends it in `welcome.station`, in the mDNS TXT record and on the Network page. The coach view only shows it.

## Related items from `openspec/GAPS.md`

`GAPS.md` moves these items to M7: FR-UI-001 role badge, FR-UI-004 pairing toasts, FR-COACH-003 coach grid and FR-MOD-001 mode UI.

- FR-UI-001 and FR-UI-004: `m7-network-pairing` adds MODIFIED requirements with role-badge and pairing-toast scenarios.
- FR-COACH-003: the composite exists (`web/e2e/ui.spec.ts:506`). `m7-coach-view` puts it in the grid as a panel. No delta is necessary.
- FR-MOD-001 mode UI: FR-LIVE-005 in `m7-modes-presets` covers it.

## Milestone acceptance items (docs/19 §3)

| Item | Text | Status | Change |
| --- | --- | --- | --- |
| E2E-09 | Match preset: preparation, sighting, match, end; time limits; out-of-window shot flagged or zero; 25 m full preset target-swap break | Core tests only: `crates/oosst-core/src/session/tests_presets.rs:157`, `:279`, `:331`, `:491`. No browser test. | `m7-modes-presets` |
| E2E-11 | Pairing a coach with a PIN; viewer role cannot run commands | Missing. | `m7-network-pairing` |
| E2E-14 | Neighbour-shot and handling-noise scenario: only own shots accepted, reasons shown | Core corpus tests only: `crates/oosst-core/src/audio/corpus_tests.rs:151`, `:209`. Scenario events exist in `testdata/scenarios/basic_ap10.json:11-12`. No browser test. | `m7-coach-view` |
| Manual tablet test | Coach on Wi-Fi sees a glitch-free live trace with p95 latency ≤ 120 ms | Not done. It needs all three changes. | `m7-modes-coach-network` (tracker) |

# M8 gap audit (2026-11-20)

This audit compares each open requirement of this change with the code on `main` at `6630cd7`. It is read-only. Use it to plan the M8 sub-changes.

## Method

- The scenarios of the delta specs are boilerplate ("the result satisfies the requirement text above"). The audit uses the referenced doc sections instead: docs/03, 07, 09, 10, 11, 13, 14, 16 and 18.
- The audit searches for the requirement id in tests and comments, then for the feature names, settings keys and API routes.
- `web/src/settingsCoverage.test.ts` lists the settings keys that no code reads yet. The audit uses this list as evidence.
- No requirement of this change is in `openspec/specs/`.
- FR-TOOL-001 to FR-TOOL-004 and FR-PAR-010 are done. Their changes are archived.

Result: 1 DONE, 16 PARTIAL, 22 MISSING (39 requirements).

Paths: `core` = `crates/oosst-core/src`, `station` = `crates/oosst-station/src`, `web` = `web/src`.

## Status on 2026-12-01

All acceptance tasks are done. The owner confirmed the print check (2.2) and decided the open parity rows (2.4). `remove-velocity-lead` removed FR-PAR-013. The five other open requirements (all priority C) moved to the change `could-requirements-backlog`, so this umbrella change has no delta spec.

## Status on 2026-11-21

All requirements of this change are implemented and moved to the main specs, except these six. They stay here for an owner decision (see "Open questions before planning"):

| Id | Why it is open |
|---|---|
| FR-CAL-008 | docs/10 §4.4 does not define the lens calibration step. |
| FR-DET-004 | A new detector with accuracy criteria; scope decision. |
| FR-PAR-013 | Q-PAR-1 (unit of the ballistic lead coefficient) is open. |
| FR-PAR-020 | Experimental scores; scope decision. |
| FR-SCO-007 | Priority C; docs/12 §5 says the finals hit/miss preset is not required for v1. |
| FR-SHOT-014 | Needs live-fire recoil data that the simulator does not have. |

Acceptance: 2.1 (E2E-10) passes. 2.2 (print at 100 % with a ruler) needs a human measurement. 2.3 and 2.4 need a review against Appendix B and the docs/03 checklist.

## Status per requirement (2026-11-20, before the slices)

| Id | Status | Evidence | Missing |
|---|---|---|---|
| FR-CAL-008 | PARTIAL | core/geometry/transform.rs:124 (k1 correction) | No UI or calibration step sets `lens.k1` or `focal_px`. docs/10 §4.4 does not define how to measure k1. |
| FR-DATA-004 | MISSING | Only preset JSON and target print PDF/SVG | `.oosst`, CSV shots and trace, JSON summary, PDF report, PNG/SVG of the target |
| FR-DATA-005 | MISSING | station/access.rs:172 (preset import only) | `.oosst` import, UUID conflict handling, transaction |
| FR-DET-004 | MISSING | settingsCoverage.test.ts:148 | The D4 template detector |
| FR-EXT-004 | PARTIAL | web/AnalysisGraphs.tsx:16 (private uPlot chart) | A lane component for any numeric stream; audio lane |
| FR-HIST-001 | PARTIAL | web/historyScope.ts:52 (discipline, mode, date) | Shooter filter in the History list |
| FR-HIST-002 | MISSING | None | Progress charts |
| FR-HIST-003 | MISSING | None | Personal bests |
| FR-HIST-004 | MISSING | None | Shots-per-day calendar |
| FR-HIST-005 | MISSING | None | Side-by-side comparison of two sessions |
| FR-LIVE-009 | DONE | web/TargetView.tsx:474 (replay of the last shot), :538 (auto-replay) | A test with the FR-LIVE-009 id |
| FR-MET-002 | PARTIAL | station/history/mod.rs:978 (recompute with `control_ms`) | The other `metrics.*` windows are not read |
| FR-MET-003 | PARTIAL | core/metrics/registry.rs:184, :256–283 | hold_sd, ellipse, hold_ratio, freq, settling, rel_*, coord_slope, shift_best, release_quality |
| FR-MET-005 | PARTIAL | core/session_stats.rs:149 | Per-series means, SD and ring counts |
| FR-MET-006 | MISSING | `analysis.min_n_correlation` is not read | Pearson r, regression, p-value, n |
| FR-MET-007 | PARTIAL | core/session_stats.rs:137 (moving average, halves) | Split by phase; any metric against the shot number |
| FR-MET-008 | MISSING | station/sessions_api.rs:119 (episode list only) | Hold metrics for non-shot episodes |
| FR-MET-010 | MISSING | None | Metrics for a brushed window; target highlight |
| FR-REP-003 | PARTIAL | web/AnalysisGraphs.tsx:46, :241–247 | Synchronised zoom and pan, playhead on the lanes, audio lane, brush, ring lines |
| FR-REP-004 | MISSING | One ghost trace only (web/TargetView.tsx:858) | Overlay of up to 10 shots |
| FR-REP-005 | PARTIAL | station/sessions_api.rs:119 (episodes stored and listed) | Episode list and replay in the UI |
| FR-REP-006 | PARTIAL | web/SessionStats.tsx:339; web/GroupStatistics.tsx:70 | Tabs, correlation scatter, metric histograms, score by T |
| FR-REP-007 | MISSING | None | CSV, PNG/SVG, PDF and `.oosst` export from Replay |
| FR-PAR-004 | MISSING | None | All traces view |
| FR-PAR-005 | PARTIAL | web/AnalysisGraphs.tsx:241–247 (per-shot curves) | Scope averages, Coordination, Probability, Intervals as score bars |
| FR-PAR-006 | MISSING | None | Model session overlay |
| FR-PAR-007 | PARTIAL | web/SessionStats.tsx:339 | Scope choice; mec, ef_shots, mpi_off/dir, avg_int |
| FR-PAR-013 | MISSING | core/settings/shot.rs:211 (key only) | P_impact computation, storage and scoring. Q-PAR-1 is open. |
| FR-PAR-014 | MISSING | Delay applied only live (core/audio/gates.rs:54) | Per-session delay change with recompute and audit |
| FR-PAR-015 | MISSING | None | PDF report with selectable sections |
| FR-PAR-020 | MISSING | None | score_hold, score_aim, score_trigger (experimental) |
| FR-SCO-007 | MISSING | `final_hit_threshold_tenths` is in `disciplines.json` only | Hit/miss evaluation for finals modes |
| FR-SCO-008 | MISSING | web/TargetLibrary.tsx:42 | Custom target editor |
| FR-SET-006 | PARTIAL | web/TraceSettings.tsx:63 | Scoring and metrics page; theme and shot marker controls |
| FR-SET-009 | MISSING | web/settingFields.ts:213 (storage keys only) | Location, backup and restore, export and import, delete |
| FR-SET-011 | MISSING | None | Settings JSON export and import with validation |
| FR-SET-012 | MISSING | station/main.rs:1020 (effective values only) | Source layer of each setting in the API and the UI |
| FR-SHOT-014 | MISSING | None | Live-fire A/V drift monitor |
| FR-UI-006 | PARTIAL | web/TargetView.tsx:1032 (`cvd_safe` palette) | Light theme |

## Proposed sub-changes, in dependency order

1. `m8-metric-engine`: FR-MET-003, FR-MET-006 (core statistics), FR-MET-008 (core part), FR-MET-002.
2. `m8-replay-timeline`: FR-EXT-004, FR-REP-003, FR-MET-010.
3. `m8-replay-overlays`: FR-REP-004, FR-PAR-004, FR-REP-005, FR-MET-008 (display).
4. `m8-analysis-tabs`: FR-REP-006, FR-PAR-007, FR-MET-005, FR-MET-007, FR-MET-006 (scatter). Needs 1.
5. `m8-scope-graphs`: FR-PAR-005, FR-PAR-006, FR-PAR-014. Needs 1.
6. `m8-history-progress`: FR-HIST-001 to FR-HIST-005. Needs a per-session summary. FR-HIST-005 needs 5.
7. `m8-exports`: FR-DATA-004 and FR-REP-007 without PDF, FR-SET-011.
8. `m8-oosst-archive`: FR-DATA-005, the `.oosst` export, FR-SET-009. Needs a transaction and conflict design (docs/16 §7–8).
9. `m8-pdf-report`: FR-PAR-015 and the PDF parts of FR-DATA-004 and FR-REP-007. Needs 4 and 7. The writer in `web/tools/print/pdfWriter.ts` needs paths and RGB colours.
10. `m8-settings-display`: FR-SET-006, FR-SET-012, FR-UI-006, FR-SCO-007. No dependency.
11. `m8-target-editor`: FR-SCO-008. No dependency.

## Open questions before planning

- FR-DET-004: a new detector with accuracy criteria. It is large. Decide if it stays in M8.
- FR-CAL-008: docs/10 §4.4 does not define the lens calibration step.
- FR-SHOT-014: the test needs live-fire recoil data. The simulator may not have it.
- FR-PAR-013: Q-PAR-1 (the unit of the "ballistic lead coefficient") is open. The change also affects scoring and the stored shot.
- FR-PAR-020: the requirement is experimental.
- FR-DATA-005: docs do not specify the UX of the import conflict prompt.
- FR-LIVE-009: "overlay" can mean a separate window. The audit reads it as the replay on the live target.

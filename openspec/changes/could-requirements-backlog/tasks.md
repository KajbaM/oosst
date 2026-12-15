# Tasks

## 1. Owner decisions

- [x] 1.1 For each requirement of this change, the project owner decides: build it in a feature change, keep it here for a later version, or remove it. Verify: the decision is recorded in this file.
  - Decisions (project owner, 2026-12-15):
    - FR-SCO-007 Hit/miss evaluation for finals modes: later. It stays in this change until the 25 m finals presets are wanted.
    - FR-SHOT-014 Live-fire A/V drift monitor: moved to `m10-hole-detection`, with the other live-fire work.
    - FR-PAR-020, FR-CAL-008, FR-DET-004 and FR-NET-007: removed. The reasons are in docs/21 §12. The change `remove-could-requirements` holds them until it removes their settings keys, code and design text.

## Workflow follow-up

- When a feature change builds a requirement, move its ADDED block into that change and replace the placeholder scenario with concrete scenarios.
- A requirement that the owner removes leaves this change; record the reason in `docs/design/21`.
- Archive this change when it holds no requirement.

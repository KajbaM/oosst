## Why

Roadmap milestone M7 (modes, coach and network) is too large for one change. Three changes hold its 31 requirements. This change tracks the milestone acceptance of `oosst-spec/docs/20-roadmap-and-milestones.md` until all three changes are archived and the acceptance passes.

## What Changes

- Track the M7 acceptance: E2E-09, E2E-11 and E2E-14 pass, and the manual tablet test passes.
- Link the three changes that hold the requirements:
  - `m7-modes-presets`: FR-MOD-002 to FR-MOD-009, FR-LIVE-005, FR-SET-007. It owns E2E-09.
  - `m7-coach-view`: FR-COACH-001, FR-COACH-002, FR-COACH-004 to FR-COACH-008, FR-SES-008, FR-SES-011, FR-SHOT-005, FR-SHOT-010 to FR-SHOT-012, FR-PAR-009, FR-UI-007. It owns E2E-14.
  - `m7-network-pairing`: FR-NET-001, FR-NET-003, FR-NET-004, FR-NET-006, FR-SET-008, FR-PAR-019, and MODIFIED FR-UI-001 and FR-UI-004. It owns E2E-11.
- `audit.md` records the status of each requirement on 2026-11-12, with evidence, and the reasons for the split.

Out of scope:
- All requirement deltas. They moved to the three changes above. This change has `skip_specs: true` in `.openspec.yaml`, because it adds no requirement of its own.
- Optional HTTPS (FR-NET-007). It stays in `m9-hardening-release`.
- The custom target editor (FR-SCO-008). It stays in `m8-analytics-history-exports-tools`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. The three linked changes carry the deltas.

## Impact

- No code. This change holds the acceptance checklist and the audit only.

## Milestone definition (from the roadmap)

**Scope:**
- All presets (`12` §5), with timers, windows, signals (voice, beep, light), out-of-window policies and target-swap breaks. Preset editor.
- Coach view (configurable panels), notes and tags, sound event log with promote/reject.
- LAN access, pairing (PIN and QR), roles, mDNS. Signal synchronisation across clients.

**Areas:** FR-MOD, FR-COACH, FR-NET.

**Acceptance:** E2E-09, E2E-11 and E2E-14 pass. A manual tablet test: the coach on Wi-Fi sees a glitch-free live trace with p95 latency ≤ 120 ms.

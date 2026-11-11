## Why
Roadmap milestone M7 — Modes, coach and network is not built yet. This change holds its requirements until the milestone acceptance criteria pass.

## What Changes
- Add the requirements listed in the delta specs (31 total).
- Source: `oosst-spec/docs/20-roadmap-and-milestones.md`.

## Impact
Capabilities: coach-view, live-view, modes, network, scatt-parity, sessions, settings, shot-detection, ui-general.

## Milestone definition (from the roadmap)
**Scope:**
- All presets (`12` §5), with timers, windows, signals (voice, beep, light), out-of-window policies and target-swap breaks. Preset editor.
- Coach view (configurable panels), notes and tags, sound event log with promote/reject.
- LAN access, pairing (PIN and QR), roles, mDNS. Signal synchronisation across clients.

**Areas:** FR-MOD, FR-COACH, FR-NET.

**Acceptance:** E2E-09, E2E-11 and E2E-14 pass. A manual tablet test: the coach on Wi-Fi sees a glitch-free live trace with p95 latency ≤ 120 ms.

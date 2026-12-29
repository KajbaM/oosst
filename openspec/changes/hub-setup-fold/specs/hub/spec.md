## ADDED Requirements

### Requirement: FR-HUB-020 Setup of a new session only when the lanes can get one
The hub SHALL show the preset, the start list and the command New session in one part of the range bar. This part SHALL be open while at least one lane is selected and no selected lane has a running or paused session, and else closed. The user SHALL be able to open and close it; this choice SHALL stay until the condition changes.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4 · Origin: change `hub-setup-fold`, 2026-12-29

#### Scenario: Start of a relay
- **WHEN** the user opens a new session on 4 lanes and clicks "Start" (`web/e2e/hub.spec.ts`)
- **THEN** the part with the preset and the names is open before the start and closed after it, and the bar still has the commands Start, Next phase, Pause, Resume and End

#### Scenario: Choice of the user
- **WHEN** a selected lane runs a session and the user opens the part (`web/src/hub/RangeBar.test.tsx`)
- **THEN** the part stays open while the selected lanes run

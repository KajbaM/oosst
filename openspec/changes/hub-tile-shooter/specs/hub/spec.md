## ADDED Requirements

### Requirement: FR-HUB-014 Shooter on the lane tile
Each lane tile of the hub SHALL show the name of the shooter of its session. A session without a shooter SHALL show "No shooter".

Priority: S (Should) · Milestone: - · Ref: 13 §5.4 · Origin: change `hub-tile-shooter`, 2026-12-29

#### Scenario: Names of the start list
- **WHEN** the range officer starts a new session on 4 lanes with a name for lanes 1 and 2 (`web/e2e/hub.spec.ts`)
- **THEN** the tiles of lanes 1 and 2 show these names, and the tiles of lanes 3 and 4 show "No shooter"

## ADDED Requirements

### Requirement: NFR-MAIN-007 No commercial product names in the repository
Tracked files SHALL NOT contain the name of a commercial shooting-training or scoring product from the deny list in `xtask` (for example SCATT). Features SHALL use neutral, descriptive terms. CI SHALL fail when a deny-listed name appears.

Priority: M (Must) · Milestone: M9 · Ref: AGENTS.md · Origin: project owner request, 2026-11-20

#### Scenario: Clean repository
- **WHEN** CI runs `cargo xtask names` on the repository
- **THEN** it finds no deny-listed name and passes

#### Scenario: A new occurrence
- **WHEN** a pull request adds the word "SCATT" to a file
- **THEN** `cargo xtask names` fails and names the file and the line

#### Scenario: Old stored setting
- **WHEN** a client loads stored settings with the time-colour preset value `scatt_classic`
- **THEN** the station reads it as `classic` and saves `classic` from then on

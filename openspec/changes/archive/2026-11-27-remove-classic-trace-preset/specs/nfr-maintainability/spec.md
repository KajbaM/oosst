## MODIFIED Requirements

### Requirement: NFR-MAIN-007 No commercial product names in the repository
Tracked files SHALL NOT contain the name of a commercial shooting-training or scoring product from the deny list in `xtask` . Features SHALL use neutral, descriptive terms. CI SHALL fail when a deny-listed name appears.

Priority: M (Must) · Milestone: M9 · Ref: AGENTS.md · Origin: project owner request, 2026-11-20

#### Scenario: Clean repository
- **WHEN** CI runs `cargo xtask names` on the repository
- **THEN** it finds no deny-listed name and passes

#### Scenario: A new occurrence
- **WHEN** a pull request adds a deny-listed name to a file
- **THEN** `cargo xtask names` fails and names the file and the line

#### Scenario: Old stored setting
- **WHEN** a client loads stored settings with the old time-colour preset value (`<brand>_classic`)
- **THEN** the station reads it as `oosst_default` (the `classic` preset is removed, `21` Q-UX-2) and saves `oosst_default` from then on

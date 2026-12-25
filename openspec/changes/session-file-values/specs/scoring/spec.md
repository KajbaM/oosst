## MODIFIED Requirements

### Requirement: FR-SCO-008 Custom target editor with validation and live preview
The system SHALL let the user make, change, delete, import and export custom targets in an editor that validates each change with the core and shows a live preview. Built-in targets SHALL stay read-only; the user copies a built-in target to change it.

Priority: S (Should) · Milestone: M8 · Ref: 13 §7.4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Copy a built-in target
- **WHEN** the user selects Copy on the 10 m Air Pistol row, enters the name "Club pistol" and saves
- **THEN** the list has a custom row "Club pistol", and the New session dialog offers it as a target

#### Scenario: Validation and preview
- **WHEN** the user enters a black diameter of 0 mm in the editor
- **THEN** the editor shows the core message, Save is disabled, and the preview draws the last valid document

#### Scenario: Edit a custom target
- **WHEN** the user changes a ring diameter of a custom target and saves
- **THEN** the station stores the document with the next version, and the preview of the row shows the new ring

#### Scenario: Delete, import and export
- **WHEN** the user exports a custom target, deletes it after the confirmation, and imports the exported file
- **THEN** the export is the document as `<id>.json`, the delete removes the row, and the import adds a custom row with a new id

#### Scenario: Station refusal
- **WHEN** the station refuses a save (for example, the open session uses the target)
- **THEN** the editor shows the station message and keeps the edits

#### Scenario: Delete after the session
- **WHEN** the user ends a session on a custom target, deletes the target and starts a session on another target
- **THEN** the station deletes the target and starts the session, and the stored session keeps its copy of the target

#### Scenario: Type a decimal value
- **WHEN** the user types a ring diameter of 0.50 mm key by key (`fr_sco_008_takes_a_decimal_typed_key_by_key`)
- **THEN** the field shows `0.50` and the target has a ring diameter of 0.5 mm

#### Scenario: Size limit
- **WHEN** a target definition has a ring, a black, a reference, a projectile or a card with a size of more than 10 000 mm (`crates/oosst-core/src/targets.rs`)
- **THEN** the station refuses the definition and names the size, because the scoring calculates with integer micrometres


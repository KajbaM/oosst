## MODIFIED Requirements

### Requirement: FR-SET-007 Profiles, targets and presets management pages
The system SHALL satisfy this requirement: Profiles, targets and presets management pages.

Priority: M (Must) · Milestone: M7–M8 · Ref: 13 §7.4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Profiles pages
- **WHEN** the user opens Settings → Profiles
- **THEN** the user can create, edit and archive shooters, and create, edit and select equipment profiles

#### Scenario: Presets page
- **WHEN** the user opens Settings → Presets
- **THEN** the page lists the built-in presets as read-only and the custom presets as editable, with copy, edit, delete, import and export

#### Scenario: Targets page
- **WHEN** the user opens Settings → Targets
- **THEN** the page lists the built-in targets as read-only with a rendered preview and Copy and Export, and the custom targets with Edit and Delete (FR-SCO-008)

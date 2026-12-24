## MODIFIED Requirements

### Requirement: FR-SHOT-005 Teach a live shot and a dry shot (fingerprints)
The user SHALL teach a live shot and a dry shot. A teach run SHALL keep the candidates that pass G2 and G3, also outside a session, and SHALL train the fingerprint of that fire kind in the current equipment profile from the last 5 to 10. When a fingerprint exists, each sound event SHALL get a similarity in (0, 1] to each taught fire kind.

Priority: S (Should) · Milestone: M7 · Ref: 09 §5.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Training from accepted shots
- **WHEN** the user selects "Teach live shot", fires 7 shots outside a session and selects "Save" (`crates/oosst-station/src/fingerprint_tests.rs`, `web/e2e/audio.spec.ts`)
- **THEN** the station stores a template of per-feature mean and standard deviation for the fire kind `live` from the 7 samples, the 7 shots create no session shot, and the teach run ends

#### Scenario: Fingerprint per equipment profile
- **WHEN** the user trains a fingerprint with equipment profile A, then selects profile B
- **THEN** profile B has no fingerprint for that fire kind, and the label and G6 use the fingerprints of the current profile only

#### Scenario: Similarity on every event
- **WHEN** a fingerprint exists and a sound event is decided
- **THEN** the event has a similarity in (0, 1] for each taught fire kind, and the event log shows them

#### Scenario: Too few samples
- **WHEN** a teach run has 4 samples and the user selects "Save", or a second client starts a teach run while one is active
- **THEN** the station answers 409 with the reason, stores no fingerprint, and the UI shows "4 of 5 shots"

#### Scenario: Stored fingerprints are converted
- **WHEN** an `air_pistol` equipment profile has stored fingerprints for `dry`, `air` and `cartridge` (`crates/oosst-station/src/history/tests.rs`)
- **THEN** after the migration the profile has `dry` from `dry` and `live` from `air`, the `cartridge` template is kept under `retired` and is not used, and the station logs each moved and each retired template

#### Scenario: A coach cannot teach
- **WHEN** a client with the role `coach` opens Settings → Sound (`web/e2e/role.spec.ts`, `web/src/ShotTeaching.test.tsx`)
- **THEN** the page shows the state of each fingerprint and the text "Only an owner device can teach a shot.", and it has no button to teach, save, cancel or forget

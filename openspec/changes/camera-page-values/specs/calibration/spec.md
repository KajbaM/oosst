## MODIFIED Requirements

### Requirement: FR-CAL-015 Versioned calibration profiles per equipment and target
A calibration profile SHALL exist for each equipment profile and target. Every change SHALL append an immutable version with a reason and its parent, and SHALL make it the current version. A version SHALL name its camera and apply to that camera only. The database SHALL refuse to change or delete a version. Each aim sample and shot SHALL resolve to one version through version-change events.

Priority: M (Must) · Milestone: M6 · Ref: 10 §8–9 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station adds a `wizard` version and then a `nudge` version for an unknown equipment and target pair (`crates/oosst-station/src/history/calibration.rs`)
- **THEN** the pair gets one empty profile, the first version has no parent, the second has the first as parent and is current, both stay listed, the database refuses UPDATE and DELETE of a version, and an unknown equipment is refused

#### Scenario: Every calibration change creates a version
- **WHEN** orientation, scale, roll, zero, lens or reference pixel changes
- **THEN** the station stores a new immutable calibration version with a timestamp, a reason and its parent, and the earlier versions stay readable

#### Scenario: Aim samples are attributable to a version
- **WHEN** a calibration version changes during a session
- **THEN** the session stream records a version-change event, and each aim sample resolves to exactly one calibration version

#### Scenario: Profile per equipment and range setup
- **WHEN** a session starts with an equipment profile and a target
- **THEN** the station loads the calibration profile for that equipment and target, and creates an empty one if none exists

#### Scenario: Version change in a camera session
- **WHEN** a `nudge` version replaces the first version at frame 30 of 60 in a camera session (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the session has 2 version events, the first at t = 0, no aim chunk spans a change, both versions have samples, and the later shot resolves to the second version

#### Scenario: Import at startup
- **WHEN** the station settings file has a camera calibration with 2.5 px/mm and zero (1, −0.5) mm (`crates/oosst-station/tests/calibration_import.rs`)
- **THEN** the first start stores an `import` version without a parent with a locked scale of 2.5 px/mm, and a second start with the same values adds no version

#### Scenario: Profile endpoints
- **WHEN** a client reads the calibration profile endpoints (`crates/oosst-station/src/calibration_api.rs`)
- **THEN** the station lists the profiles, one profile, its versions in order and the current version, gives 404 for a target without a profile and 400 without a target

#### Scenario: Restore of an earlier version
- **WHEN** the user makes version 1 current again after a version 2 with another reference pixel and lens (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the station stores a `manual` version with the values of version 1 and the parent version 2, and the live samples use these values
- **AND** the values that are already current create no version, and the station refuses a running session, a profile of another equipment, an unknown version and an unknown profile

#### Scenario: Change of the current equipment
- **WHEN** the user makes another equipment profile current on a running station (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the camera path uses the current version of that equipment and the target, or no version when it has none, and the versions of the first equipment stay

#### Scenario: Selection of another camera
- **WHEN** camera A has a version with 1 px/mm, zero (1, 0) mm, roll 3° and A/V offset 3000 µs, and the user selects camera B with a calibration of 4 px/mm, changes its values, selects A, and selects B (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the current version has 4 px/mm with no zero, roll or offset, then the values of A, then the changed values of B, and a selection of the same camera adds no version

#### Scenario: Two equipment profiles and two cameras
- **WHEN** two equipment profiles have different zeros with each of two cameras, and the station starts after changes of the profile and of the camera (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the current version has the zero and the scale of the current profile with the selected camera

#### Scenario: Version of an older station
- **WHEN** the current version does not name its camera, and the station starts two times (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the first start stores the same values with the selected camera, and the second start adds no version

#### Scenario: Equipment profile without a calibration
- **WHEN** the current profile has the zero (1, 0) mm, the user selects a profile that has no version, and the station starts again (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the new profile has the scale of the camera and the zero (0, 0), and the first profile keeps its zero

#### Scenario: Zero fields after a restore
- **WHEN** the user makes an earlier version with the zero (0, 0) current again (`web/e2e/calibrationProfiles.spec.ts`)
- **THEN** the field "Zero X (mm)" of the camera preview shows 0

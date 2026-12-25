## ADDED Requirements

### Requirement: NFR-REL-015 A change finishes when the client leaves
The station SHALL finish each accepted request that changes data, settings or devices, also when the client closes the connection before the answer. A stored value and the value in use SHALL agree after such a request. A defect in one change request SHALL give 500 `internal` and SHALL NOT stop the station.

Priority: M (Must) · Milestone: - · Ref: 17 §4

#### Scenario: The client leaves during a settings change
- **WHEN** a client sends `PATCH /api/v1/settings/app` and closes the connection at the first wait of the request (`crates/oosst-station/src/change_task_tests.rs`)
- **THEN** the settings file and the camera path have the new value

#### Scenario: The client leaves during the owner claim
- **WHEN** a client sends `POST /api/v1/pairing/claim` to a `--headless` station and closes the connection while the station stores the owner (`crates/oosst-station/src/change_task_tests.rs`)
- **THEN** the owner is stored, and the claim is not reserved: after the removal of this owner, the claim is open again

#### Scenario: A request has a defect
- **WHEN** the handler of a change request panics (`crates/oosst-station/src/change_task_tests.rs`)
- **THEN** the client gets 500 with the JSON error body of docs/17 and the code `internal`

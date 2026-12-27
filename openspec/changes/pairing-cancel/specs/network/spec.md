## ADDED Requirements

### Requirement: FR-NET-014 The owner can cancel a pairing
The owner SHALL be able to cancel an open pairing. Its PIN and its one-time token SHALL then stop working at once. The Network page SHALL show a PIN only while the station accepts it.

Priority: M (Must) · Milestone: - · Ref: 17 §4.8

#### Scenario: Cancel of a pairing
- **WHEN** the owner starts a pairing and clicks **Cancel pairing**, and a device then sends the PIN (`crates/oosst-station/src/pairing_tests.rs`)
- **THEN** the device gets 404 `not_found`, and the page does not show the PIN

#### Scenario: Only the owner cancels
- **WHEN** a `coach` client or a client without a token sends `DELETE /api/v1/pairing`
- **THEN** the station answers 403 `not_allowed` or 401 `unauthorized`, and the pairing stays open

#### Scenario: Cancel fails
- **WHEN** the request of the cancel fails (`web/src/NetworkSettings.test.ts`)
- **THEN** the page shows the error, and the PIN stays

#### Scenario: Too many wrong PINs
- **WHEN** the 5th wrong PIN ends the pairing while the page shows it (`web/src/NetworkSettings.test.ts`)
- **THEN** the page removes the PIN and tells the reason

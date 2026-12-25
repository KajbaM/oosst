## ADDED Requirements

### Requirement: FR-NET-012 A pairing does not replace the owner
The station SHALL refuse a pairing with the `client_id` of a client that has the role `owner`, with 409 `is_owner`. The owner SHALL keep its role and its token, the owner claim SHALL stay closed, and the pairing SHALL stay open for another device.

Priority: M (Must) · Milestone: - · Ref: 17 §2

#### Scenario: Pairing with the id of the owner
- **WHEN** a device owns a `--headless` station, and a client in the claim window sends the correct PIN with the `client_id` of the owner (`crates/oosst-station/src/pairing_claim_tests.rs`)
- **THEN** the client gets 409 `is_owner`, the token of the owner still opens the owner routes, no claim is possible, and another `client_id` can pair with the same PIN

#### Scenario: Text of the pairing page
- **WHEN** the station refuses the pairing with 409 (`web/src/PairPage.test.ts`)
- **THEN** the page shows "This device is the owner of the station. Pair another device."

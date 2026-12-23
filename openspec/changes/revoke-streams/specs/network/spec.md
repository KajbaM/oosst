## MODIFIED Requirements

### Requirement: FR-NET-006 List and revoke paired clients
Only the owner SHALL list the paired clients, start a pairing and revoke a client. The list SHALL show the role, the last-seen time and the connection state of each client. A revoke SHALL delete the token hash, close the open sockets of the client and refuse its next request with 401.

Priority: M (Must) · Milestone: M7 · Ref: 17 §4.8 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: List
- **WHEN** the owner calls `GET /api/v1/pairing/clients`
- **THEN** the station returns each paired client with `client_id`, `client_name`, role, creation time, last-seen time and connection state

#### Scenario: Revoke
- **WHEN** the owner calls `DELETE /api/v1/pairing/clients/{client_id}`
- **THEN** the station deletes the token hash, closes the open sockets of that client, and refuses its next request with 401

#### Scenario: Revoke refuses a persistent cookie
- **WHEN** a paired browser keeps the cookie `oosst_token` (`Max-Age` 1 year) and the owner revokes the client
- **THEN** the station refuses the next request with that cookie with 401

#### Scenario: New pairing of the same client
- **WHEN** a client pairs again with the same `client_id` while a socket of its old token is open or not yet registered
- **THEN** the station closes that socket with `error` `revoked`, and only the new token works

#### Scenario: Only the owner manages pairing
- **WHEN** a `coach` client calls a pairing list, start or revoke endpoint
- **THEN** the station refuses it with 403 `not_allowed`

#### Scenario: Revoke ends the relay and the preview
- **WHEN** the owner of a hub revokes a client that watches a lane through the relay and has an open camera preview
- **THEN** the hub closes the relay socket with `error` `revoked`, and the preview ends

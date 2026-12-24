## MODIFIED Requirements

### Requirement: FR-UI-004 Banners and toasts (devices, calibration, storage, version mismatch)
The UI SHALL show a banner for each persistent condition (a lost device, an old calibration, a storage error, a version mismatch) and a toast for each event (a rejected trigger, a pairing event).

Priority: M (Must) · Milestone: M5 · Ref: 13 §2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station core version differs from the UI version and the history writer reports the error "disk full"
- **THEN** the UI shows the version banner "station runs <version>" and the storage banner with "disk full", the footer recording item has the level `error`, and "Hide warning" hides the version banner only

#### Scenario: Device and calibration banners
- **WHEN** the simulated microphone disconnects, or the calibration is 20 days old
- **THEN** the UI shows the banner "Microphone lost" with "Reconnecting" until the station reconnects it, or the calibration banner "20 days old"

#### Scenario: Rejected trigger toast
- **WHEN** the station sends a `trigger` message with `accepted` false and a reason
- **THEN** the UI shows the toast "Rejected shot trigger" with the reason, and "Dismiss message" removes it

#### Scenario: Pairing toasts
- **WHEN** a client pairs, a pairing ends after 5 wrong PINs, or the owner revokes a client
- **THEN** the owner clients show a toast with the client name and the event

#### Scenario: Pairing events are private
- **WHEN** the station sends a pairing event on the `log` channel
- **THEN** only `owner` connections receive it, and each `coach` or `viewer` connection gets a `withheld` message with the same `seq` and no data

#### Scenario: Sound without a session
- **WHEN** the station sends a `trigger` message with `accepted` false and the reason code `no_session`, first without a session that waits, then while a session waits for Start (`web/e2e/ui.spec.ts`)
- **THEN** the UI shows no toast in the first case, and the toast "Rejected shot trigger" in the second case

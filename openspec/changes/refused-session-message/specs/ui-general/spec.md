## MODIFIED Requirements

### Requirement: FR-UI-004 Banners and toasts (devices, calibration, storage, version mismatch)
The UI SHALL show a banner for each persistent condition (a lost device, an old calibration, a storage error, a version mismatch, a station clock that differs from the browser clock by 5 minutes or more) and a toast for each event (a rejected trigger, a pairing event).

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

#### Scenario: Different clocks
- **WHEN** the station clock is 3 days behind the clock of the browser, and then is correct again (`web/e2e/ui.spec.ts`, `web/src/stationClock.test.ts`)
- **THEN** the UI shows the banner "3 days behind the clock of this device", and removes it after the correction; a difference below 5 minutes shows no banner

#### Scenario: No calibration banner in the Settings view
- **WHEN** a camera session without a scale runs and the user opens Settings (`web/e2e/wizard.spec.ts`)
- **THEN** the Settings view shows no calibration banner, because it has the wizard and the state of the scale, and the Live view shows the banner

#### Scenario: Hidden banner of a condition that comes again
- **WHEN** the user hides a banner, its condition ends and comes back after 9 s, and later ends again and comes back after 10 s (`web/src/Notifications.test.tsx`)
- **THEN** the banner stays hidden the first time and shows the second time; a view that does not show the banner does not count as the end of its condition

#### Scenario: Two errors with the same text
- **WHEN** the station sends an error, the user dismisses the toast, and the station sends an error with the same text (`web/e2e/ui.spec.ts`)
- **THEN** the UI shows a toast again

#### Scenario: Page from before an update
- **WHEN** a page stays open during an update of the station, and the user clicks "Load the page again" on the version banner (`web/e2e/ui.spec.ts`)
- **THEN** the browser loads the page again, and the banner goes away

#### Scenario: Refused new session
- **WHEN** a session runs and a client asks for a new session (`crates/oosst-station/src/ws_command_tests.rs`)
- **THEN** only this client gets the reason of the refusal, no client gets an `error` message, and the session continues

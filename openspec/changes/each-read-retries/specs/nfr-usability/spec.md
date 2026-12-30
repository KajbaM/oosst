## MODIFIED Requirements

### Requirement: NFR-USA-010 A failed first read starts again
The page SHALL read the data of a view again within 5 s after a failed read, until it gets an answer or the view closes. This applies to each view, and to the mode of the station (hub or lane), the session and the shot list. A failed read SHALL NOT stop another read. The page SHALL show the error, and SHALL NOT show the name of another target in place of missing data.

Priority: S (Should) · Milestone: M9 · Ref: 13 §1.2

#### Scenario: Target face
- **WHEN** the first two reads of the target face fail (`web/e2e/firstReads.spec.ts`)
- **THEN** the Live view shows an error, and the target and the trace show after the next read, without a reload of the page

#### Scenario: Lists of the New session dialog
- **WHEN** the reads of the targets and the modes fail while the dialog is open, and a later read works (`web/src/NewSessionDialog.test.tsx`)
- **THEN** the dialog shows the error first, and then it shows both lists without the error

#### Scenario: Page of a hub
- **WHEN** a browser opens a range hub and the first read of the mode fails (`web/src/hub/stationMode.test.ts`)
- **THEN** the page tells that the station does not answer, and it shows the page of the hub after the next read

#### Scenario: Name of the target
- **WHEN** the list of the targets is not available and a session with an air rifle target runs (`web/e2e/firstReads.spec.ts`)
- **THEN** the page shows the name of the air rifle target

#### Scenario: Any view
- **WHEN** a read of a view fails, also when the view reads its data only one time (`web/src/useLoad.test.ts`)
- **THEN** the view shows the error, it reads again, and a good answer removes the error and ends the reads

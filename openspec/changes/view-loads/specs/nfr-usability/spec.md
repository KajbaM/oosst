## ADDED Requirements

### Requirement: NFR-USA-009 A view shows only the current data
A view that reads data from the station SHALL show only the data of its current subject, for example the selected session or camera. It SHALL ignore a late answer. It SHALL show an error when a read fails, and SHALL remove this error after the next good answer. A view that reads again and again SHALL wait for an answer before the next read.

Priority: S (Should) · Milestone: M9 · Ref: 13 §1.2

#### Scenario: Another subject
- **WHEN** a view changes its subject while a read runs, and the answer of the former subject arrives later (`web/src/useLoad.test.ts`)
- **THEN** no render shows data of the former subject, and the station gets an abort of the former read

#### Scenario: A failed poll and then a good poll
- **WHEN** one read of the paired clients fails in Settings → Network, and the next read works (`web/src/viewLoads.test.tsx`)
- **THEN** the page shows the error after the first read and no error after the second read

#### Scenario: Slow station
- **WHEN** the station needs 20 s for the list of the devices (`web/src/viewLoads.test.tsx`)
- **THEN** the page sends one request, and the next request goes out 5 s after the answer

#### Scenario: No answer
- **WHEN** a read gets no answer for 30 s, for example because the station lost its power (`web/src/useLoad.test.ts`)
- **THEN** the view shows an error, and a view that reads again and again starts the next read

#### Scenario: Command during a poll
- **WHEN** the answer of a command arrives while a poll runs (`web/src/useLoad.test.ts`)
- **THEN** the view shows the answer of the command, and the older answer of the poll does not replace it

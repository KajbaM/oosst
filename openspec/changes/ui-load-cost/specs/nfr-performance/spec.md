## ADDED Requirements

### Requirement: NFR-PERF-012 Size of a UI load
The station SHALL send the scripts, the styles and the WASM core with gzip to a client that reads gzip. The first load of the UI SHALL move at most 1.2 MB, and a reload at most 100 kB. After an update of the station, the next load SHALL show the new UI.

Priority: S (Should) · Milestone: M9 · Ref: 14 §13, 17 §1

#### Scenario: First load and reload
- **WHEN** a browser with an empty cache opens `/`, and then loads the page again (`web/e2e/performance.spec.ts`)
- **THEN** the UI files of the first load are at most 1 200 000 bytes on the network, and the UI files of the reload are at most 100 000 bytes

#### Scenario: Client without gzip
- **WHEN** a client sends `Accept-Encoding: gzip;q=0` or no such header (`crates/oosst-station/src/web_assets.rs`)
- **THEN** it gets the file without compression

#### Scenario: New version of the station
- **WHEN** the browser has the `index.html` of an older station in its cache (`crates/oosst-station/src/web_assets.rs`)
- **THEN** the browser asks the station with the old tag, and the station sends the new `index.html` with the status 200

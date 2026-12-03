# Proposal: spec-text-cleanup

## Why

The spec consolidation of 2026-11 migrated the frozen requirement tables into `openspec/specs/`. Some requirement text from that migration is still mechanical. 34 SHALL lines only repeat the title, 66 titles are cut off with "…" or are one word, and 5 scenarios carry status notes that belong in `openspec/GAPS.md`. A reader cannot see what these requirements demand without the scenarios or the design document. This change writes the text out. The meaning of each requirement stays the same.

## What Changes

- Write a real SHALL sentence for the 34 requirements whose SHALL line is "The system SHALL satisfy this requirement: <title>". The sentence states what the existing scenarios and the `Ref` section of `docs/design` already demand. No new obligation, no removed obligation.
  - FR-PAR-009, FR-PAR-019, FR-COACH-001, FR-COACH-002, FR-COACH-004 to FR-COACH-008, FR-LIVE-005, FR-MOD-002 to FR-MOD-009, FR-NET-001, FR-NET-003, FR-NET-004, FR-NET-006, NFR-USA-001, FR-REP-001, FR-REP-002, FR-SES-008, FR-SES-011, FR-SET-007, FR-SET-008, FR-SHOT-005, FR-SHOT-010 to FR-SHOT-012, FR-UI-007.
- Give complete short titles to the 66 requirements whose title is cut off with "…" or has one word after the id (for example FR-DET-001 "D1", NFR-INST-005 "Linux", FR-DATA-004 "Exports", FR-LIVE-006 "Controls"). The id stays the same (RENAMED).
- Remove the status notes "(not built: …)" and "(not met: …)" from the scenarios of NFR-INST-001, NFR-PORT-001, NFR-PORT-002, NFR-I18N-004 and NFR-MAIN-004. `openspec/GAPS.md` already records their status; the task updates that line.
- The 183 scenarios titled "Behaviour matches the referenced specification" keep their title. OpenSpec 1.16.1 refuses a MODIFIED block that renames a scenario, because it reads the rename as a lost scenario, and it refuses a requirement in both REMOVED and ADDED. The `spec-scenarios-batch` changes kept this title for the same reason. See design.md, D4.

Not a breaking change. No code, test or setting changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

Each listed capability gets a delta with only text changes: MODIFIED for a new SHALL sentence or a removed status note, and RENAMED for a completed title.

- `analysis-parity`: SHALL text of FR-PAR-009 and FR-PAR-019; 4 titles.
- `calibration`: 3 titles.
- `capture`: 4 titles.
- `coach-view`: SHALL text of FR-COACH-001, 002, 004 to 008; 1 title.
- `data-storage`: 1 title.
- `detection`: 6 titles.
- `extensibility`: 3 titles.
- `live-view`: SHALL text of FR-LIVE-005; 3 titles.
- `metrics`: 3 titles.
- `modes`: SHALL text of FR-MOD-002 to 009; 3 titles.
- `network`: SHALL text of FR-NET-001, 003, 004, 006; 1 title.
- `nfr-accuracy`: 3 titles.
- `nfr-i18n`: status note of NFR-I18N-004; 1 title.
- `nfr-installability`: status note of NFR-INST-001; 1 title.
- `nfr-latency`: 4 titles.
- `nfr-maintainability`: status note of NFR-MAIN-004; 1 title.
- `nfr-performance`: 4 titles.
- `nfr-portability`: status notes of NFR-PORT-001 and NFR-PORT-002; 4 titles.
- `nfr-reliability`: 4 titles.
- `nfr-security`: 1 title.
- `nfr-usability`: SHALL text of NFR-USA-001; 1 title.
- `profiles`: 1 title.
- `replay`: SHALL text of FR-REP-001 and FR-REP-002; 1 title.
- `scoring`: 2 titles.
- `sessions`: SHALL text of FR-SES-008 and FR-SES-011; 2 titles.
- `settings`: SHALL text of FR-SET-007 and FR-SET-008; 2 titles.
- `shot-detection`: SHALL text of FR-SHOT-005, 010, 011, 012; 1 title.
- `simulator`: 1 title.
- `ui-general`: SHALL text of FR-UI-007.

## Out of scope

These items need a decision of the project owner first. They are listed in the report of the 2026-12-03 spec review:

- Overlapping requirements: FR-CAP-008 and NFR-REL-003, FR-UI-005 and NFR-I18N-001, FR-NET-001 and NFR-SEC-001, and FR-DATA-006, NFR-REL-006 and FR-SET-009 (backups; two of them use "7" in place of `storage.backups_keep`).
- Titles that conflict with the design documents: NFR-INST-003, NFR-I18N-002 and NFR-PERF-007.
- One term per thing: "disk" and "disc", "shot list" and "shot table".
- The SHALL text of FR-PAR-020 and FR-DET-004 in `could-requirements-backlog`.

## Impact

- `openspec/specs/` (29 capability specs) after the archive, and `openspec/GAPS.md`.
- No code, tests, settings or protocol. Test names keep their ids, so the traceability report does not change.

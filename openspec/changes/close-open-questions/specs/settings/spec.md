## MODIFIED Requirements

### Requirement: FR-SET-010 About and diagnostics (versions, licences, log level, bundle, latency…
The Diagnostics view SHALL have an About section with the versions, the licence with its text, the source of this version (AGPL-3.0-or-later §13), and the third-party licences when installed, and SHALL offer the diagnostics bundle (FR-DATA-008), the log level and the latency test.

Priority: S (Should) · Milestone: M9 · Ref: 14 §11 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a client opens the Diagnostics view (`web/e2e/about.spec.ts`)
- **THEN** the About section shows the station version, "AGPL-3.0-or-later" as a link to `/api/v1/about/license`, and the source link of `Cargo.toml` `repository`, or the advice to ask the operator when the build names none

#### Scenario: About routes
- **WHEN** a client requests `GET /api/v1/about`, `/api/v1/about/license` and `/api/v1/about/third-party` (`crates/oosst-station/tests/about.rs`)
- **THEN** the about data has the version, the core version, the library schema, the licence and the repository `https://github.com/KajbaM/oosst` (`21` A-REL-1), the licence text is the AGPL, and the third-party text answers 200 only when the installation has `THIRD_PARTY_LICENSES.txt`, else 404

#### Scenario: Log level applies at once
- **WHEN** the owner changes `station.log_level` from `info` to `debug` in the Station settings form or with `PATCH /api/v1/settings/app` (`crates/oosst-station/tests/about.rs`)
- **THEN** the station diagnostics show `log_level` `debug` at once, without a restart (apply `live`)

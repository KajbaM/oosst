## ADDED Requirements

### Requirement: FR-DATA-008 Diagnostics bundle export
The owner SHALL download a diagnostics bundle: one JSON file with the station diagnostics, the about data (versions, licence) and the app and camera settings.

Priority: S (Should) · Milestone: M9 · Ref: 14 §11 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the owner requests `GET /api/v1/diagnostics/bundle` (`crates/oosst-station/tests/about.rs`), or clicks "Download diagnostics bundle" in the Diagnostics view (`web/e2e/about.spec.ts`)
- **THEN** the download `oosst-diagnostics.json` has `schema` `oosst.diagnostics_bundle.v1`, the about data with the licence, the station diagnostics and the app settings; the route is an owner route

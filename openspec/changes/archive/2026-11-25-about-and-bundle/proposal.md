# Proposal

## Why

FR-SET-010 (About and diagnostics) and FR-DATA-008 (diagnostics bundle) were open M9 ids of the umbrella. AGPL-3.0-or-later §13 needs the About page with the licence and the source of the running version before the first release (`openspec/GAPS.md`).

## What Changes

- Station routes `GET /api/v1/about`, `/about/license` (built-in licence text), `/about/third-party` (the installed `THIRD_PARTY_LICENSES.txt`) and `/diagnostics/bundle` (owner) in `crates/oosst-station/src/about_api.rs`.
- The Diagnostics view gets an About section and a "Download diagnostics bundle" button for the owner.
- The source link comes from `Cargo.toml` `repository`; it is not set yet, so the About section tells the user to ask the operator (`docs/21` A-REL-1, owner question).
- Not done: the log level control and the latency test of FR-SET-010 (FR-TOOL-005) stay in `openspec/GAPS.md`.
- FR-SET-010 and FR-DATA-008 move from the `m9-hardening-release` umbrella to the main specs.

## Capabilities

### New Capabilities

None. `settings` and `data-storage` get the requirements (ADDED).

## Impact

Station `about_api.rs`, `access.rs`, `main.rs`; web `AboutSection.tsx`, `DiagnosticsView.tsx`, `App.tsx`, `i18n.ts`; tests; `docs/17`, `docs/21`.

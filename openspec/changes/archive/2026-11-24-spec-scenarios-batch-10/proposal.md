# Proposal

## Why

34 requirements still have the migration placeholder scenario ("the result satisfies the requirement text above"), so they cannot be checked (spec-consolidation phase 2, NFR-MAIN-005). This batch replaces the placeholders of 9 requirements of different capabilities with concrete requirement text and scenarios that the existing tests and code show. The scenarios use the values that the tests check.

## What Changes

- Concrete requirement text and scenarios for these requirements:
  - `nfr-data-compat`: NFR-DATA-002;
  - `nfr-usability`: NFR-USA-004, NFR-USA-005;
  - `nfr-installability`: NFR-INST-003;
  - `nfr-security`: NFR-SEC-003;
  - `nfr-maintainability`: NFR-MAIN-005;
  - `nfr-portability`: NFR-PORT-005;
  - `network`: FR-NET-008;
  - `scoring`: FR-SCO-009.
- The placeholder scenario keeps its name (an OpenSpec MODIFIED block cannot drop a scenario) with concrete WHEN and THEN lines. These requirements had no other scenario.
- Each new scenario names its test file. The tests are in:
  - `crates/oosst-core/src/stream/tests.rs`, `display_palette_tests.rs`, `time_colors.rs`;
  - `crates/oosst-station/src/history/tests.rs`, `history/backups.rs`, `history/correction.rs`, `history/recalibration.rs`, `session_actor/tests.rs`, `security.rs`, `access.rs`, `app_settings.rs`, `presets_api_tests.rs`, `ws_lan_tests.rs`;
  - `crates/oosst-station/tests/session_archive.rs`, `calibration_wizard.rs` (with `start_with_default_library` of `tests/common/mod.rs`), `shooters_api.rs`, `settings_transfer.rs`, `data_page.rs`;
  - `xtask/src/placeholders.rs`, `xtask/src/settings_check.rs`;
  - `web/src/themeTokens.test.ts`, `web/src/TraceColorEditor.test.ts`, `web/src/deviceBanners.test.ts`;
  - `web/e2e/csp.spec.ts`, `web/e2e/ui.spec.ts`;
  - the `openspec` job of `.github/workflows/ci.yml`.
- These requirements keep their placeholder:
  - NFR-I18N-002 (locale-aware number and date formats, metric units): no test checks a locale format. The UI formats dates with `toLocaleString` and numbers with a fixed decimal point, and no test checks the units.
  - NFR-I18N-003 (a new language needs only a catalogue file): the `en` catalogue is an object in `web/src/i18n.ts`, and the UI has no language selection. No test adds a language. The catalogue tests (`web/src/i18nCatalogue.test.ts`) prove NFR-I18N-001, not this requirement.
- These parts of the requirement text are not implemented or not tested. No scenario covers them:
  - NFR-DATA-002: no test imports a `.oosst` file of an older schema version. The scenario uses the version-1 library fixture, which has the same schema and migrations (`archive::check_file` calls `schema::migrate`).
  - NFR-USA-005: no test checks the next-step text of the other refused-file messages ("Select a .oosst file that the History Export menu made", "Export the session again from History"). The tests check only the status 400.
  - NFR-INST-003: the portable mode and the Windows location `%LOCALAPPDATA%\OOSST\` are not implemented (`16` §2). Windows is deferred (Q-PLAT-2).
  - NFR-PORT-005: the tests run on Linux only; the Windows CI job does not block (Q-PLAT-2). The browser-only analysis mode is not implemented.
  - FR-NET-008: no test checks that each route of `17` §4 exists. `17` §4.3 lists `DELETE` for shooters and equipment as not implemented.
  - FR-SCO-009: no test checks the startup recompute of the sessions whose `computed_with` differs (`crates/oosst-station/src/history/mod.rs`). No code starts the recompute job after a change of the scoring mode.
- `LIMIT` in `xtask/src/placeholders.rs` goes from 34 to 25.

No behaviour change.

## Findings

These findings do not change a test or a tolerance. They need a human decision or a later change.

- NFR-USA-004: `web/src/themeTokens.test.ts` checks 6 text token pairs for 4.5:1. WCAG 2.1 AA also needs 3:1 for UI components and graphics (1.4.11). No test checks that, and no test checks a text colour that is not one of the 6 tokens. `web/e2e/accessibility.spec.ts` checks the accessible names and the focus ring, but not the contrast. No test checks the safe palette in the History overlay; the tests cover the trace colour modes only.
- NFR-USA-005: the tests check that a message contains "newer station", not the full text "Install a newer station. No changes made".
- NFR-INST-003: the station keeps its settings in `$XDG_CONFIG_HOME/oosst/`, not in the data directory (`16` §2 implementation note). This differs from "all data in one data directory".
- NFR-SEC-003: the tests check the validation of selected routes (shooters, settings patch, preset import, settings import). No test checks that each API route validates its input against a schema.
- NFR-MAIN-005: no check makes sure that a pull request with a behaviour change also changes the spec. The CI checks only the sync of the settings schema with appendix A, the command permissions with `17` §3.7, the OpenSpec validation and the placeholder ratchet.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-data-compat`, `nfr-usability`, `nfr-installability`, `nfr-security`, `nfr-maintainability`, `nfr-portability`, `network`, `scoring`: the requirements above (MODIFIED).

## Impact

- `openspec/specs/` (after the archive) and `xtask/src/placeholders.rs`. No code change.

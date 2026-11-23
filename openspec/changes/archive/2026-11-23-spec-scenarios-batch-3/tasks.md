# Tasks

## 1. Scenarios

- [x] 1.1 Write the MODIFIED blocks from the code and the tests (`crates/oosst-station/src/history/tests.rs`, `history/schema.rs`, `tests/crash_recovery.rs`, `session_actor/tests.rs`, `session_actor/tests_storage.rs`, `crates/oosst-core/src/stream/tests.rs`, `metrics/registry_tests.rs`, `crates/oosst-station/src/sources.rs`, `protocol.rs`, `ws_tests.rs`, `cli.rs`, `tray.rs`, `permissions.rs`, `camera/luma.rs`, `camera/platform_other.rs`, `xtask/src/main.rs`, `xtask/src/crosscheck.rs`, `web/src/settingFields.test.ts`, `settingsCoverage.test.ts`, `i18nCatalogue.test.ts`, `web/e2e/settings.spec.ts`, `devices.spec.ts` E2E-08, `audio.spec.ts`, `live.spec.ts`, `ui.spec.ts`). Verify: `openspec validate --all --strict`.
- [x] 1.2 Lower `LIMIT` to 141. Verify: `cargo xtask placeholders` lists 141.

## Workflow follow-up

- Archive this change with `/opsx:archive`.

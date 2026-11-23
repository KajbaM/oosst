# Tasks

## 1. Scenarios

- [x] 1.1 Write the MODIFIED blocks from the code, the tests and CI (`crates/oosst-station/src/network.rs`, `ws_lan_tests.rs`, `access.rs`, `mdns.rs`, `pairing_tests.rs`, `pairing_revoke_tests.rs`, `hub_tests.rs`, `history/archive.rs`, `history/backups.rs`, `data_api.rs`, `tests/crash_recovery.rs`, `tests/soak.rs`, `tests/device_recovery.rs`, `tests/session_archive.rs`, `tests/settings_transfer.rs`, `tests/data_page.rs`, `history/tests.rs`, `crates/oosst-core/src/lib.rs`, `display.rs`, `display_palette_tests.rs`, `crates/oosst-wasm/tests/crosscheck.rs`, `clippy.toml`, `xtask/src/main.rs`, `defaults_check.rs`, `crosscheck.rs`, `.github/workflows/ci.yml`, `nightly.yml`, `web/src/ShotSummary.css`, `shortcuts.ts`, `styles.css`, `web/e2e/ui.spec.ts`, `accessibility.spec.ts`, `responsive.spec.ts`, `help.spec.ts`, `dataPage.spec.ts`, `live.spec.ts` E2E-03). Verify: `openspec validate --all --strict`.
- [x] 1.2 Lower `LIMIT` to 94. Verify: `cargo xtask placeholders` lists 94.

## Workflow follow-up

- Archive this change with `/opsx:archive`.

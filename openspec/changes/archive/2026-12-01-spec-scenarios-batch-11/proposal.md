## Why
Six requirements still have the migration placeholder scenario. `spec-consolidation` task 2.2 needs the counter at 0, and task 3.1 waits for it. The owner decided Q-I18N-2 on 2026-12-01: keep the current number and date formats.

## What Changes
- Write concrete scenarios for NFR-I18N-002, NFR-I18N-004, NFR-INST-001, NFR-MAIN-004, NFR-PORT-001 and NFR-PORT-002.
- Add the tests `nfr_i18n_002_scores_keep_the_dot_decimal_point_in_every_locale`, `nfr_main_004_ci_runs_every_gate_on_windows_and_linux_for_pull_requests` and `nfr_port_001_deb_needs_glibc_2_35_only`.
- A scenario for behaviour that is not built names its gap; `openspec/GAPS.md` lists it (design decision 3 of `spec-consolidation`).
- Close Q-I18N-2 in docs/21.

## Impact
Capabilities: nfr-i18n, nfr-installability, nfr-maintainability, nfr-portability. No product code changes.

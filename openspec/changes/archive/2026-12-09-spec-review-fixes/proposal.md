# Proposal: spec-review-fixes

## Why

The spec review of 2026-12-03 (`spec-text-cleanup`, proposal "Out of scope") found requirements that state the same behaviour twice, a hard-coded backup count, three titles that conflict with the design documents, and two terms with two names each. The project owner approved the fixes on 2026-12-03, before the public release.

## What Changes

- Overlaps: each pair keeps both ids (the archive coverage check needs them), but one requirement gives the full behaviour and the other points to it.
  - NFR-REL-003 points to FR-CAP-008 (disconnect detection and recovery).
  - FR-UI-005 points to NFR-I18N-001 (the catalogue rules).
  - NFR-SEC-001 points to FR-NET-001 (the binding).
  - NFR-REL-006 and FR-SET-009 point to FR-DATA-006 (automatic backups).
- Backups: no requirement text has the count 7. The count is `storage.backups_keep` (default 7). The titles of FR-DATA-006 and NFR-REL-006 lose "(7 kept)".
- Titles that conflict with the design documents:
  - NFR-INST-003: the settings files are in the OS settings folder (docs/16 §2), so the title names the library and its backups only. This closes the batch-10 item of `openspec/GAPS.md`.
  - NFR-I18N-002: numbers keep the dot decimal point in every locale (docs/21 Q-I18N-2), so the title does not say "locale-aware number formats".
  - NFR-PERF-007: a session opens in History, not in a "Replay" view.
- One term per thing:
  - "disc" for the round black area of the target (docs/01 glossary, docs/08). "disk" stays only for storage ("disk space", "disk full").
  - "shot table" for the table of shots (docs/13). The accessible name of the table and the History hint change from "Shot list" to "Shot table".

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-reliability`: NFR-REL-003, NFR-REL-006.
- `ui-general`: FR-UI-005 and the shot table term.
- `nfr-security`: NFR-SEC-001.
- `data-storage`: FR-DATA-006 (title).
- `settings`: FR-SET-009.
- `nfr-installability`: NFR-INST-003.
- `nfr-i18n`: NFR-I18N-002 (title).
- `nfr-performance`: NFR-PERF-007.
- `detection`, `nfr-accuracy`: "disc".
- `replay`, `sessions`: "shot table".

## Impact

- `openspec/specs/` (text only; no behaviour change).
- UI strings in `web/src/i18n.ts` (the "disc" term, "Shot table") and the station message "Detected black disc …" (`crates/oosst-station/src/camera/platform.rs`), with the tests that read them.
- No protocol, settings, storage or schema change.

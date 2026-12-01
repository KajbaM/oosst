# Proposal

## Why

`oosst-spec/docs/21` has many items with the status Open or Verify. Most of them have a default that the code implements and the tests check. The project owner reviewed the items of sections 1, 2, 7, 8, 9 and 10 on 2026-11-27, one at a time. This change records the decisions.

## What Changes

- `21`: 33 items get the status Closed, because the owner accepted the default: Q-MET-1 to Q-MET-4, Q-DATA-2, Q-DATA-3, Q-DATA-4, Q-DATA-6, Q-DATA-10, Q-SIM-1 to Q-SIM-4, Q-SES-2, Q-SES-3, Q-MOD-4 to Q-MOD-7, Q-MOD-9, Q-MOD-13, Q-CAL-1, Q-TRK-5, Q-DET-2, Q-SHOT-3, Q-SHOT-6, Q-SCO-5, Q-CAP-5, A-RDY-1 to A-RDY-4, A-I18N-1, A-PORT-1.
- `21`: Q-DATA-4 notes that the software has no release yet. A later cleanup can remove the version-1 read path and the old migrations.
- `21`: three items get the status Decided. A separate change implements each decision:
  - Q-UX-2: "OOSST default" is the only trace colour preset. The "classic" preset is removed (`remove-classic-trace-preset`).
  - Q-PAR-1: the "ballistic lead coefficient" is the time from the click to the pellet exit. `shot.delay_us.<fire_mode>` models it. `shot.velocity_lead_ms` and FR-PAR-013 are removed (`remove-velocity-lead`).
  - Q-DATA-12: the import conflict prompt offers Replace, Copy or Cancel (`import-as-copy`).
- A-REL-1: the workspace `Cargo.toml` gets `repository = "https://github.com/KajbaM/oosst"`. The About section shows this source link (FR-SET-010). The status is Closed.
- `21` Q-DATA-9 stays Open. Its text now states what the station does: it rewrites the stored `aim.v1` chunks in place, which is different from `16` §6.
- `21`: the status list defines Decided and Closed.
- These items stay Open or Verify at the owner's request: Q-UX-1, Q-DATA-5, Q-DATA-7, Q-DATA-9, Q-DATA-11, Q-SES-1, Q-MOD-8, Q-MOD-11, Q-MOD-12, Q-CAL-2, Q-TRK-1 to Q-TRK-4, Q-DET-3, Q-DET-4, Q-SHOT-5, A-DISP-1, A-DISP-2. The items that need real hardware or recorded data are not part of this review.

No requirement changes. The only behaviour change is the source link in the About section.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `settings`: the FR-SET-010 About route scenario checks the repository link.

## Impact

- `oosst-spec/docs/21-open-questions-and-assumptions.md`
- `Cargo.toml`, the `Cargo.toml` of every workspace crate (`repository.workspace = true`; a build that `cargo xtask` starts sees the xtask package variables), `crates/oosst-station/tests/about.rs`

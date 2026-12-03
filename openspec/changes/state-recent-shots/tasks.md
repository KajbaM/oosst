# Tasks

The change has two pull requests, each at or below about 800 changed lines. Pull request A adds the revision and the UI shot list while `state` still carries all shots, so each step is safe alone. Pull request B bounds `state`.

## 1. Pull request A: the revision on the station (design D2, D3)

- [ ] 1.1 Write the actor test `fr_net_010_shot_messages_rebuild_the_full_list`: a scripted session with 25 shots, a late shot, a follow-through update, a correction (FR-CAL-014), a deletion and a metrics patch. A test client applies each `shot.*` message by the design D4 rules. After each command its list and revision equal the snapshot. The test fails before 1.2 and 1.3.
- [ ] 1.2 Add `shots_offset` and `shots_revision` (serde defaults) to `Snapshot`. Add `ShotEvent` (flattened shot, `shots_revision`, `index` for `shot.created`). Send every `shot.*` message through one method that increments the revision. Add `shots_revision` to `shot.metrics_patch`.
- [ ] 1.3 Send `shot.updated` for each shot that the placement correction moves. Check the other paths that change `snapshot.shots` (design D3). Verify: 1.1 passes; `cargo test -p oosst-station`.
- [ ] 1.4 Test that a stored snapshot without the new fields loads with 0, and that a recovered session keeps its revision. Verify: `cargo test -p oosst-station history`.

## 2. Pull request A: the UI shot list (design D4)

- [ ] 2.1 Write vitest tests for `web/src/liveShots.ts`, one for each D4 rule: load, `state` with the same, a higher and a lower revision, `state` with an offset larger than the list, `shot.created` at `index`, `shot.updated` by `id` after a renumbering, `shot.metrics_patch`, a missed revision, another session, a `gap`, and one load at a time.
- [ ] 2.2 Write `web/src/liveShots.ts` and the new fields in `web/src/types.ts`. Verify: 2.1 passes.
- [ ] 2.3 Use `liveShots` in `App.tsx`: `acceptSnapshot`, the `shot.*` handlers, `gap`. Keep `snapshot.shots` as the full list for the components. Verify: `npm --prefix web test`, `npm --prefix web run e2e` (all files), `cargo xtask web`.

## 3. Pull request B: the bounded `state` (design D1)

- [ ] 3.1 Write the tests `fr_net_010_state_carries_the_last_20_shots` (25 shots: 20 shots, `shots_offset` 5) and `fr_net_010_rest_session_keeps_all_shots` (25 shots, offset 0, the same revision as `state`). Add a `welcome` and a `snapshot` reply case. The tests fail before 3.2.
- [ ] 3.2 Bound the wire form in `publish_state` (design D1, constant `STATE_SHOTS` = 20). Verify: 3.1 passes; `cargo xtask ci`.
- [ ] 3.3 Run the e2e tests with long sessions (History, coach, shot table, report, export) and the full e2e suite. Verify: `npm --prefix web run e2e` passes with no changed expectation.

## 4. Documentation and measurement

- [ ] 4.1 Update docs/17 §3.4 (fields `shots_offset`, `shots_revision`, the client rule) and §3.6 (`shots_revision` and `index` in the `shot` messages). Add a "Changed" entry to `CHANGELOG.md` for client authors. Verify: `cargo xtask links`, `openspec validate --all --strict`.
- [ ] 4.2 Measure the size of a `state` message at 900 shots before and after (a release build, the soak scenario). Write the values in `openspec/GAPS.md` ("Soak").
- [ ] 4.3 Run the 2 h soak (`OOSST_SOAK_SECONDS=7200`) on a host that is not in the low-power profile, or read the next nightly run. Write the result in `openspec/GAPS.md`. If the growth is still at or above 50 MB, write the next step there (proposal, "Out of scope").

## Workflow follow-up

- The project owner approves this change before the implementation starts (after the release 0.8.0).
- Archive the change after both pull requests are merged.

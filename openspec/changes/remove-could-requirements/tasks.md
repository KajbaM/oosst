# Tasks

## 1. Archive id check

- [ ] 1.1 Write the test first: an archived id that docs/design/21 §12 lists as removed passes the check, and an archived id that is in no spec and not in §12 still fails. Then change `xtask/src/archive_ids.rs`. Verify: the xtask tests pass.

## 2. Settings and code

- [ ] 2.1 Write the tests first: a stored settings file with `lens.k1`, `lens.focal_px`, `d4.enabled`, `network.https` or `detector.primary = "D4"` loads after the migration, and the migration counts and logs each removed key (A10). Then remove the keys and the `D4` value, and regenerate the settings schema. Verify: `cargo xtask ci` and `cargo xtask web` pass.
- [ ] 2.2 Remove `LensCorrection` and the D4 slots of the fusion, with their tests. Verify: `cargo xtask ci` and the Windows clippy pass.

## 3. Documents

- [ ] 3.1 Remove the text of FR-PAR-020, FR-CAL-008, FR-DET-004 and FR-NET-007 from docs/design 03, 08, 10, 11, 13, 15 and 17, and their entries in `openspec/GAPS.md`. Verify: `cargo xtask links` and `openspec validate --all --strict` pass.

## 4. Close

- [ ] 4.1 Delete the delta specs of this change, then run `cargo xtask ci`, `cargo xtask web` and the full e2e suite. Verify: all pass, except the flakes that `openspec/GAPS.md` lists. Archive with `openspec archive remove-could-requirements --skip-specs`.

# Tasks: settings-survive-power-cut

- [x] 1.1 Write the settings files and the hub files with one function that syncs the data before the rename. Verify: the `nfr_rel_009` tests of `stored_file.rs` pass.
- [x] 1.2 Keep a damaged file at the first save and let the save pass. Verify: the `nfr_rel_009` tests of `camera/platform.rs`, `app_settings.rs` and `hub_pairing.rs` pass. A real station with an empty camera settings file answers 200 to `PUT /api/v1/settings/trace` (before: 400).
- [x] 1.3 Do not hold the lock of the camera settings during the disk write. Verify: `nfr_rel_009_a_slow_save_does_not_stop_a_reader` passes.
- [x] 1.4 Update the banner text, docs/14 §10 and the troubleshooting page. Verify: vitest and `cargo xtask links` pass.

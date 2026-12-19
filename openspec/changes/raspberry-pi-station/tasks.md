# Tasks

## 1. Speed test

- [ ] 1.1 Cross-compile the station for `aarch64-unknown-linux-gnu`. On a Raspberry Pi 4 (4 GB, with a fan), run `cargo bench -p oosst-core` and a 30 min soak at 60 and 100 fps, MJPEG and YUYV 640×480. Write the results into the task notes. Verify: the owner accepts the NFR-PERF-010 targets or changes them.

## 2. Build and CI

- [ ] 2.1 Write the test first: `xtask package` names the arm64 `.deb` and the aarch64 `.tar.gz` (NFR-INST-009). Then add the arm64 target to `xtask package`. Verify: `cargo xtask ci` passes.
- [x] 2.2 Add the CI job `rust-arm64` on `ubuntu-24.04-arm`: the Rust gates and the golden replay. Verify: the job passes, and the golden results are equal to x86-64 (NFR-PORT-006).
  - Result (2026-12-19, run 50539233488): the job passed on `ubuntu-24.04-arm`. `xtask golden` gave "1 datasets pass". The wasm32 and native hashes of the cross-check on arm64 are the same as on x86-64 (for example `metrics=5b0270d383482473`), so the core gives bit-equal results on both architectures. The first run found one arm64 clippy error: a `c_char` cast in `camera/v4l2.rs`.
- [ ] 2.3 Add the arm64 packages to `release.yml`. Verify: a release candidate run makes both files, with a line for each in `SHA256SUMS`.

## 3. Raspberry Pi image

- [ ] 3.0 Get the owner decision on Q-PI-4 (owner role on a headless station). If the owner chooses the owner key, write the FR-NET-003 delta spec and its tests first. Verify: `openspec validate --all --strict` passes.
- [ ] 3.1 Add `packaging/rpi-image/` with the `rpi-image-gen` configuration, the systemd unit and the first-start script (`oosst-firstboot.toml`). Verify: the image starts on a Raspberry Pi 4, and a tablet pairs and shows the live view (NFR-INST-010).
- [ ] 3.2 Build the image in `release.yml` and in Nightly. Verify: the release has `oosst-<version>-rpi-arm64.img.xz` with its `.sha256` file.

## 4. Documents

- [ ] 4.1 Add the Raspberry Pi set-up to `docs/user/install/` and the hardware (Raspberry Pi 4 or 5, fan, USB camera, power supply) to `docs/design/06`. Verify: `cargo xtask links` passes.
- [x] 4.2 Add Q-PI-1 to Q-PI-4 to `docs/design/21`, and the milestone that the owner chooses to `docs/design/20`. Verify: `openspec validate --all --strict` passes.
  - Done 2026-12-19. The project owner chose the order: the Raspberry Pi station before the multi-station hub, and both before M10. The Raspberry Pi station is M9.1 in docs/20. Q-PI-4 is still open.

## 5. Close

- [ ] 5.1 Run the 2 h soak at 60 fps on the Raspberry Pi 4 and the release checklist rows for the image. Verify: all pass. Archive the change, then delete its archive folder.

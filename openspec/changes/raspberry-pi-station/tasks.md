# Tasks

## 1. Speed test

- [ ] 1.1 Cross-compile the station for `aarch64-unknown-linux-gnu`. On a Raspberry Pi 4 (4 GB, with a fan), run `cargo bench -p oosst-core` and a 30 min soak at 60 and 100 fps, MJPEG and YUYV 640×480. Write the results into the task notes. Verify: the owner accepts the NFR-PERF-010 targets or changes them.
  - Decision (2026-12-20, project owner): the targets stay. A real-camera soak is the acceptance test, and the simulated soak uses a frame loop (design decision 8, task 1.2).
  - Results (2026-12-20, Raspberry Pi 4 Model B 4 GB, Raspberry Pi OS Lite 64-bit (trixie), release build on the Pi). Not done: the soaks fail (see `openspec/GAPS.md`, Soak), and the owner decides about NFR-PERF-010.
    - `cargo bench -p oosst-core` (15.5 min, 63 °C, no throttling): MJPEG decode and track 4.33 ms each frame at 640×480; cascade track 1.56 ms; MJPEG 640×480 decode 2.72 ms; YUYV luma 0.63 ms; acquire (full frame) 3.10 ms.
    - USB 2 camera 32e6:9221: MJPEG 640×480 delivers 100 fps; YUYV 640×480 delivers only about 30 fps (USB 2 bandwidth); no GREY format.
    - USB 3 camera 1bcf:0b31 (5000 Mbit/s): MJPEG 1920×1080, 1280×720 and 640×480 deliver 120 fps; YUYV 1920×1080 60 fps and 1280×720 120 fps. With the station, MJPEG 1920×1080 processed about 41 fps of 120 (23.9 ms each frame), so the Raspberry Pi 4 cannot process 1080p at the camera rate. The project owner tested tracking in 1280×720 with a target: "works nice with 720p".
    - The test found the frame rate bug of `camera-mode-frame-rate` (FR-CAP-002): a mode below the default rate of the camera ran at the default rate.
    - 30 min soaks: 60 fps 2 drops, 100 fps 2285 drops; the simulated camera is the limit (two `sim-render` threads at about 92 % CPU each).
- [ ] 1.2 Write the real-camera soak (`nfr_perf_010_real_camera_soak_has_no_pipeline_drops`, `OOSST_SOAK_CAMERA`, `OOSST_SOAK_CAMERA_MODE`). On a Raspberry Pi 4 with a USB camera and a target in view, run it for 30 min at 640×480 MJPEG 60 fps and at 640×480 YUYV 100 fps or more. Run the simulated soak with the frame loop for 30 min at 60 fps. Verify: each run passes (NFR-PERF-010), and the results are in the task notes.
  - Progress (2026-12-20): the soak test is written. The simulated soak with the frame loop at MJPEG 60 fps has 0 drops and fails only the aim count check, and the soak at YUYV 100 fps has 32 drops (`openspec/GAPS.md`, Soak). The real-camera runs need the target card in view of the camera of the Raspberry Pi.
  - Progress (2026-12-24): the simulated soak at YUYV 100 fps passes all checks (0 drops of 185635 frames), and at MJPEG 60 fps it has 0 drops and fails only the aim count check (`openspec/GAPS.md`, Soak).

## 2. Build and CI

- [x] 2.1 Write the test first: `xtask package` names the arm64 `.deb` and the aarch64 `.tar.gz` (NFR-INST-009). Then add the arm64 target to `xtask package`. Verify: `cargo xtask ci` passes.
  - Result (2026-12-20): `nfr_inst_009_arm64_package_names` passes, and `cargo xtask ci` passes. The release dry run of PR #194 (run 50550268292, job `build-linux-arm64` on `ubuntu-22.04-arm`) made `oosst-0.8.5-linux-aarch64.tar.gz` and `oosst_0.8.5_arm64.deb` (`Architecture: arm64`, `Depends: libc6 (>= 2.35)`). The binary needs `GLIBC_2.34` at most, so it runs on Raspberry Pi OS 12 (glibc 2.36).
- [x] 2.2 Add the CI job `rust-arm64` on `ubuntu-24.04-arm`: the Rust gates and the golden replay. Verify: the job passes, and the golden results are equal to x86-64 (NFR-PORT-006).
  - Result (2026-12-19, run 50539233488): the job passed on `ubuntu-24.04-arm`. `xtask golden` gave "1 datasets pass". The wasm32 and native hashes of the cross-check on arm64 are the same as on x86-64 (for example `metrics=5b0270d383482473`), so the core gives bit-equal results on both architectures. The first run found one arm64 clippy error: a `c_char` cast in `camera/v4l2.rs`.
- [x] 2.3 Add the arm64 packages to `release.yml`. Verify: a release candidate run makes both files, with a line for each in `SHA256SUMS`.
  - Status (2026-12-20): the release dry run of PR #194 made both files, and the `SHA256SUMS` of the job has a line for each (`sha256sum --check` passes). Not done yet: `publish-draft` appends these lines to the one `SHA256SUMS` only on a tag. Tick this task after the next release candidate.
  - Result (2026-12-20): the pre-release `v0.8.6` (release run 50633865139) has `oosst-0.8.6-linux-aarch64.tar.gz` and `oosst_0.8.6_arm64.deb`, and its one `SHA256SUMS` has a line for each.

## 3. Raspberry Pi image

- [x] 3.0 Get the owner decision on Q-PI-4 (owner role on a headless station). If the owner chooses the owner key, write the FR-NET-003 delta spec and its tests first. Verify: `openspec validate --all --strict` passes.
  - Result (2026-12-20): the owner chose a simple set-up through the web interface (design decision 6): `--headless`, the owner claim of `network.owner_claim_minutes`, `reset-owner`, library version 12 and the screen "Set up this station". The FR-NET-003 delta has the claim scenarios. The tests `fr_net_003_*` of `pairing_claim_tests.rs`, `paired_clients.rs`, `cli.rs`, `history/tests.rs` and `ClaimPage.test.ts`, and `nfr_inst_010_*` of `cli.rs`, `headless.rs` and `xtask/src/package.rs`, pass. `openspec validate --all --strict` passes. The `.deb` has the systemd unit `oosst.service` (design decision 7).
- [ ] 3.1 Add `packaging/rpi-image/` with the `rpi-image-gen` configuration, the systemd unit and the first-start script (`oosst-firstboot.toml`). Verify: the image starts on a Raspberry Pi 4, and a tablet pairs and shows the live view (NFR-INST-010).
  - Status (2026-12-20): the systemd unit (`packaging/linux/oosst.service`, in the `.deb`) and `--headless` are ready for the image. The image enables the unit. Not done: the `rpi-image-gen` configuration, `oosst-firstboot.toml` and the test on a Raspberry Pi 4.
  - Progress (2026-12-22): the station reads `oosst-firstboot.toml` (`--headless --firstboot`, docs/17 §2), and `oosst.service` names the file on the boot partition. Tests: `nfr_inst_010_first_boot_file_sets_the_lane_once`, `nfr_inst_010_first_boot_file_is_optional`, `nfr_inst_010_a_refused_first_boot_file_keeps_lan_access` and `nfr_inst_010_firstboot_needs_headless`. Not done: the `rpi-image-gen` configuration and the test on a Raspberry Pi 4.
  - Progress (2026-12-22): `packaging/rpi-image/` has the `rpi-image-gen` configuration, the content checks (`check.sh`) and a start test in QEMU (`boot-test.sh`). The start test found one fault: `rpi-preseed` writes the host name of Raspberry Pi Imager to `/etc/hostname` only, so `<host name>.local` did not answer at the first start. A drop-in of `rpi-preseed.service` now also sets the running name. Not done: the test on a Raspberry Pi 4 (Wi-Fi, camera, Raspberry Pi kernel, tablet).
- [x] 3.2 Build the image in `release.yml` and in Nightly. Verify: the release has `oosst-<version>-rpi-arm64.img.xz` with its `.sha256` file.
  - Progress (2026-12-22): `release.yml` has the job `build-rpi-image` and `nightly.yml` has the job `rpi-image`. Test: `nfr_inst_010_release_and_nightly_build_the_rpi_image`. Not done: the check of a release.
  - Result (2027-01-01): the release 0.9.0 has `oosst-0.9.0-rpi-arm64.img.xz` and `oosst-0.9.0-rpi-arm64.img.xz.sha256`.

## 4. Documents

- [ ] 4.1 Add the Raspberry Pi set-up to `docs/user/install/` and the hardware (Raspberry Pi 4 or 5, fan, USB camera, power supply) to `docs/design/06`. Verify: `cargo xtask links` passes.
  - Partly done (2026-12-19): `docs/user/install/raspberry-pi.md` describes the `.deb` on Raspberry Pi OS with desktop, and docs/06 has HW-PC-07. The headless set-up with the image follows task 3.1 and Q-PI-4.
  - 2026-12-20: the page has the section "Raspberry Pi without a screen" (the `.deb` on Raspberry Pi OS Lite, `systemctl enable --now oosst`, "Set up this station", `reset-owner`). The image set-up follows task 3.1.
  - 2026-12-22: the page starts with the section "The ready image". The task closes with the test on a Raspberry Pi 4 (task 3.1).
- [x] 4.2 Add Q-PI-1 to Q-PI-4 to `docs/design/21`, and the milestone that the owner chooses to `docs/design/20`. Verify: `openspec validate --all --strict` passes.
  - Done 2026-12-19. The project owner chose the order: the Raspberry Pi station before the multi-station hub, and both before M10. The Raspberry Pi station is M9.1 in docs/20. Q-PI-4 is still open.

## 5. Close

- [ ] 5.1 Run the 2 h soak at 60 fps on the Raspberry Pi 4 and the release checklist rows for the image. Verify: all pass. Archive the change, then delete its archive folder.

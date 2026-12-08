# Tasks

## 1. Design

- [x] 1.1 Write the design: the Windows API crates (`windows` or `nokhwa`/`cpal` backends), the adapter boundaries, the threading model (A4), and the ADR. Verify: review.
  - Draft (2026-12-01): `design.md` and ADR-019 (Proposed). The project owner approved ADR-019 on 2026-12-04; it is Accepted.
- [ ] 1.2 Set up the local Windows test loop (design decision 8): `mingw-w64` for the cross clippy and link, Wine for test smoke runs, and a VM script in `tools/vm/` for Windows 10 22H2 and Windows 11, with USB passthrough of the camera and the microphone. Verify: the cross clippy passes; both VMs run `cargo xtask ci`.
  - Progress (2026-12-01): `tools/vm/` has `vm.sh` (create, install, run, git-serve), the udev rule for the USB camera, `guest-setup.ps1` and a README. Both VMs boot their ISO (headless check; Windows 11 with Secure Boot and `swtpm`). With `mingw-w64`, `cargo build --target x86_64-pc-windows-gnu -p oosst-station` links, and the `.exe` runs under Wine: `--version` works and the log shows the Windows folders of task 3.1. Progress (2026-12-02): the owner installed Windows 10 and Windows 11 and ran `guest-setup.ps1` in both VMs (`irm | iex` from a host HTTP server, so the execution policy does not apply). Fixes found in the Windows 10 VM: LLVM 18.1.8 for `bindgen` 0.71 (libclang 22 makes opaque structs), and the `locations` and `calibration_wizard` tests now set `APPDATA` and `LOCALAPPDATA`.
  - Progress (2026-12-02): `cargo xtask ci` passes in the Windows 10 VM (commit e08685b). In the Windows 10 VM `cargo xtask web` passes (77 files, 288 tests), and the e2e suite gives 176 passed, 1 flaky failure (FR-CAL-006 tap test, passes 27 of 27 alone), 1 skipped (openspec/GAPS.md). The guest also needs the Playwright Chromium. Open: `cargo xtask ci` and the e2e suite in the Windows 11 VM.

## 2. Adapters

- [x] 2.0 Write the tests first for `camera/mf_model.rs` (formats, USB identity from the symbolic link, exposure log2 units, QPC time units, the control table), then implement it. Verify: the tests pass in the Linux `cargo test`.
  - Result (2026-12-04): `camera/mf_model.rs` with 19 tests in `mf_model_tests.rs`: subtypes to FourCC, USB identity and camera id, exposure log2 units, the KS control table, the model descriptions and the KS writes, 100 ns and QPC time. `nodes.rs` compiles on Windows too, so both adapters use one id format. docs/21 has a Windows note in Q-CAP-1 and the assumption A-CAP-1. The tests pass in the Linux `cargo test`. The clippy for `x86_64-pc-windows-gnu` passes.
- [ ] 2.1 Media Foundation camera adapter with format negotiation and KS controls (design decisions 2 to 5). Verify: tests pass on windows-latest CI (with a virtual camera where available) and on a real UVC camera on Windows 10 and Windows 11 (manual).
  - Progress (2026-12-04): `camera/media_foundation/` (COM and Media Foundation start-up, enumeration, the source reader, capture, KS controls) and the pure `camera/mf_stream.rs` (modes report, stride, drop count, error texts; 7 Linux tests). `mf_model::ks_entry` is new. The capture stream uses the asynchronous source reader (design decision 3, change of 2026-12-04). The drop rule uses the measured frame period (same change). The cross clippy for `x86_64-pc-windows-gnu` and `cargo deny check` pass.
  - VM check (2026-12-04, Windows 10 VM, USB camera `0c46:64ab` through QEMU passthrough): enumeration and presence agree, with the stable id `usb-0c46_64ab-6_186aeb07_0_0000-index0`. The modes report has 38 modes in 3 formats (NV12, MJPG, YUYV). All 16 KS controls list with range, default and auto flags. A write reads back (Brightness 0 to 1, Contrast 34 to 36 during a session), and a value out of range gives HTTP 400. A session with the camera ran for 76 s: 1189 frames at 15.8 fps (dynamic frame rate in low light), 1 driver drop, 0 pipeline drops, 0 time stamp fallbacks, 0 unknown exposures. All frame times are mid-exposure from `MFSampleExtension_DeviceTimestamp` (QPC). The arrival is about 57 ms after the device time stamp. A paused stream ends with "Camera lost: no frame for 300 ms" 394 ms after the pause, and the reopen gives frames. The 5 Windows tests in `media_foundation/tests.rs` pass in the VM with the MSVC toolchain (commit c9f5f2c). 4 of them are `#[ignore]`: they need a camera, and one needs an unplug.
  - Open: Windows 11; a virtual camera for CI and a run on `windows-latest`; the time stamp accuracy against an LED (A-CAP-1); the 2 s first-frame rule on a slow camera. With a high load on the host, the USB passthrough lost frames and the host reset the camera 5 times in 3 minutes; the station reported each loss and opened the camera again.
- [ ] 2.2 Verify WASAPI capture through miniaudio (design decision 6): period, stop callback, loss after 500 ms, reopen every 1 s. Add the camera microphone match if the name match is not enough. Verify: tests pass on CI and on a real microphone on Windows 10 and Windows 11 (manual).
- [ ] 2.3 Device enumeration and hot-plug. Verify: E2E-13 passes on Windows with the simulator and a manual unplug test passes.
  - Progress (2026-12-04): the configuration manager list of `KSCATEGORY_VIDEO_CAMERA` gives the camera presence without an open of the device. In the Windows 10 VM, a QMP `device_del` of the USB camera during capture ended the stream with "Camera lost: no frame for 300 ms" 681 ms after the last frame (Media Foundation sent no removal event first). The camera left the interface list at once. After `device_add` it was back after 1858 ms with the same id, and the reopen gave frames (`fr_cap_008_unplugged_camera_ends_the_stream`). Open: E2E-13 on Windows, the microphone, and Windows 11.

## 3. Platform

- [x] 3.1 Windows paths and portable mode (docs/16 §2, design decision 7). Write the test first: the folder rule takes the environment as input. Verify: station tests pass on Windows.
  - Progress (2026-12-01): `locations::os_folders_from` with the tests `nfr_port_001_windows_folders_are_appdata_and_localappdata` and `nfr_inst_007_linux_folders_follow_xdg_and_home`; docs/16 §2 names the settings folder. The cross clippy for `x86_64-pc-windows-gnu` passes. Open: the run on Windows.
  - Result (2026-12-03): the station tests pass on Windows. `cargo xtask ci` passes in the Windows 10 VM after commit e08685b, which sets the Windows folders in the station tests (task 1.2).
- [ ] 3.2 Make the Windows CI job required (with `ci-release-process` 4.1). Verify: CI passes.

## Workflow follow-up

- One command for the native and the VM gates, usable by an agent: `m9-hardening-release` task 1.5.

- Set Q-PLAT-2 in docs/21 to Closed after the hardware checks.

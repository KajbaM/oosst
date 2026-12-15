## Why
A shooting range has one lane for each shooter. A laptop for each lane is expensive and uses space at the firing point. A Raspberry Pi 4 with a USB camera and a USB microphone costs less and can stay at the lane. The project owner asked on 2026-12-15 for a Raspberry Pi station, with an arm64 `.deb`, a ready Raspberry Pi image and a CI job for both. The Raspberry Pi is also the lane station of `multi-station-hub`.

## What Changes
- Add Linux arm64 on the Raspberry Pi 4 (4 GB or more) and the Raspberry Pi 5 as a release target (new NFR-PORT-006). NFR-PORT-004 no longer says that Linux arm64 is not a release target.
- The camera stays a USB UVC camera. The microphone stays a USB microphone or the microphone of the camera.
- Add a performance target for the Raspberry Pi 4 (new NFR-PERF-010): 60 fps without pipeline drops at 640×480 in each supported format, and 100 fps for GREY and YUYV. 250 fps is not a target on the Raspberry Pi.
- Add the release artifacts `oosst_<version>_arm64.deb`, `oosst-<version>-linux-aarch64.tar.gz` and a Raspberry Pi image `oosst-<version>-rpi-arm64.img.xz` (new NFR-INST-009, NFR-INST-010).
- The Raspberry Pi image starts the station as a systemd service with LAN access on, so that a tablet or a hub can connect. Pairing (FR-NET-003) stays necessary for each remote client.
- Add CI jobs on a GitHub arm64 runner: the Rust gates, the golden replay (NFR-MAIN-006 on arm64) and, in the release workflow, the arm64 packages and the image.
- Document the Raspberry Pi set-up in `docs/user/` and the hardware in `docs/design/06`.

## Impact
Capabilities: nfr-portability (NFR-PORT-004, new NFR-PORT-006), nfr-installability (new NFR-INST-009, NFR-INST-010), nfr-performance (new NFR-PERF-010). Code: `xtask package`, `.github/workflows/ci.yml`, `release.yml`, `nightly.yml`, a new `packaging/rpi-image/` folder, possibly the MJPEG decode path if the speed test of task 1.1 fails. No change to `oosst-core` or the protocol is expected. Milestone: not decided; the project owner decides the position in `docs/design/20`.

## Context
The station is Rust with no architecture-specific code. The camera adapter uses V4L2 and the audio uses miniaudio (ALSA), which both work on arm64. The core uses `libm` and no FMA (A15), so scores on arm64 must be the same as on x86-64. The golden replay on an arm64 runner proves this.

The Raspberry Pi 4 has 4 Cortex-A72 cores at 1.5 GHz. MJPEG decode (`zune-jpeg`) has no NEON path, so MJPEG at 100 fps can use most of one core. GREY and YUYV need no decode.

## Goals and non-goals
- Goals: a lane station on a Raspberry Pi 4 that a tablet or a hub uses over Wi-Fi or Ethernet; a ready image that needs no command line for a first start; CI for arm64.
- Non-goals: 250 fps on a Raspberry Pi; a camera on the CSI connector (the camera is on the gun, so a ribbon cable is not practical); a desktop UI on the Raspberry Pi; Raspberry Pi 3 or older; 32-bit Raspberry Pi OS.

## Decisions
1. **Speed test first.** Task 1.1 measures `cargo bench -p oosst-core` and a 30 min soak on a Raspberry Pi 4 with a fan, at 60 and 100 fps, MJPEG and YUYV. The targets of NFR-PERF-010 change with the owner's approval if the measurements show that they are not possible.
2. **Image tool.** Build the image with `rpi-image-gen` (Raspberry Pi Ltd) from Raspberry Pi OS Lite arm64. Alternative: `pi-gen`. The image installs the arm64 `.deb` of the same release, so the image and the package have the same binary.
3. **Headless defaults.** The image sets `network.lan_enabled` true and `network.mdns` true in the settings file of the image. Each remote client still pairs (FR-NET-003). The station does not open a browser (NFR-INST-002 does not apply to the service).
4. **First-start configuration.** The user sets the Wi-Fi network, the host name and the lane number with Raspberry Pi Imager, or in `oosst-firstboot.toml` on the boot partition. The image has no default password and no fixed SSH key.
5. **CI runner.** GitHub hosted `ubuntu-24.04-arm` runners (free for public repositories). The CI job runs on each pull request; the image build runs in the release workflow and in Nightly.

## Open questions
These go to `docs/design/21` (task 4.2), with the conservative default in use until the owner decides.
- Q-PI-1 Wi-Fi access point mode: should the image make its own Wi-Fi network when no network is configured? Default: no. The station uses the network of the range, or Ethernet.
- Q-PI-2 Wall clock: the Raspberry Pi 4 has no real-time clock. Default: the image runs `systemd-timesyncd` and the hub (`multi-station-hub`) serves NTP. A station without a time source marks its session times as not synchronised.
- Q-PI-4 Owner role on a headless station (security, the owner must decide before task 3.1): FR-NET-003 gives the role `owner` only to a local client, and a Raspberry Pi has no local browser, so nobody can start a pairing or set up the camera. Recommendation: `oosst-firstboot.toml` sets an owner key of at least 12 characters. A LAN client that gives the key gets the role `owner` once, with the same attempt limits as the PIN. The station then deletes the key from the boot partition. This is a change of FR-NET-003 and needs a delta spec in this change. Alternative: an SSH tunnel to `127.0.0.1`, which needs no spec change but needs SSH.
- Q-PI-3 Updates: NFR-INST-004 says that updates are manual. Default: the user installs the new arm64 `.deb` with SSH, or writes a new image. An update through the UI is a later change.

## Risks
- MJPEG decode on the Raspberry Pi 4 can be too slow at 100 fps. Mitigation: GREY or YUYV modes, or a NEON decode path in a later change.
- Thermal throttling of the Raspberry Pi 4 without a fan. The user guide requires a fan or a heat-sink case, and the diagnostics show the CPU temperature (`sys.perf.v1`).
- The size of the image asset. Raspberry Pi OS Lite compressed is about 500 MB, which is below the GitHub limit of 2 GB for each asset.

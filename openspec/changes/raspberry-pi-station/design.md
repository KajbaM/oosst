## Context
The station is Rust with no architecture-specific code. The camera adapter uses V4L2 and the audio uses miniaudio (ALSA), which both work on arm64. The core uses `libm` and no FMA (A15), so scores on arm64 must be the same as on x86-64. The golden replay on an arm64 runner proves this.

The Raspberry Pi 4 has 4 Cortex-A72 cores at 1.5 GHz. MJPEG decode (`zune-jpeg`) has no NEON path, so MJPEG at 100 fps can use most of one core. GREY and YUYV need no decode.

## Goals and non-goals
- Goals: a lane station on a Raspberry Pi 4 that a tablet or a hub uses over Wi-Fi or Ethernet; a ready image that needs no command line for a first start; CI for arm64.
- Non-goals: 250 fps on a Raspberry Pi; a camera on the CSI connector (the camera is on the gun, so a ribbon cable is not practical); a desktop UI on the Raspberry Pi; Raspberry Pi 3 or older; 32-bit Raspberry Pi OS.

## Decisions
1. **Speed test first.** Task 1.1 measures `cargo bench -p oosst-core` and a 30 min soak on a Raspberry Pi 4 with a fan, at 60 and 100 fps, MJPEG and YUYV. The targets of NFR-PERF-010 change with the owner's approval if the measurements show that they are not possible.
2. **Image tool.** Build the image with `rpi-image-gen` (Raspberry Pi Ltd) from Raspberry Pi OS Lite arm64. Alternative: `pi-gen`. The image installs the arm64 `.deb` of the same release, so the image and the package have the same binary.
3. **Headless defaults.** `oosst-station --headless` stores `network.lan_enabled` true and `network.mdns` true at its first start (no settings file yet), so the image needs no settings file. The values are normal stored settings: a later start does not change them, and the owner can turn LAN access off. Each remote client except the one owner claim (decision 6) still pairs (FR-NET-003). The station does not open a browser and shows no tray icon (NFR-INST-002 does not apply to the service).
4. **First-start configuration.** The user sets the Wi-Fi network, the host name and the lane number with Raspberry Pi Imager, or in `oosst-firstboot.toml` on the boot partition. *Refined 2026-12-22:* the operating system owns the Wi-Fi network and the host name (Raspberry Pi Imager), and `oosst-firstboot.toml` has only the lane number and the lane name. The station itself reads the file (`--firstboot`), so the image needs no first-start script, and one parser with tests checks the values (A2, A3). The image has no default password and no fixed SSH key.
5. **CI runner.** GitHub hosted `ubuntu-24.04-arm` runners (free for public repositories). The CI job runs on each pull request; the image build runs in the release workflow and in Nightly.
6. **Owner claim (Q-PI-4, decided by the project owner on 2026-12-20).** The owner asked for a simple set-up: the station must be usable from the web interface without an owner key file and without an SSH tunnel. Thus:
   - `--headless` means `--no-open --no-tray`, plus the first-start provisioning (decision 3) and the owner claim.
   - For `network.owner_claim_minutes` after the start (default 30, 0 = no claim, apply at restart), while no owner token exists, the first LAN client that sends `POST /api/v1/pairing/claim` gets a client token with the role `owner` (201). The token store, the hash, the cookie, the list and the revoke are those of the paired clients (FR-NET-006). A second claim gets 409 `claim_closed`. The attempt limit of the PIN applies. The diagnostics count each claim and each refused claim (A10).
   - The table `paired_client` needs the role `owner`. SQLite cannot change a check, so library version 12 makes the table again (A12).
   - A station without `--headless` never opens the claim, and it refuses a stored owner token (fail closed).
   - `oosst-station reset-owner` deletes the owner tokens from the library. The next `--headless` start opens the claim again. Stop the service first: the station keeps the tokens in memory.
   - The UI shows "Set up this station" on `/pair` while `GET /api/v1/pairing/claim` gives `open` true, else the normal pairing page.
   - Risk: a person on the same network can claim a new station before the owner. The window is short, the claim needs the LAN, the list of paired devices shows the claimed owner, and `reset-owner` gives the station back. Rejected alternatives: an owner key in `oosst-firstboot.toml` (a file to edit before each set-up) and an SSH tunnel to `127.0.0.1` (needs SSH knowledge).
7. **systemd unit.** The `.deb` installs `/usr/lib/systemd/system/oosst.service` (`ExecStart=/usr/bin/oosst-station --headless`, `User=oosst`). `postinst` makes the system user `oosst` (home `/var/lib/oosst`, groups `video` and `audio` when they exist). A dedicated system user is the simplest robust choice: the unit needs no drop-in with a user name, the settings and the library have a fixed place, and the service does not run as root or as the desktop user. The package never enables or starts the unit, so a desktop install does not start a second station on port 8080; the user runs `sudo systemctl enable --now oosst`. `postinst` restarts an enabled service after an update, and `prerm` disables the service before a removal. The archive and the AppImage have no unit. The image of task 3.1 enables the unit.
8. **NFR-PERF-010 acceptance (decided by the project owner on 2026-12-20).** The first Raspberry Pi soaks failed because the render workers of the simulated camera used about 2 cores (task 1.1). A real camera does not use the host CPU to make a frame. Thus the acceptance test of NFR-PERF-010 is a real-camera soak: the soak test with `OOSST_SOAK_CAMERA` and `OOSST_SOAK_CAMERA_MODE` runs the same checks with a USB camera and a target in view. The simulated soak uses the frame loop of `soak-frame-loop` and stays as a regression test. A camera without a 100 fps YUYV mode runs the YUYV test at the next higher rate, for example 120 fps, which is a harder test.

## Open questions
These go to `docs/design/21` (task 4.2), with the conservative default in use until the owner decides.
- Q-PI-1 Wi-Fi access point mode: should the image make its own Wi-Fi network when no network is configured? Default: no. The station uses the network of the range, or Ethernet.
- Q-PI-2 Wall clock: the Raspberry Pi 4 has no real-time clock. Default: the image runs `systemd-timesyncd` and the hub (`multi-station-hub`) serves NTP. A station without a time source marks its session times as not synchronised.
- Q-PI-4 Owner role on a headless station: decided on 2026-12-20, see decision 6 and the FR-NET-003 delta of this change.
- Q-PI-3 Updates: NFR-INST-004 says that updates are manual. Default: the user installs the new arm64 `.deb` with SSH, or writes a new image. An update through the UI is a later change.

## Risks
- MJPEG decode on the Raspberry Pi 4 can be too slow at 100 fps. Mitigation: GREY or YUYV modes, or a NEON decode path in a later change.
- Thermal throttling of the Raspberry Pi 4 without a fan. The user guide requires a fan or a heat-sink case, and the diagnostics show the CPU temperature (`sys.perf.v1`).
- The size of the image asset. Raspberry Pi OS Lite compressed is about 500 MB, which is below the GitHub limit of 2 GB for each asset.

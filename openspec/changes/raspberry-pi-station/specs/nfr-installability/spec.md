## ADDED Requirements

### Requirement: NFR-INST-009 arm64 Linux packages
Each release SHALL publish `oosst_<version>_arm64.deb` and `oosst-<version>-linux-aarch64.tar.gz`, each with a SHA-256 checksum in the `SHA256SUMS` file of the release (NFR-MAIN-008), in the same release as the x86-64 artifacts of NFR-INST-007. The binary SHALL need glibc 2.35 or newer only, so that it runs on Raspberry Pi OS 12.

Priority: S (Should) · Milestone: - · Ref: 20 M9 · Origin: project owner request, 2026-12-15

#### Scenario: arm64 artifacts
- **WHEN** the release workflow builds version 1.0.0
- **THEN** the release has `oosst_1.0.0_arm64.deb` and `oosst-1.0.0-linux-aarch64.tar.gz`, `SHA256SUMS` has a line for each, the control file of the `.deb` has `Architecture: arm64`, and the SBOM lists the crates of the arm64 build (`xtask/src/package.rs`, `.github/workflows/release.yml`)

#### Scenario: Install on Raspberry Pi OS
- **WHEN** the user installs the arm64 `.deb` on Raspberry Pi OS 12 (64-bit)
- **THEN** `oosst-station --version` prints the release version, and the removal keeps the data directory

### Requirement: NFR-INST-010 Ready Raspberry Pi image
Each release SHALL publish `oosst-<version>-rpi-arm64.img.xz` with a SHA-256 checksum and a list file for Raspberry Pi Imager. The image SHALL contain the arm64 `.deb` of the same release, SHALL start the station as a systemd service with LAN access and mDNS on, and SHALL have no default password and no fixed SSH key.

Priority: S (Should) · Milestone: - · Ref: 14 §7 · Origin: project owner request, 2026-12-15

#### Scenario: First start
- **WHEN** the user writes the image to a microSD card with Raspberry Pi Imager, sets the Wi-Fi network and the host name, and starts a Raspberry Pi 4
- **THEN** the station advertises `_oosst._tcp` within 2 min, and a tablet on the same network opens the station URL

#### Scenario: Customisation of Raspberry Pi Imager
- **WHEN** the user opens `oosst-<version>-rpi-arm64.rpi-imager-manifest` in Raspberry Pi Imager and sets the host name `range-pi`, the Wi-Fi network and SSH
- **THEN** the first start applies them, and the station answers at `http://range-pi.local:8080/` without a restart

#### Scenario: Remote client still pairs
- **WHEN** a client on the LAN opens the station of the image without a token
- **THEN** the station gives it only the UI files and the pairing endpoints (FR-NET-001)

#### Scenario: Lane number from the boot partition
- **WHEN** `oosst-firstboot.toml` on the boot partition sets `lane_number = 3` and `lane_name = "Lane 3"`
- **THEN** the station stores these values at the first start, and the mDNS TXT record and `welcome.data.station` show them

#### Scenario: A later start does not read the lane file
- **WHEN** the owner changes the lane number in the UI, and the station with `oosst-firstboot.toml` on the boot partition starts again
- **THEN** the station keeps the lane number of the UI, and `station.first_boot.status` of the diagnostics is `not_first_start`

#### Scenario: A lane file with an error does not stop the station
- **WHEN** `oosst-firstboot.toml` has `lane_number = 1000`, an unknown key or a syntax error at the first start
- **THEN** the station stores no value of the file, starts with LAN access and mDNS on, logs the error and shows it in `station.first_boot` of the diagnostics

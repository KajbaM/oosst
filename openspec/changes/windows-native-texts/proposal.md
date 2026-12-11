# Proposal

## Why

The Windows build works: Media Foundation camera, WASAPI microphone, tray icon, per-user msi and a green Windows CI job (archived change `windows-support`). But the product still shows Linux text and makes Linux assumptions to a Windows user. The owner wants OOSST to feel native on Windows in the next release.

A review of `web/src`, `crates/oosst-station` and `docs/user` on 2026-12-11 found these defects:

- Settings → Camera shows "VIDEO4LINUX" as the section label, "No V4L2 devices found" for an empty list and "V4L2" as the driver fallback on each platform.
- Settings → Devices shows the camera transport `camera` on Windows, and `docs/17` names only `v4l2`, `audio` and `simulator`.
- A microphone that the Windows privacy settings block gives the miniaudio text "access denied". The camera already gives "Windows blocks access to the camera …".
- LAN access on Windows: when the station binds `0.0.0.0`, Windows Defender Firewall asks for administrator rights, or blocks the program. A per-user install has no administrator rights. A "Cancel" in the Windows prompt makes block rules. The UI and the user guide do not tell the user what to do, so tablets cannot connect and mDNS queries do not arrive, without a visible reason (A10).
- The QR code address rank (ADR-016) reads `/proc/net/route`, which Windows does not have, and knows only Linux names of virtual interfaces. On Windows a VirtualBox or VMware host-only adapter can come before the Wi-Fi adapter, so the QR code can have an address that a tablet cannot reach.
- The troubleshooting page tells the user to start `oosst-station` or the AppImage in a terminal; a Windows user has a console window.

## What Changes

- `GET /api/v1/info` gets `platform: {os, camera_backend}`. `camera_backend` is `v4l2`, `media_foundation`, `simulator` or `none`. The UI names the camera back end from this field. The three Linux strings go out of the catalogue.
- The camera transport of `GET /api/v1/devices/sources` is `media_foundation` on Windows. The device cards show the back end name ("V4L2", "Media Foundation", "Simulator").
- A blocked microphone gives "Windows blocks access to the microphone. Open Settings > Privacy > Microphone …" on Windows, and a text that names the `audio` group on Linux.
- `GET /api/v1/network` gets `firewall`: on Windows `{system, program, profile, commands}`, else `null`. With LAN access on, the Network section shows a note: Windows Defender Firewall must allow `oosst-station.exe` on private networks. The note shows the program path and two `netsh advfirewall` commands for an administrator, and links to the user guide. The station does not change a firewall rule itself.
- The rank order puts the Windows adapters of Hyper-V and WSL (`vEthernet`), VirtualBox and VMware with the virtual interfaces.
- User guide: install/windows.md gets the section "Allow LAN access", coach-view.md and troubleshooting.md link to it, diagnostics.md names the Windows privacy messages.
- Requirement ids: FR-NET-001 (changed), FR-NET-003 (changed), NFR-PORT-001 (changed), FR-CAP-009 and NFR-INST-005 (unchanged; tests added).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `network`: FR-NET-001 gets the Windows firewall note. FR-NET-003 gets the Windows virtual adapters in the QR code default.
- `nfr-portability`: NFR-PORT-001 gets the platform names in the UI and the Windows microphone privacy message.

## Out of scope (options for the owner)

- The msi adds no firewall rule. The per-user msi has no administrator rights, and the WiX firewall extension needs a per-machine install. Options: a second, per-machine msi with the rule, or a start menu entry that runs the two commands with a UAC prompt.
- The station does not read the firewall rules or the network profile (Public or Private). Windows gives both without administrator rights (`INetFwPolicy2`, `INetworkListManager`), so a later change can make the note exact: "a block rule exists" or "this network is Public".
- The default route on Windows (`GetIpForwardTable2`) for the rank order. This change uses the adapter names only.
- The Linux group hint of NFR-INST-005 is an English text from the station, not an i18n message.

## Impact

- `crates/oosst-station/src/station_platform.rs` (new), `main.rs` (`info`), `network_api.rs`, `network.rs`, `sources.rs`, `audio.rs`, `audio/input.rs`, `permissions.rs` (test).
- `web/src/platform.ts` (new), `CameraSettings.tsx`, `DeviceManager.tsx`, `NetworkSettings.tsx`, `NetworkSettings.css`, `HelpLink.tsx`, `i18n.ts`; tests `platform.test.ts`, `NetworkSettings.test.ts`, `e2e/deviceManager.spec.ts`.
- Docs: docs/13 §7.4, docs/14 §8.2 and §9, docs/17 §4.1 and §4.8, docs/user (install/windows.md, use/coach-view.md, use/diagnostics.md, troubleshooting.md).

# Releasing OOSST

This page is for the maintainers. It tells how to make a release and what to check before you publish it.

## Versions

- The version is in the root `Cargo.toml` (`[workspace.package] version`) and in `web/package.json`. `cargo xtask version <x.y.z>` writes both, and moves the entries of `## [Unreleased]` in `CHANGELOG.md` to a new section `## [x.y.z] - <date>` (today, UTC; give the date as a second argument to set another date).
- Before 1.0.0, release candidates are `x.y.z-rc.N`.
- `CHANGELOG.md` has a section `## [x.y.z] - YYYY-MM-DD` for each release.
- A pull request writes its entries in a changelog fragment `changelog.d/<change>.md` (NFR-MAIN-011, `changelog.d/README.md`). `cargo xtask version` adds the entries of all fragments to the new section and deletes the fragments. `cargo xtask release-check` fails while a fragment is left. `cargo xtask changelog` shows the "Unreleased" section with the fragments.

## Steps

1. Make sure that `main` is green in CI.
2. Run `cargo xtask version <x.y.z>`, then `cargo update -w` and `npm --prefix web install`.
3. Read the new section `## [x.y.z] - <date>` in `CHANGELOG.md`. Correct the entries if necessary.
4. Commit: "Release x.y.z". Open a pull request and merge it after CI passes.
5. Tag the merge commit: `git tag vx.y.z && git push origin vx.y.z`.
6. The release workflow checks the tag (`cargo xtask release-check`), runs the gates, builds the Linux packages (AppImage, `.deb` and `.tar.gz`, with `SHA256SUMS` and the SBOM), the arm64 `.deb` and `.tar.gz`, the Raspberry Pi image and the experimental Windows zip and msi, and creates a draft release with the changelog section as notes. The Windows job runs a smoke test of the zip (`packaging/windows/smoke-test.ps1`) and an install test of the msi (`packaging/windows/msi-test.ps1`). The tests of the msi and of the `.deb` (`packaging/linux/deb-test.sh`, x86-64 and arm64) also update the package of the last published release, and the data must stay. If the arm64, Raspberry Pi or Windows job fails, the draft does not have the files of that job. The image job needs the arm64 `.deb`. A pull request that changes the release pipeline (`release.yml`, `xtask/src/package.rs`, `packaging/`) runs the same build jobs as a dry run: no tag check and no release.
7. Do the release checklist below on the draft artifacts.
8. Write the tested cameras, microphones and operating systems in the section "Release checklist" of the draft release notes (NFR-MAIN-010).
9. Before 1.0.0, mark the draft as a pre-release: `gh release edit vx.y.z --prerelease`. The workflow does this only for a version with `-rc.`.
10. Publish the draft release on GitHub.
11. Make the upgrade fixture of the release on a Linux x86_64 computer: `python3 tools/release-fixture/make_fixture.py <x.y.z>`. The script needs Python 3.12 or newer and the program `zstd`. Commit the new folder `testdata/releases/<x.y.z>/` in a pull request directly after the release: the test `release_upgrade` fails for the first changelog fragment without this folder (NFR-DATA-002).

## Release checklist

Do the hardware checklist of [docs/19 §8](docs/design/19-testing-and-quality.md) with the artifacts of the draft release. Also do these release-only checks:

| Check | How |
|---|---|
| Tests that need the retry | `tools/ci/retries.py 100` lists no test. If it lists one, its cause must be known and corrected (`openspec/GAPS.md`, "Flaky tests"). |
| Install and first run | Follow `docs/user/install/linux.md` on a clean machine. The browser opens OOSST. |
| Quick start | A person who has not used OOSST follows `docs/user/quick-start.md` without help. |
| First setup (NFR-USA-001) | A person who has not used OOSST connects the camera and the microphone and completes the calibration wizard with the in-app texts only, without the user guide. Record the time: 20 minutes or less passes. Note each step where the person stops for more than 1 minute. |
| Upgrade | The release workflow does it with the `.deb` and the msi (step 6). Do it by hand for the AppImage: the library migrates and keeps all sessions. |
| 2 h soak at 250 fps (NFR-REL-002, NFR-PERF-001) | On the idle development host, with no other load and no use of the desktop: `OOSST_SOAK_SECONDS=7200 cargo test --release -p oosst-station --test soak -- --ignored --nocapture`. All checks pass. This is the release reference: the Nightly soak runs at 100 fps, because its runner cannot render 250 fps. |
| Windows soak (NFR-REL-002) | The last Nightly run before the tag passed the job `soak-windows` (2 h at 100 fps on `windows-latest`, the same checks as on Linux). If it failed, read the memory lines of its log (working set and private bytes) before you publish. |
| Windows zip (experimental) | On Windows 10 or 11, extract the zip and double-click `oosst-simulator.cmd`. The browser opens OOSST, and a new session shows the simulated aiming trace. |
| Windows msi (experimental) | On a clean Windows 10 and a clean Windows 11, as a standard user, follow `docs/user/install/windows.md` ("Steps: install with the msi"). The installer asks for no administrator rights. Start **OOSST simulator** from the start menu: a new session shows the simulated aiming trace. |
| Windows first setup (experimental) | On Windows, with a UVC camera and a USB microphone, do the "First setup" check above. Settings → Camera names the back end "MEDIA FOUNDATION". Record each step that differs from Linux. |
| Windows privacy block | In Windows Settings, block the camera and the microphone for desktop apps. Start OOSST: the readiness checklist shows the text that names the Windows privacy setting for each device. Allow both again: the devices open after a restart, and a device that was in use before the block opens again without a restart. |
| Windows LAN access | Turn on LAN access. Run the two `netsh` commands from the note in Settings → Station → Network as an administrator. Set the network to Private. A tablet on the same network opens the QR code address. |
| Windows upgrade and uninstall | Start the previous release (zip or msi) and record a session. Install the new msi: the library migrates and keeps all sessions. When the previous release has an msi, install the new msi over it. Uninstall in Windows Settings → Apps: the start menu entries go, and `%LOCALAPPDATA%\OOSST\oosst.db` stays. |
| Raspberry Pi image (NFR-INST-010) | The manifest contains the download address of the published release, so Raspberry Pi Imager cannot use it with a draft. Do this check directly after you publish. To do it before, download the image and the manifest of the draft, start `python3 -m http.server` in the download folder, and change `url` in the copy of the manifest to `http://localhost:8000/<image file>`. Follow "The ready image" of `docs/user/install/raspberry-pi.md` on a Raspberry Pi 4 with a microSD card of 16 GB or more, with Wi-Fi and with `lane_number = 3` in `oosst-firstboot.toml`. A tablet opens `http://<host name>.local:8080/` within 2 min after the start, becomes the owner and shows the live view of a USB camera. Settings → Station shows lane 3. `df -h /` shows the size of the card. |
| Stereo microphone | Open a stereo input. Speak near one side: Settings → Sound shows "STEREO · CHANNEL n" of that side within 2 s. Set "Channel of a stereo input" to the mean: it shows "2 CHANNELS MIXED". A dry-fire shot is detected in both modes (`audio.channel_mode`, docs/09 §2). |

## Hardware matrix

| Item | Reference |
|---|---|
| Linux machine | A 4-core laptop with Ubuntu 22.04 LTS or newer |
| Cameras | Two UVC cameras with MJPEG at 100 fps or more |
| Microphones | One USB microphone and one built-in camera microphone |
| Windows machines | One Windows 10 and one Windows 11 machine, each with a UVC camera and a USB microphone |

## Repository settings (the owner applies them in GitHub)

- Branch protection on `main`: pull requests only, the CI jobs `test (ubuntu-22.04)` and `test (windows-latest)` and the jobs `openspec` and `changelog` required, linear history, no force push.
- The labels `no-changelog` and `no-spec`: they skip the two checks of the job `changelog`.
- Private vulnerability reporting on (see `SECURITY.md`).
- Reported content on, for all users (Settings → Moderation options → Reported content), so that conduct reports reach the maintainers (see `CODE_OF_CONDUCT.md`).

<div align="center">

<img src="packaging/linux/oosst.svg" alt="OOSST logo" width="112">

# OOSST

**Free, open training system for sport shooting.**

A small camera on your pistol or rifle sees the target. OOSST draws your aiming trace live, detects the shot from its sound, scores it, and lets you replay and analyse every shot. Train with dry fire at home or with live fire on the range, without internet.

[![Licence: AGPL-3.0-or-later](https://img.shields.io/badge/licence-AGPL--3.0--or--later-8ed35b?style=flat-square&labelColor=171b19)](LICENSE)
[![CI](https://img.shields.io/github/actions/workflow/status/KajbaM/oosst/ci.yml?branch=main&style=flat-square&label=CI&labelColor=171b19)](https://github.com/KajbaM/oosst/actions/workflows/ci.yml)
[![Nightly](https://img.shields.io/github/actions/workflow/status/KajbaM/oosst/nightly.yml?branch=main&style=flat-square&label=nightly&labelColor=171b19)](https://github.com/KajbaM/oosst/actions/workflows/nightly.yml)
[![Release](https://img.shields.io/github/v/release/KajbaM/oosst?include_prereleases&style=flat-square&label=release&color=8ed35b&labelColor=171b19)](https://github.com/KajbaM/oosst/releases)
[![Platform: Linux](https://img.shields.io/badge/platform-Linux-8ed35b?style=flat-square&labelColor=171b19)](docs/user/install/linux.md)
[![Platform: Windows (experimental)](https://img.shields.io/badge/platform-Windows%20%28experimental%29-e0b84a?style=flat-square&labelColor=171b19)](docs/user/install/windows.md)
[![Works offline](https://img.shields.io/badge/works-offline-8ed35b?style=flat-square&labelColor=171b19)](docs/user/safety.md)

**Install:** [**Linux**](docs/user/install/linux.md) · [**Windows**](docs/user/install/windows.md) · [**Raspberry Pi**](docs/user/install/raspberry-pi.md) · [**Quick start**](docs/user/quick-start.md) · [**User guide**](docs/user/index.md) · [**FAQ**](docs/user/faq.md) · [**Support OOSST**](#support-oosst)

<br>

<img src="docs/user/images/quick-start-live.png" alt="The Live view: the aiming trace on the target, the shot table and the metrics" width="860">

</div>

## What OOSST does

| | |
|---|---|
| **Live aiming trace** | Time colours, score zones and speed colours. Replay of every shot with its hold and follow-through. |
| **Automatic shot detection** | From the sound of the shot, with dry-fire and live-fire modes. |
| **Targets** | ISSF targets and custom targets, reduced targets for short distances, and a print tool. |
| **Sessions and matches** | Training sessions and match modes with sighters, series and timers. |
| **Metrics** | Hold and release metrics, group statistics, charts, progress over time and session comparison. |
| **Coach view** | Follow the shooter on a tablet or a phone on the same network. |
| **Range hub** | One screen for all lanes of a range: start a match on all lanes, follow the results and collect the sessions. |
| **Your data stays with you** | No internet and no telemetry. Exports to CSV, JSON, PDF and images. Automatic daily backups. |

## Get started

1. Install OOSST on [Linux](docs/user/install/linux.md), on [Windows](docs/user/install/windows.md) or on a [Raspberry Pi](docs/user/install/raspberry-pi.md). The Windows build is experimental. It has an installer (`.msi`) and a portable zip, and it works with a USB camera and a microphone. We tested it in Windows 10 and Windows 11 virtual machines.
2. Do the [quick start](docs/user/quick-start.md): your first scored shot in 4 steps, with the built-in demo. You do not need a camera for it.
3. Read the [user guide](docs/user/index.md). For problems, see [troubleshooting](docs/user/troubleshooting.md) and the [FAQ](docs/user/faq.md).

## Support OOSST

OOSST is free, and it stays free. There is no paid version and no advertisement. If OOSST helps your training, you can support the author with a donation:

<div align="center">

<a href="https://buymeacoffee.com/matjazkajbb"><img src="docs/user/images/support-ammo.svg" alt="Buy me ammo" width="232"></a>

</div>

You can also help when you [report a bug](docs/user/faq.md#i-found-a-bug-what-do-i-do), tell other shooters about OOSST, or contribute code and translations. See [Support OOSST](docs/user/support.md).

## Status

The releases before version 1.0 are pre-releases. OOSST runs on Linux, also on a Raspberry Pi 4 or 5 without a screen. The ready image for the Raspberry Pi is new, and we tested it only in a virtual machine. On Windows it is experimental. The msi installer and the zip work with a USB camera and a microphone, and with the simulator. We tested Windows in Windows 10 and Windows 11 virtual machines. A test on real Windows hardware comes next. The work for version 1.0 continues. The roadmap is in [`docs/design/20-roadmap-and-milestones.md`](docs/design/20-roadmap-and-milestones.md), and the known gaps are in [`openspec/GAPS.md`](openspec/GAPS.md).

## For developers

- [Developer guide](docs/dev/README.md): build from source, run the checks, where the specification is.
- [Contributing](CONTRIBUTING.md), [Code of conduct](CODE_OF_CONDUCT.md), [Security policy](SECURITY.md).

## Licence

OOSST is free software under the GNU Affero General Public License v3.0 or later (`AGPL-3.0-or-later`). See [`LICENSE`](LICENSE) and ADR-008 in [`docs/design/15-technology-decisions.md`](docs/design/15-technology-decisions.md).

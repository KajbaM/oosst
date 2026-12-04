<div align="center">

<img src="packaging/linux/oosst.svg" alt="OOSST logo" width="112">

# OOSST

**Free, open training system for sport shooting.**

A small camera on your pistol or rifle sees the target. OOSST draws your aiming trace live, detects the shot from its sound, scores it, and lets you replay and analyse every shot. Dry fire at home or live fire on the range, without internet.

[![Licence: AGPL-3.0-or-later](https://img.shields.io/badge/licence-AGPL--3.0--or--later-8ed35b?style=flat-square&labelColor=171b19)](LICENSE)
[![Platform: Linux](https://img.shields.io/badge/platform-Linux-8ed35b?style=flat-square&labelColor=171b19)](docs/user/install/linux.md)
[![Works offline](https://img.shields.io/badge/works-offline-8ed35b?style=flat-square&labelColor=171b19)](docs/user/safety.md)

[**Install**](docs/user/install/linux.md) · [**Quick start**](docs/user/quick-start.md) · [**User guide**](docs/user/index.md) · [**FAQ**](docs/user/faq.md) · [**Support OOSST**](#support-oosst)

<br>

<img src="docs/user/images/quick-start-live.png" alt="The Live view: the aiming trace on the target, the shot table and the metrics" width="860">

</div>

## What OOSST does

| | |
|---|---|
| 🎯 **Live aiming trace** | Time colours, score zones and speed colours. Replay of every shot with its hold and follow-through. |
| 🔊 **Automatic shot detection** | From the sound of the shot, with dry-fire and live-fire modes. |
| 🏁 **Targets** | ISSF targets and custom targets, reduced targets for short distances, and a print tool. |
| ⏱️ **Sessions and matches** | Training sessions and match modes with sighters, series and timers. |
| 📈 **Metrics** | Hold and release metrics, group statistics, charts, progress over time and session comparison. |
| 📱 **Coach view** | Follow the shooter on a tablet or a phone on the same network. |
| 💾 **Your data stays with you** | No internet and no telemetry. Exports to CSV, JSON, PDF and images; automatic daily backups. |

## Get started

1. [Install OOSST on Linux](docs/user/install/linux.md). For Windows there is an [experimental zip](docs/user/install/windows.md) with the simulator only; cameras do not work on Windows yet.
2. Do the [quick start](docs/user/quick-start.md): your first scored shot in 10 steps, with the built-in simulator. You do not need a camera for it.
3. Read the [user guide](docs/user/index.md). For problems, see [troubleshooting](docs/user/troubleshooting.md) and the [FAQ](docs/user/faq.md).

## Support OOSST

OOSST is free, and it stays free. There is no paid version and no advertisement. If OOSST helps your training, you can support the author with a donation:

<div align="center">

<a href="https://buymeacoffee.com/matjazkajbb"><img src="docs/user/images/support-coffee.svg" alt="Buy me a coffee" width="232"></a>

</div>

You can also help when you [report a bug](docs/user/faq.md#i-found-a-bug-what-do-i-do), tell other shooters about OOSST, or contribute code and translations. See [Support OOSST](docs/user/support.md).

## Status

Version 0.8.0 is the first public release. It runs on Linux. The Windows zip is experimental: it runs the simulator, and cameras do not work on Windows yet. The work for version 1.0 continues. The roadmap is in [`docs/design/20-roadmap-and-milestones.md`](docs/design/20-roadmap-and-milestones.md), and the known gaps are in [`openspec/GAPS.md`](openspec/GAPS.md).

## For developers

- [Developer guide](docs/dev/README.md): build from source, run the checks, where the specification is.
- [Contributing](CONTRIBUTING.md), [Code of conduct](CODE_OF_CONDUCT.md), [Security policy](SECURITY.md).

## Licence

OOSST is free software under the GNU Affero General Public License v3.0 or later (`AGPL-3.0-or-later`). See [`LICENSE`](LICENSE) and ADR-008 in [`docs/design/15-technology-decisions.md`](docs/design/15-technology-decisions.md).

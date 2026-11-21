# Changelog

All notable changes to OOSST are in this file. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the versions follow [Semantic Versioning](https://semver.org/). `cargo xtask release-check <tag>` refuses a release tag without its section here.

## [Unreleased]

### Added

- Live aiming trace with time, speed, score-zone and group colours; replay with a transport, loop window and speeds; quick replay of the last shot.
- Shot detection from the sound with dry-fire and live-fire modes, sound fingerprints and an A/V tap test.
- Camera setup on Linux (V4L2), target detection and tracking, and a calibration wizard (orientation, scale, roll, A/V offset, MPI zero).
- Sessions with match presets, sighters, series, timers and signals; a preset editor; a coach view with LAN pairing.
- Hold and release metrics, group statistics, timeline lanes with brush selection, scope graphs, charts, trace overlays, non-shot episodes.
- History with filters, progress charts, personal bests, a training calendar and the comparison of two sessions.
- Exports: CSV of shots and traces, JSON summary, target PNG and SVG, `.oosst` session files with import, and a PDF report.
- Settings: settings file export and import, the source of each setting, scoring and metrics forms, display options, a light theme, custom targets with an editor.
- Data page: automatic daily backups (7 kept), backup now, restore and delete all sessions.
- Tools: reduced-distance, height and lens calculators, and a target print tool.
- User guide in `docs/user/`.

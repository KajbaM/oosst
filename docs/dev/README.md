# Developer guide

This guide is for people who build, test and change OOSST. The user guide is in [`docs/user/`](../user/index.md).

## Where the knowledge is

- Rules for contributors and AI agents: [`AGENTS.md`](../../AGENTS.md).
- Requirements (SHALL and scenarios): [`openspec/specs/`](../../openspec/specs/). Work in flight: [`openspec/changes/`](../../openspec/changes/).
- Design, formulas, algorithms and test vectors: [`docs/design/`](../../docs/design/).
- Roadmap: [`docs/design/20-roadmap-and-milestones.md`](../../docs/design/20-roadmap-and-milestones.md). Known gaps: [`openspec/GAPS.md`](../../openspec/GAPS.md).

## Build and run from source

Requirements: stable Rust with the `wasm32-unknown-unknown` target, Node.js 22.12 or newer, `wasm-pack`, and Chromium for the browser tests.

```sh
cargo install wasm-pack --locked
npm ci --prefix web
npm --prefix web run build
cargo run -p oosst-station
```

Open <http://127.0.0.1:8080>. The station embeds the built web UI. Station flags: `--port <n>`, `--open`/`--no-open`, `--tray`/`--no-tray`, `--simulate <scenario.json>`, `--portable`, `--headless`, `--firstboot <file>`, `--hub`, `--version`, `--help`. Commands: `record-raw`, `replay`, `check-images`, `reset-owner`, `restore-library`. `oosst-station --help` describes each one.

For UI work, keep the station running and start Vite in a second terminal. Vite runs at <http://127.0.0.1:5173> and proxies the station:

```sh
npm --prefix web run dev
```

## Files and environment variables

| What | Default | Variable |
|---|---|---|
| Library (SQLite) | `$XDG_DATA_HOME/oosst/oosst.db` | `OOSST_HISTORY_PATH` |
| Station settings | `$XDG_CONFIG_HOME/oosst/station-settings.v1.json` | `OOSST_SETTINGS_PATH` |
| App settings | `$XDG_CONFIG_HOME/oosst/settings.v2.json` (the station reads `settings.v1.json` when `settings.v2.json` does not exist, and does not change it) | `OOSST_APP_SETTINGS_PATH` |
| Port | 8080 | `OOSST_PORT` |
| Tray icon | on | `OOSST_NO_TRAY=1` turns it off |
| More allowed browser origins | the dev-server origins | `OOSST_ALLOWED_ORIGINS` (comma-separated, `docs/design/14` §9) |

`replay` and `record-raw --simulate` use a temporary library and the default settings, so they do not change your data (docs/design/16 §2). The variables still win.

## Checks

```sh
cargo xtask ci            # fmt, clippy (native and wasm32 core), names, documentation links, changelog fragments, placeholders, traceability, schema sync, tests, golden, cargo-deny, native-versus-WASM cross-check
cargo xtask ci tests      # only the tests; `cargo xtask ci checks` runs all other gates
cargo xtask web           # prettier, eslint, typecheck, vitest, web licences
cargo xtask schema        # regenerate web/src/generated/settings.schema.json after a settings change
cargo xtask placeholders  # requirements that still need concrete scenarios
cargo xtask traceability  # requirement ids without a test (--list for the ids)
cargo xtask coverage      # line coverage of oosst-core, 85 % or more (needs cargo-llvm-cov)
cargo xtask links         # links and heading anchors of the documentation (also in ci)
cargo xtask changelog     # check the changelog fragments and show the "Unreleased" section
cargo xtask golden        # replay testdata/golden and compare with expected.json (also in ci)
cargo run -p oosst-station -- record-raw --out /tmp/ds --duration 15 --simulate testdata/scenarios/accuracy_ap10.json
cargo run -p oosst-station -- replay /tmp/ds --emit /tmp/ds/actual.json
npx --prefix web playwright install chromium
npm --prefix web run e2e  # builds the UI, starts a station on port 18080 with a temporary library
```

`cargo xtask ci` needs `cargo-deny` (`cargo install cargo-deny --locked`). `cargo xtask` without a task shows all tasks.

`tools/vm/test-all.sh` runs the main gates of CI on this host and in the test VMs (Ubuntu 22.04, Windows 10, Windows 11), and prints a pass or fail summary for each gate and each platform. See [`tools/vm/README.md`](../../tools/vm/README.md).

## Hardware

Real hardware is needed for the camera and microphone adapters, the calibration and the release acceptance (M6 and the release checklist). The simulator is for development and UI tests. OOSST uses V4L2 cameras on Linux and Media Foundation cameras on Windows, and the audio inputs of the system.

## Add a language

1. Copy the keys of the English catalogue (`en` in `web/src/i18n.ts`) that you translate into `web/src/locales/<code>.json`:
   `{"code": "sl", "name": "Slovenščina", "messages": {"report.page": "Stran"}}`.
2. Keep each `{name}` argument of the English message.
3. Run `npm --prefix web test`. The catalogue test checks the keys and the arguments.

No code changes: the top bar shows the language select when a catalogue exists, and a key without a message uses the English text (NFR-I18N-003).

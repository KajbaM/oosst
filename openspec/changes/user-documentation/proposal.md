# Proposal

## Why

The documentation in the repository serves developers and AI agents: specs, ADRs, formulas and test vectors. The public 1.0 release needs documentation for shooters and coaches who are not technical: how to install, set up the camera and microphone, calibrate, run a session and read the analysis. M9 lists "user documentation (in-app help and a quick start)". This change sets the structure, the templates, the writing rules and the first pages.

## What Changes

- A user guide in `docs/user/` (Markdown, readable on GitHub and buildable into a static site later), with this structure:
  1. `index.md` — what OOSST is, what you need, where to start.
  2. `quick-start.md` — from download to the first scored shot in 10 steps.
  3. `install/linux.md`, `install/windows.md` — download, start, first run, uninstall, where the data is.
  4. `hardware/` — camera choice and mounting, lens and focus, lighting, microphone, target and distance, reduced-distance printing.
  5. `setup/` — the setup assistant, camera and microphone settings, calibration, the A/V tap test.
  6. `use/` — a session, modes and presets, Live view, History and replay, statistics and charts, exports, coach view on a tablet.
  7. `troubleshooting.md` — symptom → cause → fix tables (no shots detected, trace jumps, wrong scores, camera not found, browser does not open).
  8. `faq.md`, `glossary.md` (user words only), `safety.md` (dry fire and live fire rules, no outbound network, data privacy).
- Page templates in `docs/user/_templates/`: task page, concept page, troubleshooting page, release notes.
- A writing guide `docs/user/STYLE.md`: ASD-STE100, second person, one task per page, numbered steps, a screenshot rule, no developer terms (a word list), and the test that each task page is done by a new user without help.
- In-app help: each view gets a "Help" link to its page (a URL in the station that serves the embedded guide offline, A14).
- Repository front door for the public: `README.md` for users (what, download, quick start link) and `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md` for contributors; developer docs move under a "For developers" section.
- The untracked `faq.md` at the repository root is the owner's draft; its content goes into `docs/user/faq.md` after review.

Requirement ids: NFR-USA-007, NFR-USA-008 (new).

Out of scope:
- Translations (M15).
- Video tutorials.
- A documentation website deployment (a later release task can build `docs/user/` with a static site generator).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-usability`: NFR-USA-007, NFR-USA-008 (ADDED).

## Impact

- New `docs/user/` tree and templates; README rewrite; contributor files.
- `crates/oosst-station`: serve the guide at `/help/` from the binary (rust-embed, as the web UI).
- `web/src`: a Help link per view; i18n strings.

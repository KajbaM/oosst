# Tasks

- [x] 1.1 Add the channel selector to the core. Verify: `cargo test -p oosst-core fr_cap_010`.
- [x] 1.2 Open the input with 2 channels, run the selector in the callback and report the choice. Verify: `cargo test -p oosst-station audio`, release checklist "Stereo microphone".
- [x] 1.3 Show the setting and the choice in Settings → Microphone; drop the gap exemption. Verify: `npm --prefix web test`, `npm --prefix web run e2e` (E2E-07).
- [x] 1.4 Write the MODIFIED block. Verify: `openspec validate --all --strict`.

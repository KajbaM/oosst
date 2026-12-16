# Tasks

## 1. Levels

- [x] 1.1 Write the test first: each key of the generated schema has `x-oosst-level` `basic` or `advanced`. Then mark the settings in the core schema. The project owner reviews the list of basic settings.

## 2. UI

- [x] 2.1 Write the tests first: the scenarios of FR-UI-008. Then add the mode switch, hide the advanced parts in the simple mode, and show "Advanced settings changed: N". Verify: `cargo xtask web` and the full e2e suite pass; the e2e tests that use advanced settings turn on the advanced mode.
- [x] 2.2 Write the tests first: the scenario "Live display options and Tools" of FR-UI-008. Then, in the simple mode, show only the basic settings (level `basic` in the schema) in the Live "Display options" panel and on the Tools page. Verify: `cargo xtask web` and the full e2e suite pass.

## 3. Close

- [ ] 3.1 Update `docs/user/` and the CHANGELOG. Archive the change, then delete its archive folder.

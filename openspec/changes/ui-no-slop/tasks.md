# Tasks

## 1. Style sheets

- [x] 1.1 Write the test first: `fr_ui_006_outer_shadows_use_the_overlay_token`. Then add `--shadow-overlay` and `--shadow-overlay-up` to both themes, remove the glows and the gradients, use `system-ui`, and remove `text-transform: uppercase` from the headings. Verify: `cargo xtask web` passes, and the screenshots before and after at 1280×800 and 820×1180 show the same layout.

## 2. Eyebrow labels

- [ ] 2.1 Remove the eyebrow labels that repeat their heading (`shooters.eyebrow`, `presets.eyebrow` and the others), with their i18n keys and tests. Keep a label that gives information, for example `live.lastShot0Shot`. Verify: `cargo xtask web` and the e2e suite pass.

## 3. Text size floor

- [ ] 3.1 Get the owner decision on a minimum text size (50 declarations use 7 px to 9 px). Then apply it with screenshots before and after. Verify: `cargo xtask web` and the e2e suite pass.

## 4. Texts

- [ ] 4.1 Review `web/src/i18n.ts` with the `unslop` rules. Verify: `cargo xtask web` passes.
- [ ] 4.2 Review `docs/user/` and `README.md` with the `unslop` rules, and make the user-guide screenshots again (`DOCS_SCREENSHOTS=1`). Verify: `cargo xtask links` passes.

## 5. Close

- [ ] 5.1 Archive the change, then delete its archive folder.

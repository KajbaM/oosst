# Tasks

## 1. Test first

- [x] 1.1 Write the keyboard-only e2e tests (`web/e2e/keyboard.spec.ts`, with its own station) for the scenarios of the delta spec. A self-check test shows that the trap check finds a trap. Verify: before group 2, 12 tests failed (skip link in each view, History focus ring in both themes, view tabs, session panel tabs, shortcut dialog, session dialogs).
- [x] 1.2 Unit tests of the keyboard helpers (`web/src/keyboard.test.ts`) and of the focus ring contrast (`web/src/themeTokens.test.ts`).

## 2. Fixes

- [x] 2.1 Skip link and the start of the main content (`App.tsx`, `styles.css`, `app.skipToContent`).
- [x] 2.2 Arrow keys, Home and End in the view tabs, the session panel tabs, the scope graph tabs, the preset editor tabs and the target editor tabs (`tabListKeyDown`).
- [x] 2.3 Dialog focus (`useDialogFocus`, `DialogFocus`) in the modal dialogs and the confirmations in the page. The Target change dialog has no Escape (required decision).
- [x] 2.4 Focus ring on each `:focus-visible` element and on a date field with a focused picker button; no `outline: none` in the New session dialog; the ring wins over the selected paper swatch outline.

## 3. Documentation and gates

- [x] 3.1 `docs/design/13` §5.1 and §12, the result in `m9-hardening-release` task 1.1, the CHANGELOG line, the open question of the disabled busy buttons in `docs/design/21`.
- [x] 3.2 Gates: `npm --prefix web test`, `cargo xtask web`, `npm --prefix web run e2e`, `openspec validate --all --strict`.

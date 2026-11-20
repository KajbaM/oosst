# Tasks

## 1. Specification

- [x] 1.1 Remove FR-UI-006 from the umbrella `specs/ui-general/spec.md`; move FR-SET-006 with its concrete scenarios from the umbrella `specs/settings/spec.md` to this change (theme scenario done). Verify: `openspec validate --all --strict` passes.
- [x] 1.2 Add the notes to docs/13 §12 and §7.4. Verify: the docs agree with the delta specs.

## 2. Tokens

- [x] 2.1 Write the token check test first (`themeTokens.test.ts`). Verify: it fails on the current style sheets.
- [x] 2.2 Write and run `web/tools/theme/tokens.mjs`; review `theme.css` (design decisions 1 and 2). Verify: the token check passes and the dark UI looks the same (the existing Playwright tests pass).

## 3. Theme

- [x] 3.1 Add the theme view setting, the root attribute, the top bar select, the chart colours and the i18n strings (design decisions 4 and 5); remove the `display.theme` exemption. Verify: the web tests pass.
- [x] 3.2 Write the Playwright test `FR-UI-006 light theme select changes the tokens and is stored per client`. Verify: it passes.

## 4. Integration

- [x] 4.1 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.

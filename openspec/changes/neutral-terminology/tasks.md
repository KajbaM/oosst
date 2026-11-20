# Tasks

## 1. Guard and term table

- [ ] 1.1 Write the test first: `cargo xtask names` with a fixture that has a deny-listed word (fails) and `mantissa` (passes). Add the deny list (encoded) and the check; do not add it to `cargo xtask ci` yet. Verify: the xtask test passes and the check lists today's occurrences.
- [ ] 1.2 Add the term table to `design.md` with every occurrence class. Verify: review.

## 2. Specs and docs

- [ ] 2.1 Generate the `analysis-parity` delta (REMOVED from `scatt-parity`, ADDED neutral) and MODIFIED deltas for the other capabilities. Verify: `openspec validate --all --strict` passes.
- [ ] 2.2 Rewrite `oosst-spec/docs` (rename `03-scatt-feature-parity.md`, fix links), the open changes and the archived change texts, README and AGENTS files (with the freeze exception line). Verify: `cargo xtask names` reports no file under `oosst-spec`, `openspec`, `README.md` or `AGENTS.md`.

## 3. Code

- [ ] 3.1 Write the test first: a core settings test that reads `scatt_classic` as `classic`. Rename the enum variant with the alias, regenerate the JSON Schema, rename web files, components, i18n keys, CSS classes, e2e files and comments. Verify: `cargo xtask ci`, `npm --prefix web test` and `npm --prefix web run e2e` pass.

## 4. Gate

- [ ] 4.1 Add `cargo xtask names` to `cargo xtask ci` and to the CI workflow. Verify: `cargo xtask names` passes on the whole repository.

## Workflow follow-up

- The owner decides whether to rewrite the git history before the repository becomes public.
- Archive this change with `/opsx:archive` after review.

# Design

## Context

- Developer and agent docs: `docs/design` (narrative, ADRs), `openspec/` (requirements, changes), the root `AGENTS.md`.
- The station embeds `web/dist` with rust-embed and serves it.
- The root had an untracked `faq.md` draft by the owner. Task 2.2 merged it into `docs/user/faq.md`.

## Decisions

1. **Location.** `docs/user/` at the repository root (not inside `oosst-spec`), so users and GitHub find it, and `spec-consolidation` can later move developer docs to `docs/dev/`.
2. **Format.** Plain Markdown with relative links and images in `docs/user/images/` (PNG, 1280 px wide, captured from the simulator). A later static site generator (for example mdBook) can build it without changes to the pages.
3. **Offline help.** `xtask docs` renders `docs/user/` to HTML into `web/public/help/` (gitignored) with a small Markdown renderer in xtask for the subset that `STYLE.md` allows (no new dependency); the web build copies it into `web/dist/help/` (the `prebuild` script runs it), and the station serves it from the binary with the UI. The Help link targets `/help/<page>.html`.
4. **Templates.** Task page: goal, before you start, steps (numbered, one action each, expected result), check, next. Concept page: what it is, why it matters, how OOSST shows it. Troubleshooting: symptom table. Release notes: added, changed, fixed, known issues, upgrade notes.
5. **Quality gates.** CI: a Markdown link check over `docs/user/`, and `cargo xtask names` (no commercial names). A "new user test" per task page is a manual release checklist item.

## Risks / Trade-offs

- [Docs fall behind the UI] → Each UI change that changes a task updates its page in the same pull request (AGENTS.md rule); the release checklist re-tests the quick start.

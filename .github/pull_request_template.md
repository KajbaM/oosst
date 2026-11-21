## Change

- OpenSpec change: `openspec/changes/<name>/`
- Requirement ids:

## Checks

- [ ] `cargo xtask ci` passes.
- [ ] `cargo xtask web` passes.
- [ ] `npm --prefix web run e2e` passes.
- [ ] `openspec validate --all --strict` passes (when `openspec/` changed).
- [ ] The user guide (`docs/user/`) is updated, or the change does not change what a user sees or does.
- [ ] No commercial product names (`cargo xtask names`).

# Contributing to OOSST

Thank you for your help. This page tells how to propose a change.

## Before you start

1. Read [`AGENTS.md`](AGENTS.md). It has the rules for every contributor, human or AI: the workflow, the architecture rules and the definition of done.
2. Read the [developer guide](docs/dev/README.md) to build OOSST and run the checks.

## How to propose a change

1. Open an issue, or comment on an existing one, so that we agree on the scope.
2. Describe the change as an OpenSpec change in `openspec/changes/<name>/` (proposal, delta specs, design, tasks).
3. Write the tests first, then the code. Put the requirement ids in the test names.
4. Keep one pull request for one change, about 800 changed lines or fewer. For larger or dependent work, use a stack of pull requests (`AGENTS.md`, workflow rule 3).
5. Run `cargo xtask ci`, `cargo xtask web` and `npm --prefix web run e2e` before you open the pull request.
6. Write the changelog entries of a code change in `changelog.d/<change>.md` ([`changelog.d/README.md`](changelog.d/README.md)). Do not edit `CHANGELOG.md`.
7. Update the user guide (`docs/user/`) when the change changes what a user sees or does.

## Writing

- Write documentation, comments and commit messages in ASD-STE100 Simplified Technical English.
- Do not use the names of commercial shooting-training or scoring products. `cargo xtask names` checks this.

## Licence

By contributing, you agree that your contribution is licensed under `AGPL-3.0-or-later`.

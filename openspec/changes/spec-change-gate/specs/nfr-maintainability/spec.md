## MODIFIED Requirements

### Requirement: NFR-MAIN-005 Spec update in the same pull request
The spec (`openspec/specs/` and `docs/design/`) SHALL be updated in the same pull request as the behaviour change. CI SHALL fail when the settings schema and appendix A disagree, when the command permissions and `17` §3.7 disagree, when the OpenSpec specs are not valid and when the placeholder scenarios grow.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `cargo xtask ci` runs its tests (`xtask/src/settings_check.rs`, `crates/oosst-station/src/access.rs`)
- **THEN** `m0_appendix_a_matches_the_settings_schema` fails when a setting has another scope or apply value in appendix A or is missing from one side, and `fr_net_003_permission_table_matches_docs_17` fails when a command or its roles differ between `access::COMMANDS` and the `17` §3.7 table

#### Scenario: The placeholder scenarios do not grow
- **WHEN** the report counts the requirements with the placeholder scenario, and `cargo xtask ci` runs the ratchet (`xtask/src/placeholders.rs`)
- **THEN** a requirement with two placeholder THEN lines counts once, a requirement with a concrete THEN line does not count, and the ratchet fails when the count is more than `LIMIT`

#### Scenario: CI validates the OpenSpec specs
- **WHEN** a pull request runs CI (`.github/workflows/ci.yml`, job `openspec`)
- **THEN** the job runs `openspec validate --all --strict` and fails on a spec that is not valid

#### Scenario: Knowledge in one home
- **WHEN** a pull request adds a rule, a formula or an open question
- **THEN** it is added only in its home of the root `AGENTS.md` table, and other places link to it

#### Scenario: A pull request changes product code and no spec
- **WHEN** the CI job `changelog` checks the changed files of a pull request (`tools/ci/check-pr-files.sh spec`, `xtask/src/pr_files.rs`)
- **THEN** it fails when the pull request changes `crates/*/src`, `web/src` or `data` and no file in `openspec/specs/`, `openspec/changes/` or `docs/design/`, except when only test files or generated files change or when the pull request has the label `no-spec`

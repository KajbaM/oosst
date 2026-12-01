## MODIFIED Requirements

### Requirement: NFR-MAIN-005 The spec in /docs is updated in the same pull request as the…
The spec (`openspec/specs/` and `docs/design/`) SHALL be updated in the same pull request as the behaviour change. CI SHALL fail when the settings schema and appendix A disagree, when the command permissions and `17` §3.7 disagree, when the OpenSpec specs are not valid, when the placeholder scenarios grow, and when an id in `docs/archive/` has no requirement.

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

#### Scenario: Archived ids have a requirement
- **WHEN** `cargo xtask ci` reads the FR and NFR ids of `docs/archive/` (`xtask/src/archive_ids.rs`, `nfr_main_005_archived_id_without_a_requirement_fails`)
- **THEN** it fails for an id without a `### Requirement:` heading in `openspec/specs/` or in the delta spec of an open change, and an archived change does not count

## MODIFIED Requirements

### Requirement: NFR-MAIN-005 The spec in /docs is updated in the same pull request as the…
The system SHALL satisfy this requirement: a pull request that changes behaviour also updates, in the same pull request, the requirement in `openspec/specs` (through a change delta) and the narrative section in `oosst-spec/docs` that the requirement references, following the homes listed in the root `AGENTS.md`.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a pull request changes how a requirement behaves
- **THEN** the same pull request has a change delta for that requirement and an update of the referenced docs section

#### Scenario: Knowledge in one home
- **WHEN** a pull request adds a rule, a formula or an open question
- **THEN** it is added only in its home of the root `AGENTS.md` table, and other places link to it

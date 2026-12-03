# Design: spec-text-cleanup

## Context

See proposal.md (Why). The affected text came from the migration of the frozen tables (`docs/archive/04`, `05`). Each requirement already has concrete scenarios since 2026-12-01 (`LIMIT` 0 in `xtask/src/placeholders.rs`), so the scenarios and the `Ref` sections of `docs/design` define the meaning. The SHALL line and the title must only state that meaning.

OpenSpec rules that shape the deltas:

- A MODIFIED block must contain the whole requirement, with all scenarios. A partial block loses text at the archive.
- When a requirement is RENAMED and MODIFIED in one delta, the MODIFIED block uses the new header.
- RENAMED entries are a `FROM:` line followed by its `TO:` line.

## Goals / Non-Goals

**Goals:**

- Each touched requirement reads correctly without its scenarios.
- The text after the archive is identical to today except for the 34 SHALL lines, the 66 titles and the 5 removed status notes.

**Non-Goals:**

- No change of what a requirement demands. If a scenario and its `Ref` section disagree, the SHALL sentence follows the scenario, and the disagreement goes into the task notes for the owner.
- No change of a requirement id, and no merge or split of requirements.

## Decisions

### D1: Generate the deltas from the main specs with a script

A script reads `openspec/specs/<capability>/spec.md`, copies each affected requirement block verbatim, and replaces only the SHALL line, the header or the named scenario title from a reviewed table (id → new text). The script is a one-time tool in the change folder history, not in the repository.

- Alternative: copy the blocks by hand. Rejected: 39 MODIFIED blocks of about 880 lines, and a hand copy can lose a scenario line without notice.
- The delta files are the reviewed table. A dry run of the archive on a scratch copy of `openspec/` (2026-12-03) gave 39 modified and 66 renamed requirements, and a diff of 105 added and 109 removed lines in `openspec/specs`. The 4 extra removed lines are double blank lines that the archive normalises.

### D2: Titles

A title is the id, then a noun phrase of at most about 8 words that names the behaviour, in ASD-STE100. It uses the term of the UI and the code. A cut-off title gets the end that the frozen table had (`docs/archive/04-functional-requirements.md`, `05-non-functional-requirements.md`), shortened where it was a sentence.

### D3: Status notes go to GAPS

A "(not built: …)" or "(not met: …)" note describes the implementation state, not the requirement. `openspec/GAPS.md` is the home of known gaps (AGENTS.md). The note becomes one GAPS line with the id; the scenario keeps its condition and outcome.

### D4: Generic scenario titles stay

183 scenarios have the title "Behaviour matches the referenced specification". OpenSpec 1.16.1 cannot rename them through a delta:

- A MODIFIED block with a renamed scenario fails `validate` and `archive`, because the check `findScenarioLossIssues` compares the scenario names and reads the old name as a lost scenario.
- One requirement in both REMOVED and ADDED is an error ("Requirement present in both ADDED and REMOVED").

The `spec-scenarios-batch` changes kept this title for the same reason. This change keeps it too. Two ways remain, and the project owner decides:

1. Keep the titles. The WHEN and THEN lines already state the behaviour.
2. Edit the scenario titles in `openspec/specs/` directly, in one change with `skip_specs` and a task per capability, outside the delta flow. This needs an exception to the OpenSpec workflow in AGENTS.md.

Decision 2026-12-03 (project owner): way 1. The generic titles stay.

## Risks / Trade-offs

- [A SHALL sentence states more or less than the scenarios] → The review compares each new sentence with its scenarios and its `Ref` section; the tasks list each id for a tick.
- [A rename breaks a link to a requirement header] → Links use the id, not the header; a grep for the old headers in `docs/` and `openspec/` before the archive finds any other use.
- [The delta files have 976 lines, above the rule of about 800 changed lines] → A MODIFIED block must hold the whole requirement. The diff that a reviewer must check in `openspec/specs` has about 110 lines.
- [The archive changes text outside the delta] → After the archive, `git diff openspec/specs` must show only the planned lines; the task checks it.

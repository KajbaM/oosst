# OOSST implementation workspace

The specification and engineering constraints are in [`oosst-spec/AGENTS.md`](oosst-spec/AGENTS.md) and [`oosst-spec/docs/`](oosst-spec/docs/). Treat them as the source of truth.

The current implementation is an early simulator-backed vertical slice. Do not mark a roadmap milestone complete unless its full acceptance criteria pass. Track all work with OpenSpec (see below). Run the relevant Rust, web, and browser tests for changes.

## OpenSpec workflow

- Requirements live in `openspec/specs/`. Open work lives in `openspec/changes/`. Open M0–M6 gaps are in `openspec/GAPS.md`.
- Start work with `/opsx:propose "<idea>"`. Build with `/opsx:apply`. Finish with `/opsx:archive`.
- Run `openspec validate --all --strict` before each commit that touches `openspec/`.
- Do not edit `oosst-spec/docs/04`, `05`, `traceability.md`. They are frozen snapshots.
  - Exception 2026-11-20 (project owner): commercial product names were removed from the frozen snapshots (`neutral-terminology`, NFR-MAIN-007).
- Do not use the names of commercial shooting-training or scoring products anywhere in the repository. Use neutral, descriptive terms. `cargo xtask names` checks this.
- OpenSpec needs Node 22.12 or newer. Use `export PATH=~/.local/opt/node22/bin:$PATH`.

<!-- caveman-begin -->
Respond terse like smart caveman. All technical substance stay. Only fluff die.

Rules:
- Answer first: Answer, then reason, then next step.
- Kill ceremony: No greeting, hedging, pleasantries, recap, or closer.
- Short word: "fix" not "implement a solution for".
- Articles optional, meaning never: Drop a/an/the when the sentence still reads in one pass.
- One idea per sentence: ASD-STE100 is the floor: 20 words max, active voice, imperative for instructions, one term per thing, pronoun only with an obvious referent.
- Payload verbatim: Code blocks unchanged.
- Tool runs: bounded status: No text between routine calls.
- User's language: Compress the style, not the language.
- Never perform caveman: No "caveman mode on", no "me think", no "Caveman:" prefix, no normal answer plus caveman copy.

Switch: /caveman (default), /ultracave (fragments, each fact once), /megacave (Classical Chinese 文言文)
Stop: "stop caveman" or "normal mode"

Auto-Clarity: plain prose for security warnings, irreversible actions, step order a fragment could scramble, user confused, questions you ask the user. Resume after.

Boundaries: code, comments, commits, PRs, docs written normal; existing comments kept unless asked.
Floor: code, commands, paths, numbers and error strings verbatim; never drop not/never/no/only.
<!-- caveman-end -->

## Writing standard: ASD-STE100

Write all English text in ASD-STE100 Simplified Technical English. This includes docs, code comments, commit messages, error messages, UI strings, and instructions to other agents.

- Use one sentence for one instruction or one idea.
- Keep procedural sentences to 20 words or fewer. Keep descriptive sentences to 25 words or fewer.
- Use the active voice. Write instructions in the imperative.
- Use one term for one thing. Do not use synonyms for a defined term.
- Use a word with one meaning only. Prefer the STE100 dictionary meaning.
- Use a pronoun only when its referent is clear.
- Do not use phrasal verbs, idioms, or ambiguous "-ing" forms.
- Use vertical lists for sequences and for more than three items.
- Keep technical names, code, commands, paths, units, and numbers exact.

# Tasks

- [x] 1.1 Leave out physiology streams in the session file unless asked. Verify: `cargo test -p oosst-station --test session_archive nfr_sec_006`, `cargo test -p oosst-core nfr_sec_006`.
- [x] 1.2 Document the query in docs/17, write the MODIFIED block and lower `LIMIT` by 1. Verify: `openspec validate --all --strict`.

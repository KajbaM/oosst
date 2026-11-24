# Tasks

## 1. Web licence gate and scenarios

- [x] 1.1 Add the web licence check to `cargo xtask web`. Verify: `cargo test -p xtask nfr_sec_005`, `cargo xtask web`.
- [x] 1.2 Write the MODIFIED block and lower `LIMIT` by 1. Verify: `openspec validate --all --strict`.

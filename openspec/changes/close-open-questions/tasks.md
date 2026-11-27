# Tasks

## 1. Record the decisions

- [x] 1.1 Set the status of the accepted items in `21` to Closed.
- [x] 1.2 Set the status of Q-UX-2, Q-PAR-1 and Q-DATA-12 to Decided, with the name of the change that implements each one.
- [x] 1.3 Update the text of Q-DATA-9 to the current station behaviour.
- [x] 1.4 Define the status values Decided and Closed in `21`.

## 2. Source link (A-REL-1)

- [x] 2.1 Set `repository` in the workspace `Cargo.toml` and inherit it in `oosst-station`.
- [x] 2.2 Assert the repository in `crates/oosst-station/tests/about.rs` and the FR-SET-010 delta.
- [x] 2.3 Inherit `repository` in every workspace crate. A build that `cargo xtask` starts gets the xtask package variables, so `CARGO_PKG_REPOSITORY` was empty when xtask did not name it.
- [x] 2.4 Run `cargo xtask ci`.

## 3. Follow-up changes

- [x] 3.1 Propose `remove-classic-trace-preset` (Q-UX-2).
- [x] 3.2 Propose `remove-velocity-lead` (Q-PAR-1).
- [x] 3.3 Propose `import-as-copy` (Q-DATA-12).

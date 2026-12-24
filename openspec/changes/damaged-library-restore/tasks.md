# Tasks: damaged-library-restore

- [x] 1.1 Name the library, the reason and the solution when the library does not open. Verify: `nfr_rel_010_an_unreadable_library_gets_the_newest_good_backup` checks the message.
- [x] 1.2 Add `oosst-station restore-library`. Verify: the `nfr_rel_010` tests of `history/tests_repair.rs` and `cli.rs` pass. A real station with a damaged library stops with the message, and it starts with the sessions of the backup after the command.
- [x] 1.3 Update docs/14 §10, docs/16 §8, docs/21 and the user documentation. Verify: `cargo xtask links` passes.

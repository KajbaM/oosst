# Tasks: dataset-run-isolation

- [x] 1.1 Add the test `fr_data_009_dataset_runs_do_not_change_the_library_of_the_user` (`crates/oosst-station/tests/locations.rs`): `record-raw --simulate` and `replay` without the overrides leave the OS folders and the temporary folder empty.
- [x] 1.2 Add `locations::is_dataset_run` and `locations::Scratch`, and use them at start.
- [x] 1.3 Update docs/16, docs/19, the developer guide and the delta spec.

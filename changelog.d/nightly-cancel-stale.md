### Changed

- Nightly runs of a branch (NFR-MAIN-004, `ci-release-process`): a push to a branch cancels the manual Nightly runs of its older commits. The runs of `main` and a push that changes only documents cancel nothing.

### Changed

- Changelog fragments (NFR-MAIN-011, `changelog-fragments`): a pull request writes its changelog entries in its own file `changelog.d/<change>.md`, so two open pull requests do not have a merge conflict in `CHANGELOG.md`. `cargo xtask version` adds the fragments to the release section and deletes them, `cargo xtask changelog` shows them, and `cargo xtask ci` and `cargo xtask release-check` check them.

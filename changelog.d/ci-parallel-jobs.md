### Changed

- The checks of a pull request run in jobs at the same time, and only `main` saves build caches (NFR-MAIN-004). `cargo xtask ci checks` and `cargo xtask ci tests` run the two parts of `cargo xtask ci`.

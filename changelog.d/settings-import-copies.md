### Fixed

- Import of a settings file (FR-SET-011, `settings-import-copies`): a renamed equipment profile, for example `Pistol (imported)`, is a copy of `Pistol` with the same values. Before, each export and import between two stations added all copies again with one more ending, and the list doubled.
- Import of a settings file with thousands of equipment profiles (NFR-SEC-003, `settings-import-copies`): the station checks the file fast and answers the other requests during the check.

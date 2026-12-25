## Decisions

1. **Refuse the file, do not repair it.** A repair would drop data without a notice (A10). The user can export the session again.
2. **Check at the import, not at each read.** The library is written only by the station, so its values have the correct types. Only a file from outside can have other values.
3. **One read of all values.** The declared type of each column gives the rule, so a new table needs no new code. A column that ends with `_json` must have JSON.
4. **A size limit for a target.** The scoring multiplies micrometres in `i64`. A limit of 10 000 mm is far above each real target and far below the range.

## Risks
- A large session file needs more time: SQLite reads the file one more time, and each stream part is decoded. Measured: 0.4 s for the complete import of a 2 h session at 250 frames per second.

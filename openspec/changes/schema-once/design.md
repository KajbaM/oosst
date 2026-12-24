## Decisions

1. **One schema in a `OnceLock`.** `Settings::validate_json` had this already. The value never changes after its start, so the core stays free of mutable global state (A1).
2. **Check a part of the schema with its root.** The former code copied all definitions into the part for each check.
3. **A test with a wide limit.** The former code needs 7.65 s for 2000 checks and the new code 3 ms, so a limit of 2 s finds the defect also on a slow computer.

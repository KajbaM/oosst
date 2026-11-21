# Design

## Context

`target_data(id) -> Option<&'static str>` in `main.rs` matches the five bundled files; 11 call sites use it (session start, wizard, simulator, calibration, history save and recompute, discipline list). Sessions store `target_json` when saved. The library has a writer actor (`HistoryWriter`) and schema migrations (`history/schema.rs`, `user_version`).

## Decisions

1. **Registry.** A station module `target_registry` holds the custom targets in a `parking_lot::RwLock<BTreeMap<String, Arc<str>>>` (non-real-time, short sections). It loads the rows at start and each API write updates it after the row write. `target_data(id)` returns `Option<Arc<str>>`; a built-in id wins. Alternative: pass the library to each call site. Rejected: several call sites have no state (simulator setup, wizard helpers).
2. **Table.** `target_definition(id TEXT PRIMARY KEY, name TEXT NOT NULL, json TEXT NOT NULL, version INTEGER NOT NULL, created_utc, updated_utc)`. Migration to the next `user_version`. The `json` is the validated document with `id` set to the row id.
3. **Validation.** Each write runs `oosst_core::Target::load` on the document with the id set. A refusal is 400 `invalid_args` with the core text in `details.problems`.
4. **In use.** PATCH and DELETE of the target of the running or paused session give 409 `conflict` (the scoring of an open session must not change). Saved sessions keep their `target_json`, and the history recompute scores with it. A shot of a target swap to a custom target that was deleted later is scored with the session target (the registry has no document for its id).
5. **List.** `GET /api/v1/targets` returns `[{id, name, source: "builtin"|"custom", version}]`, built-ins first, then custom by name.
6. **Access.** Reads: R. Writes: C (like presets).

## Risks / Trade-offs

- The registry is process state outside the session actor. It holds configuration only, never session state (A5).

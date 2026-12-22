# Design: import-recompute

## Decisions

- **The import recomputes before it answers.** The other choice was a recompute in the background after the answer. Then the History view could show old scores after the import, and the session actor could load the old values of a session that it holds and write them again later. With the recompute in the import job, each later read has the new values.
- **The restore recomputes in the background.** A library can have hundreds of sessions, so the answer does not wait. The session actor holds no session after a restore, so there is no conflict with it. The writer runs one session at a time and only when it has no other request, as at its start.
- **A failed recompute does not refuse the import.** The session data is stored. The station logs a warning, and the next start tries again.

## Known effect

A second import of the same older file gives `conflict`, not `identical`, because the stored session has new scores and a `rescore` audit entry. Before this change, this was true after the next start. The user can select "Cancel".

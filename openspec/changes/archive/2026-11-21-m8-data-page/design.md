# Design

## Context

The library is one SQLite file (WAL) with a writer thread and read-only reader connections opened per request. Migrations write `backups/pre-migration-v<n>.db` next to the library.

## Decisions

1. **Backup file.** `VACUUM INTO '<folder>/backups/oosst-<YYYYMMDDTHHMMSSZ>-<auto|manual|safety>.db'` on the writer connection: consistent and compact, with no stop of the station.
2. **Daily.** A station task checks every hour; when no automatic backup has today's UTC date, it asks the writer for one. After an automatic backup, older automatic backups beyond the newest 7 are deleted. Manual and safety backups stay.
3. **Restore.** On the writer thread: a safety backup, then `rusqlite::backup::Backup` from the backup file into the live connection (online backup API; readers see the new content on their next connection), then `schema::migrate` from the version of the restored file, then the custom target registry reloads. A file that `schema::check` refuses is refused before the copy.
4. **Delete sessions.** On the writer thread: a safety backup, then the library delete of each session id (the same function as the History delete, with `aim_sample`).
5. **Open session.** Restore and delete ask the session actor for the snapshot; `created`, `running` or `paused` gives 409 `conflict`.
6. **Access.** `GET /api/v1/data`: owner (the path is local information). Writes: owner.

## Risks / Trade-offs

- A restore replaces data written after the backup. The confirmation names the backup time, and the safety backup allows a way back.

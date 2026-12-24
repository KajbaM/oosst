### Fixed

- Automatic backups (FR-DATA-006, `backup-loop`): with a wrong clock of the computer, or with "Automatic backups to keep" at 0, the station wrote a full copy of the library each minute and deleted it at once. Now the backup of the day stays, and with 0 the station writes none.

### Fixed

- When the disk has no room for the copy that an update makes, OOSST deletes the oldest automatic backups first. Before, OOSST did not start, and on a Raspberry Pi without a screen there was no way out (NFR-INST-004, `backup-room`).
- OOSST also starts on a completely full disk: it deletes the oldest automatic backups and keeps the newest one (NFR-REL-014).
- The copy that an update makes is in the list of the backups, so you can restore or delete it.
- A restore of an older backup does not replace the copy that an update made.

### Fixed

- When the disk is almost full, OOSST pauses the session while it still has room to save it. You can end the session, delete sessions and change settings. Before, a full disk stopped all of these, and on a Raspberry Pi without a screen there was no way out (NFR-REL-014, `disk-room`).
- The readiness list counts the space of deleted sessions as free, because OOSST uses it again (FR-PRO-003).

### Fixed

- A zero change that the station could not store (for example on a full disk) no longer moves the stored trace later (FR-CAL-014, `zero-change-complete`).
- When two devices change the zero at the same time, both changes count. Before, the shots moved two times and the zero moved one time (FR-CAL-014, `zero-change-complete`).

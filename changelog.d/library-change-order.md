### Fixed

- Two devices that change the same custom target or preset (FR-SCO-008, FR-MOD-005, `library-change-order`): when two changes arrived at the same time, one of them could get lost. The station now does one change after the other.
- Taught shot sound (FR-SHOT-005, `library-change-order`): when the library could not store a new or a deleted fingerprint, the station reported the error but used the change until the next start. It now keeps the former fingerprint.
- Training volume (FR-HIST-004, `library-change-order`): a Progress page that stays open after midnight now includes the new day at its next update.

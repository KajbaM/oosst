### Fixed

- Full disk (NFR-REL-011, `disk-full-recovery`): the station tries a failed write once per second. Before, it tried about 200 times per second and sent each error to all clients.
- The banner "Storage error" goes away after the next good write. Before, it stayed until a restart.

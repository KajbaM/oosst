### Fixed

- The station does not start with a new empty library when the library file is empty, for example after a power cut, and a good backup exists. It shows how to restore the backup. It also keeps the write-ahead log of such a library.
- One damaged entry in the library does not hide the other sessions of History.

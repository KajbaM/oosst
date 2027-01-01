### Fixed

- Log on the standard output (FR-DATA-010, `log-output-never-waits`): a slow or stopped reader of the standard output, for example a paused terminal or a busy disk, no longer stops the threads of the station. Before, each thread that logged a line waited for the reader. The log files have the lines that the standard output loses, and the output has a line with their number.

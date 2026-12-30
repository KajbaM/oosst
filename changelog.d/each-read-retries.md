### Changed

- Each view reads its data again after a failed read, for example the notes and the metrics of a session and the lists in Settings. Before, some views showed the error until you opened them again (NFR-USA-010, `each-read-retries`).

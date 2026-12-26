### Fixed

- `oosst-station replay` plays a dataset from its first frame. Before, it skipped the frames of the time that the station needed to start. On a slow computer, the first shot could be missing, and there was no error.
- `oosst-station replay` ends also on a computer with a slow disk, and it does not end before the last shot is stored. When a replay does not end in its time limit, the error tells what is left.

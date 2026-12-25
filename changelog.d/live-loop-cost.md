### Changed

- A live session uses less processor time (NFR-PERF-003, `live-loop-cost`): the input loop reads only new samples, and the audio clock does not sort its window again for each period. The results are the same.

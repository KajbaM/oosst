## 1. Implementation

- [x] 1.1 Count the interval of the periodic writes from the end of a write when the devices are lossless
- [x] 1.2 Count a sound as an open decision before it leaves the queue
- [x] 1.3 Start the dataset camera with the first frame, and count skipped frames
- [x] 1.4 Run the station of the current build in `cargo xtask golden`, also with `CARGO_TARGET_DIR`
- [x] 1.5 Name what is left in the error of a replay that does not end

## 2. Tests

- [x] 2.1 Unit tests for 1.1 to 1.3 and 1.5. The tests of 1.1 and 1.2 fail without the correction. Without 1.3, a replay with 1 s for each sync gives 3 of 4 shots.
- [x] 2.2 54 replays of the golden datasets, 30 at the same time on 2 processors and 24 on 1 processor: each gives the expected scores, 0 skipped frames and 0 timeout decisions
- [x] 2.3 Replays of the golden datasets with 0.5 s and 1 s for each sync of the disk: the same result. With 2 s, two datasets give the same result. The 30 s dataset ends with the error "the replay lost data" (cursor jumps), so it gives no wrong result.

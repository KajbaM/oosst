## Why

On a Raspberry Pi 4, a search in the full frame (D1, then D3) takes 7.9 ms, and the decode of the MJPEG frame takes 2.6 ms. This is more than the 10 ms of a frame at 100 fps. So the station lost frames each time that the shooter aimed again (NFR-PERF-010).

A second defect was found in the tests of this change. When the search area shows a straight edge and not a disc, the edge points can fit a circle with a radius of millions of pixels. D2 then cast its rays again along this radius, and the vision thread stopped for seconds. An expected radius from a wrong scale had the same effect.

## What Changes

- D1 makes the histogram, the mask and the morphology for a block of pixels together.
- D2 samples a block of positions of a ray together, and it stops the test of a circle as soon as the circle cannot be the best one.
- D3 makes the block sums, the gradients and the vote sums as vector code, skips empty blocks, and compares squared distances.
- D2 casts no second set of rays for a circle that is larger than the search area. Such a circle was never a valid result.
- D2 casts no rays when the expected radius is so large that each sample is outside the search area. Such rays never gave a result.
- All valid results are bit-identical (A15). Each fast loop has a test against its definition, and no golden dataset changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-performance`: NFR-PERF-002, a faster form of a stage gives bit-identical results.
- `nfr-performance`: NFR-PERF-016 (new), the limited time of one detection.

## Impact

- `oosst-core`: `vision/binary.rs`, `vision/circle.rs`, `vision/d1`, `vision/d2.rs`, `vision/d3.rs`.
- No protocol, setting or data format changes.

Timing tests of the core in release mode (p50):

| Stage | Raspberry Pi 4 before | Raspberry Pi 4 after | Development computer before | Development computer after |
|---|---|---|---|---|
| D1, ROI 200×200 | 0.77 ms | 0.53 ms | 0.135 ms | 0.094 ms |
| D1, full frame | 2.45 ms | 1.31 ms | 0.498 ms | 0.223 ms |
| D2, track ROI | 0.78 ms | 0.62 ms | 0.148 ms | 0.100 ms |
| D3, full frame, known radius | 5.47 ms | 1.03 ms | 0.584 ms | 0.212 ms |
| D3, full frame, no hints | 7.14 ms | 2.80 ms | 1.106 ms | 0.637 ms |

A comparison of the former and the new code gave the same bits for all results of D1, D2 and D3 in 6000 random frames (discs, impostors, straight edges, ramps and noise; 49 981 calls). The slowest D2 call took 10.5 s before and 0.05 s after. Before, 106 of the 37 981 D2 calls took more than 0.1 s; none of them gave a result.

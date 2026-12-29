# Tasks

## 1. Core

- [x] 1.1 `select.rs`: `disc_look`; `Quality::axis_ratio` from D1 (FR-DET-018)
- [x] 1.2 `search.rs`: order by the look, second global threshold, gates before the order
- [x] 1.3 Tests: round objects, brighter wall, object that the gate refuses
- [x] 1.4 Load test without a target in the image (design D2)

## 2. Small frames

- [x] 2.1 Use the two steps for each frame width; noise filter in the reduced image (FR-DET-015)
- [x] 2.2 No threshold that only divides noise (design D3)
- [ ] 2.3 Measure 640×480 at 100 fps on a Raspberry Pi 4 without a target in the image: 0 dropped frames

## 3. Documents

- [x] 3.1 docs/08 §3, changelog fragment

## 4. Test with the camera

- [ ] 4.1 The owner tests in a room with round dark objects near the target, on more than one system

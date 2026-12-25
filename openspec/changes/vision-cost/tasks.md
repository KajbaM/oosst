## 1. Faster detection with the same results

- [x] 1.1 D1: histogram, mask and morphology, with tests against the definition for each pixel
- [x] 1.2 D2: samples, derivative and early end of the score, with exact-equality tests
- [x] 1.3 D3: block sums, gradients, votes and distances, with exact-equality tests
- [x] 1.4 Measure on a Raspberry Pi 4 before and after

## 2. Limited time of one detection

- [x] 2.1 D2: no second pass for a circle that is larger than the search area, with a test that failed before
- [x] 2.2 D2: no rays for an expected radius that does not fit the search area, with an exact-equality test

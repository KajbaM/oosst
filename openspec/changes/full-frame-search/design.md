# Design: full-frame search

## D1. Find small, confirm large

The reduction is the largest power of two, up to 8, that keeps the smallest disc at a radius of 3.5 px or more and the reduced image at a width of 480 px or more. The smallest disc comes from the locked scale (r_expected − 25 %) or from `d1.r_min_pct`.

D1 runs on the reduced image with Otsu and, with a known radius, with the local threshold. It accepts a circularity of 0.6, because the confirmation decides. It refuses a contrast below 6 grey levels: noise in blank paper makes such areas, and a confirmation of each of them costs time. The four candidates with the highest selection score (FR-DET-006) go to the confirmation.

The confirmation is the configured detector in a square of `tracking.roi_factor` · r around the candidate, as in track mode. So the centre, the radius and the confidence have the accuracy of track mode, and the settings of the user have the same effect.

## D2. D3 does not find

In 6 synthetic scenes with 5 frames each, D3 on the reduced image found at most one frame more than D1 in two scenes and fewer in the others. With much noise it needed up to 30 ms, and up to 600 ms without a known radius. It stays the fallback in the confirmation (`detector.cascade_fallback`).

## D3. Small frames

The direct search of a 640×480 frame needs less than 1 ms. It stayed at first. `round-object-search` changed this on 2026-12-29: small frames use the two steps too, and the smallest reduced width is 320 px (its design D4).

## D4. Load test

1920×1080 at 120 fps for 20 s, MJPEG frames of 1 MB with much noise, release build, 3 helper threads for the decode (`nfr_perf_018_large_frames_lose_no_frame` with `OOSST_DECODE_NOISE=6`):

| Image | Dropped frames before | Dropped frames now |
|---|---|---|
| No target, so each frame has a full-frame search | 438 | 0 |
| Target | 3 | 0 |

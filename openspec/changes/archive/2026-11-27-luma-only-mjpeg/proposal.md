# Proposal

## Why

docs/08 §2 asks for a luma-only MJPEG decode. The station decoded each MJPEG frame to RGB with the `image` crate, converted it to luma and copied it, which costs time in the vision thread (NFR-PERF-002). The budget benchmark measured a luma-only decode, so it did not show this cost. D2 also allocated two buffers for each ray and computed the ray directions for each pass.

## What Changes

- The station decodes MJPEG with zune-jpeg and the luma output colour space, into the reused frame buffer. A frame of another size is refused.
- The budget benchmark decodes into a reused buffer, as the station does.
- D2 computes the ray directions once and reuses its per-ray buffers. The results are bit-identical; a pinned A/B run of `d2_track_roi_free` gives −6.8 %.
- `openspec/GAPS.md` has the current budget numbers of the development machine.

## Capabilities

### Modified Capabilities

- `capture`: FR-CAP-004.

## Impact

Station `camera/luma.rs`, `Cargo.toml`; core `vision/d2.rs`, `benches/common/mod.rs`, `benches/budgets.rs`; docs/08 §2; `openspec/GAPS.md`.

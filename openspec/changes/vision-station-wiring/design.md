## Context

The station builds `oosst_core::vision::Tracker` in `camera/platform.rs` and feeds frames through `Tracker::process`. `main.rs` forwards only released valid samples to the session actor as `CameraAim` with x and y. `camera/platform.rs` has its own `decode_luma`, with Y16 fixed at 10 bits. Frame time `t_us` is the arrival time. The core already has `vision::luma`, the one-frame look-ahead, `interpolated_join`, and `FusedDetector::request_debug` and `take_debug`.

## Goals / Non-Goals

**Goals:**
- Every tracker output reaches the actor and the hub without information loss.
- The vision thread does not block, and does no debug work without a request (rule A4).

**Non-Goals:**
- New detection algorithms or new gate rules.
- Hardware validation.

## Decisions

1. **Forward one sample per frame, valid or rejected.** Replace `CameraAim {x, y}` with a sample that holds position, raw pixels, flags, reject reason and frame seq. Reason: the aiming state machine needs every frame (docs/08 §7). Alternative: a separate reject counter message. Rejected because the state machine needs ordered per-frame input.
2. **Provisional samples come from the core look-ahead.** The camera thread sends the held sample as provisional, then the classified sample or a retraction. The hub keeps the existing rule: `spike_delay` clients get only classified samples, with NaN for a retracted one (docs/17 §3). Alternative: classify in the hub. Rejected because classification belongs to the core (rule A2).
3. **Debug data is armed per frame from an atomic flag.** The camera thread reads one flag per frame. When it is set, it calls `request_debug` and sends the `DebugFrame` to the preview thread through a bounded drop-oldest queue with a counter (rule A4, A10). The preview thread encodes the mask PNG and limits it to 5 fps.
4. **Luma through the core extractor into a reused buffer.** Delete the station `decode_luma`. MJPEG keeps the station JPEG decoder, then passes the luma plane. Y16 bit depth is a core settings key with default 10 (rule A3).
5. **Frame time.** Use the V4L2 buffer timestamp and its source flag. Subtract half the exposure time for an end-of-exposure stamp. Map it to the session clock. If the driver gives no usable time, use the arrival time, set a flag and count it.

## Risks / Trade-offs

- [Rejected samples raise actor load at 250 fps] → Samples already go through a bounded queue. Measure the queue depth in the existing pipeline test.
- [Protocol change breaks old clients] → All new fields are optional. Provisional samples go only to clients that ask for `spike_delay: false`.
- [Exposure time is unknown on some cameras] → Use the exposure control read-back. If no value exists, use the end-of-frame stamp and set the fallback flag.

## Migration Plan

No data migration is necessary. The `aim.v1` record already has flags and raw pixels. Deploy as one station and web release.

## Why
On 2026-12-20 the station captured 120 fps on a Raspberry Pi 4 when the saved camera mode was 60 fps. The camera was a USB 3 UVC camera (1bcf:0b31) with the default frame interval 1/120. The cause is general for UVC cameras on Linux. The driver sets the default frame interval of the frame size on each `VIDIOC_S_FMT` (`uvc_v4l2_try_format`). The station set the format and the frame interval when you selected the mode, but the pipeline opened the device again and set only the format. Thus each camera mode with a frame rate lower than the default interval ran at the default rate. The frame period of the pipeline also came from the saved mode, not from the driver.

## What Changes
- Each V4L2 open sets the format and then the frame interval: the mode selection, the preview frame and the pipeline (FR-CAP-002).
- The pipeline takes its frame period from the interval that the driver gives back. When the driver applies another interval than the saved mode, the station logs a warning with both values (A10).
- A driver that refuses the interval gives an error that names the frame rate.
- FR-CAP-002 gets the scenario "Each open keeps the selected frame rate".

## Impact
Capabilities: capture (FR-CAP-002). Code: `crates/oosst-station/src/camera/v4l2.rs` and the new `crates/oosst-station/src/camera/v4l2_mode.rs`. Windows (Media Foundation) is not affected: it selects one native media type with the frame rate. No change to `oosst-core`, the protocol or the stored data.

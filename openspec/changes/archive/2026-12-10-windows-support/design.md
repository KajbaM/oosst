# Design

## Context

Measured on 2026-12-01:

- The station builds and passes `cargo xtask ci` and `cargo xtask web` on `windows-latest` (CI run 46664887050). The Windows e2e run had 11 failures (openspec/GAPS.md).
- Camera: `camera/native_other.rs` is the adapter on Windows. Each device call returns an error. The simulator camera works.
- Audio: `audio.rs` uses miniaudio. miniaudio has a WASAPI backend, so the native microphone path compiles on Windows today. Nobody has run it on Windows.
- Storage: `locations::os_folders` reads `HOME` and the XDG variables only. Windows does not set `HOME`, so the library and the settings go to the temp folder. docs/16 §2 asks for `%LOCALAPPDATA%\OOSST\`.
- Development machine: Linux with the `x86_64-pc-windows-gnu` Rust target, Wine 9.0, QEMU and `/dev/kvm`. `mingw-w64` and `swtpm` are not installed.

## Goals / Non-goals

Goals:
- Windows 10 and Windows 11, x64 (NFR-PORT-001). The minimum is Windows 10 22H2 (build 19045). The adapters use no API that Windows 11 adds; a Windows 11-only feature needs a runtime check and a Windows 10 path.
- A Media Foundation camera adapter behind the existing seam (`camera/native` functions and the `FrameSource` trait), with KS controls.
- Verified WASAPI capture through miniaudio, with the same loss and reopen rules as on Linux.
- Correct Windows folders.
- A local Windows test loop, so that CI runs only confirm.

Non-goals: macOS (Q-PLAT-1), Windows on ARM, DirectShow capture, WASAPI exclusive mode, the Windows tray icon (a separate change), the MSI (`distribution-packaging` 3.1).

## Decisions

### 1. API crate: `windows` (ADR-019)

The camera adapter uses the `windows` crate (Microsoft, MIT or Apache-2.0) with the features for Media Foundation, DirectShow camera interfaces, COM and the configuration manager. `windows-sys` stays for the plain Win32 calls that the station has today (disk space, timer resolution).

Rejected:
- `nokhwa`: it hides the sample time and the device timestamp (A7 needs both) and has no full KS control model.
- `windows-sys` only: it has no COM interface wrappers, so each `IMF*` call needs hand-written vtables.

The `windows` crate is large, so the station enables only the needed features. `cargo deny check` must pass when the crate is added.

### 2. Module layout

- `camera/mf_model.rs` (compiled on Windows and in tests): pure functions with no Windows calls. The Linux CI tests them.
  - Media subtype GUID to the V4L2 FourCC of `SourceFormat` (`MJPG`, `YUY2` to `YUYV`, `UYVY`, `NV12`, `I420` and `IYUV` to `YU12`, `L8`, `Y800` and `Y8` to `GREY`, `L16` and `Y16` to `Y16 `).
  - USB identity from the symbolic link (`\\?\usb#vid_0c46&pid_64ab&mi_00#...`) to `DeviceIdentity` and the stable camera id of docs/21 Q-CAP-1. The id uses `nodes::fallback_id`, so `nodes.rs` compiles on Windows too.
  - Exposure: the log2-seconds value of `CameraControl_Exposure` to µs and back (docs/14 §8.2).
  - The KS control table: property id, stable key, unit and display conversion, in the same control model as V4L2. The key is the V4L2 control id of the same function. A KS function without a V4L2 control gets a key of the KS block (`0x0098_1a00`). The exposure is a menu of the log2 values with the µs as labels.
  - Time: 100 ns QPC units to µs, and the device timestamp to `DriverStamp` (end of exposure, docs/21 A-CAP-1).
- `camera/media_foundation.rs` (`#[cfg(windows)]`): the device calls. It replaces `native_other.rs` on Windows. `native_other.rs` stays for other platforms.
- `camera.rs` selects the native module by `cfg` (Linux: `v4l2`, Windows: `media_foundation`, else `native_other`).

### 3. Capture path

- One capture thread (T1) per open camera. The thread initialises COM in the multithreaded apartment and calls `MFStartup` through a process-wide reference count.
- The thread opens an `IMFSourceReader` in asynchronous mode on the device source. `next_frame` keeps one `ReadSample` request in the reader and waits for the result with the loss timeout. The callback runs on a Media Foundation work queue thread. It only sends the sample, the stream flags and the arrival instant through a bounded channel (4 entries) and never waits; a full channel is counted (A4, A10). No lock is added.
  - Change of 2026-12-04 (task 2.1): the first version used the synchronous mode. A synchronous `ReadSample` has no timeout. In the Windows 10 VM, neither `IMFMediaSource::Shutdown` nor `IMFSourceReader::Flush` on another thread ended a blocked `ReadSample` (`Flush` blocked too). A stalled camera then blocked the capture thread for ever, and the loss rule below could not apply.
- The reader delivers the native media type without a conversion (`MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING` off), so MJPEG stays compressed and the vision worker decodes luma as on Linux.
- `RawFrame.bytes` is the contiguous buffer of the sample. `sequence` counts the samples; a `MF_SOURCE_READERF_STREAMTICK` flag or a timestamp gap of more than 1.5 frame periods counts as a driver drop. The frame period of this rule is the median of the last 5 frame intervals, but not shorter than the nominal period of the mode. Change of 2026-12-04: with the nominal period, a camera with a dynamic frame rate (auto exposure in low light) counted 1090 drops in 1192 frames in the Windows 10 VM. That camera ran at 15 fps in a 30 fps mode. The low delivered rate shows in the frame rate warning (FR-CAP-012) instead.
- Frame time (A7, docs/08 §1): the sample attribute `MFSampleExtension_DeviceTimestamp` (QPC, 100 ns) when the driver sets it, else the sample time. `driver_origin_us` reads `QueryPerformanceCounter` at the origin instant, so the pipeline maps the stamp to the session clock as on Linux. Without either value, the arrival instant is the frame time and the frame is flagged (FR-CAP-003).
- Thread priority: `SetThreadPriority` with `THREAD_PRIORITY_TIME_CRITICAL` for T1 (docs/14 §3). The station already sets the 1 ms timer resolution.
- Exposure read-back: a helper thread reads `CameraControl_Exposure` every 1 s, as the V4L2 adapter does. The capture thread only loads the last value.
- Loss: a failed `ReadSample`, a failed status in the callback, `MF_SOURCE_READERF_ERROR`, an `MEVideoCaptureDeviceRemoved` event or no frame for 4 frame periods (the `lost_timeout` rule of the V4L2 adapter, 2 s for the first frame) ends the source. The pipeline reopens the device as on Linux.

### 4. Enumeration, presence and hot-plug

- `enumerate` and `modes` use `MFEnumDeviceSources` with the video capture attribute and the native media types of the first video stream.
- `presence` must not open the device (FR-CAP-001). It lists the device interfaces of `KSCATEGORY_VIDEO_CAMERA` with `CM_Get_Device_Interface_List` and compares the symbolic links. The 500 ms watcher of docs/14 §8.1 calls it. No device notification window is used in this change.

### 5. Controls (KS)

- `controls` and `set_control` get `IAMCameraControl` and `IAMVideoProcAmp` from the media source. They map each property to the control model of docs/14 §8.2 (key, name, type, min, max, step, default, current, flags, unit).
- Auto modes are applied before manual values, then read back. A mismatch is reported (docs/16 §4.7). `camera.reapply_on_open` applies as on Linux.
- Exposure shows µs and the native log2 value.

### 6. Audio (WASAPI through miniaudio)

- No new adapter. miniaudio selects WASAPI on Windows. The task verifies the shared-mode period, the stop callback, the 500 ms loss rule and the 1 s reopen on a real microphone.
- The camera microphone preference (docs/21 Q-AUD-1) needs the USB identity of each input, as on Linux. A name match alone is not sufficient: Windows often names the input of a camera "Microphone (USB Audio Device)", without the product name of the camera.
- The adapter reads the WASAPI endpoint id of each input from the miniaudio device id. The device instance id of the endpoint is `SWD\MMDEVAPI\<endpoint id>`. The configuration manager (`CM_Locate_DevNodeW`, `CM_Get_Parent`, `CM_Get_Device_IDW`) gives the chain of parents. The first `USB\VID_…&PID_…` parent gives the vendor id and product id. A parent that is not composite gives the serial number. The core rule `camera_microphone` then matches the input and the camera by vendor id and product id, as on Linux (`audio/endpoint.rs`, Linux tests; `audio/windows_endpoint.rs`).
- The device identity has no container id field. The parent chain gives the same result for a USB camera and needs no change of the stored identity (A12). Change of 2026-12-08: before, this decision used the container id.

### 7. Folders

`os_folders` on Windows: the settings in `%APPDATA%\OOSST\`, the library in `%LOCALAPPDATA%\OOSST\` (docs/16 §2). A missing variable falls back to the folder of the executable, never to the temp folder. The function takes the environment as input, so a Linux test covers the Windows rule.

### 8. Toolchain and test loop

1. Linux, every edit: `cargo clippy --target x86_64-pc-windows-gnu --workspace --all-targets -- -D warnings` (needs `mingw-w64` for the linker and `dlltool`). The pure `mf_model` tests run in the normal Linux `cargo test`.
2. Linux, smoke: build the `x86_64-pc-windows-gnu` test binaries and run them with Wine (`CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=wine`). Wine is not used for camera results: its Media Foundation capture is not reliable.
3. Two VMs on QEMU/KVM (`qemu-xhci`, USB passthrough of the camera and the microphone): Windows 10 22H2 and Windows 11 (UEFI and `swtpm`). Each VM runs the MSVC toolchain, `cargo xtask ci`, `cargo xtask web`, the e2e suite and the manual device checks. The Windows 10 VM is the main development VM, because it is the older API level; the Windows 11 VM confirms each batch. The VM start script is in `tools/vm/`. The same folder has an Ubuntu 22.04 VM and `test-all.sh`, one command for the gates on the host and in the VMs (`m9-hardening-release` task 1.5).
4. CI on `windows-latest` (MSVC) confirms once per batch (memory rule: no trial and error on CI).

Timing results in the VM are not valid for NFR-LAT or NFR-PERF. The release checklist (docs/19 §8) runs on real PCs with Windows 10 and Windows 11.

## Risks / Trade-offs

- [The driver does not set `MFSampleExtension_DeviceTimestamp`] → Use the sample time; measure the offset with the tap test (FR-CAL-006); record the camera in docs/21.
- [MJPEG sample buffers are not contiguous] → Copy with `ConvertToContiguousBuffer` once per frame; measure the cost against NFR-PERF-002.
- [USB passthrough limits the frame rate in the VM] → Use the VM for function, not for 250 fps checks.
- [The `windows` crate adds build time] → Enable only the needed features; the crate is a Windows-only dependency.
- [A Windows 10 camera driver gives no `MFSampleExtension_DeviceTimestamp`] → The sample time fallback of decision 3 applies; the device checks run on both Windows versions.
- [Windows 10 has no Microsoft security updates for home users after the end of the extended updates (2026-10-13)] → The station still supports it (owner decision 2026-12-01); the user guide states the supported versions.
- [`bindgen` 0.71 (through `om-fork-ep-miniaudio-sys`) makes opaque structs with libclang 22 or newer, and the miniaudio crate then does not compile] → The VMs use LLVM 18.1.8. If the `windows-latest` runner moves to LLVM 22, pin its LLVM too, or update the miniaudio crate to `bindgen` 0.72.1 or newer.
- [Two Windows toolchains (GNU for local checks, MSVC for CI and release)] → Release builds use MSVC only. The GNU target is for local checks.

## Open questions

- Q-PLAT-2 has the status Decided while this change runs. It gets the status Closed when the hardware checks pass.

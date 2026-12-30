//! The input that the sound server connects to the capture (FR-CAP-014).
//!
//! The station opens the system default input without a name, and the sound
//! server selects the input. PulseAudio and PipeWire can move the stream to
//! another input at any time, for example when the user connects a headset
//! and it becomes the default. miniaudio does not report the move, so the
//! capture worker asks the client library.

use miniaudio::Device;
#[cfg(target_os = "linux")]
use miniaudio::RawDevice;
#[cfg(target_os = "linux")]
use std::ffi::{c_char, c_void, CStr};

/// The Windows build of miniaudio has no PulseAudio backend. There, the
/// input list tells the default input.
#[cfg(not(target_os = "linux"))]
pub(super) fn current(_device: &Device) -> Option<String> {
    None
}

/// `pa_threaded_mainloop_lock` and `pa_threaded_mainloop_unlock`.
#[cfg(target_os = "linux")]
type LockProc = unsafe extern "C" fn(*mut c_void);
/// `pa_stream_get_device_name`.
#[cfg(target_os = "linux")]
type NameProc = unsafe extern "C" fn(*mut c_void) -> *const c_char;

/// The server id of the input that gives the sound of `device` now. `None`
/// for another backend than PulseAudio, and while the stream is not ready.
/// It does not ask the server: the client library knows the input.
#[cfg(target_os = "linux")]
pub(super) fn current(device: &Device) -> Option<String> {
    let raw: *const RawDevice = std::ptr::from_ref::<RawDevice>(device);
    // SAFETY: `RawDevice` is `repr(transparent)` over an initialised
    // `ma_device`, and its context lives as long as the device. `backend`
    // tells that the members `pulse` of both unions are the active ones.
    // miniaudio writes these pointers only before the device is ready and
    // when it closes the device. The caller has the device, so neither
    // occurs now.
    let (lock, unlock, name, mainloop, stream) = unsafe {
        let device = raw.cast::<miniaudio_sys::ma_device>();
        let context = (*device).pContext;
        if context.is_null() || (*context).backend != miniaudio_sys::ma_backend_pulseaudio {
            return None;
        }
        let pulse = &raw const (*context).__bindgen_anon_1.pulse;
        (
            (*pulse).pa_threaded_mainloop_lock?,
            (*pulse).pa_threaded_mainloop_unlock?,
            (*pulse).pa_stream_get_device_name?,
            (*pulse).pMainLoop.cast::<c_void>(),
            (*device)
                .__bindgen_anon_1
                .pulse
                .pStreamCapture
                .cast::<c_void>(),
        )
    };
    if mainloop.is_null() || stream.is_null() {
        return None;
    }
    // SAFETY: the pointers are the functions of the loaded client library
    // with these types. The lock of the main loop protects the stream and
    // the text of the name, so the copy is complete before the unlock. The
    // copy is short, so the audio callback does not wait (A4).
    unsafe {
        let lock = std::mem::transmute::<unsafe extern "C" fn(), LockProc>(lock);
        let unlock = std::mem::transmute::<unsafe extern "C" fn(), LockProc>(unlock);
        let name = std::mem::transmute::<unsafe extern "C" fn(), NameProc>(name);
        lock(mainloop);
        let text = name(stream);
        let id = (!text.is_null()).then(|| CStr::from_ptr(text).to_string_lossy().into_owned());
        unlock(mainloop);
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use miniaudio::{Backend, Context, DeviceConfig, DeviceType};

    #[test]
    fn fr_cap_014_another_backend_has_no_server_id() {
        let context = Context::new(&[Backend::Null], None).expect("null backend");
        let mut config = DeviceConfig::new(DeviceType::Capture);
        config.set_data_callback(|_, _, _| {});
        let device = Device::new(Some(context), &config).expect("null device");
        assert_eq!(current(&device), None);
    }
}

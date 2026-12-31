//! A removed USB microphone ends the ALSA capture (FR-CAP-008,
//! NFR-REL-003).
//!
//! The read loop of miniaudio (`ma_device_read__alsa`) tries each error of
//! `snd_pcm_readi` again, except `-EPIPE` (overrun). A removed device gives
//! `-ENODEV` for each read, so the loop never ends: its thread uses a full
//! CPU core, and the close of the input waits for it without a limit. Then
//! the station cannot open the microphone again until a restart.
//!
//! PulseAudio and PipeWire do not use this loop. A computer without a sound
//! server does, for example Raspberry Pi OS Lite.
//!
//! miniaudio calls ALSA through function pointers in its context.
//! [`end_after_loss`] puts [`read`] in the place of `snd_pcm_readi`. `read`
//! reports a lost device as an overrun. miniaudio then recovers the stream.
//! For a removed device the recovery fails, and the loop ends.
//!
//! miniaudio does not tell a real overrun either: the sound card had to drop
//! sound, because the capture thread was late. `read` counts it (A10).

use libc::{c_long, c_ulong, c_void};
use miniaudio::{Context, RawContext};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

/// `snd_pcm_readi` of alsa-lib.
type ReadProc = unsafe extern "C" fn(*mut c_void, *mut c_void, c_ulong) -> c_long;

/// The address of `snd_pcm_readi`. Each context loads alsa-lib, and all
/// contexts that are open at the same time have the same library.
static REAL: AtomicUsize = AtomicUsize::new(0);

/// The overruns of all ALSA inputs since the start of the station.
static OVERRUNS: AtomicU64 = AtomicU64::new(0);

/// How often a sound card dropped sound since the start of the station.
pub(super) fn overruns() -> u64 {
    OVERRUNS.load(Ordering::Relaxed)
}

/// The result that miniaudio gets for the ALSA result `result`. miniaudio
/// handles `-EAGAIN` and `-EPIPE`, and `-EINTR` needs only a new read.
/// Each other error stays until the stream recovers.
fn result_for_miniaudio(result: c_long) -> c_long {
    const OVERRUN: c_long = -(libc::EPIPE as c_long);
    const KNOWN: [c_long; 3] = [OVERRUN, -(libc::EAGAIN as c_long), -(libc::EINTR as c_long)];
    if result >= 0 || KNOWN.contains(&result) {
        result
    } else {
        OVERRUN
    }
}

/// The replacement of `snd_pcm_readi`. It runs on the capture thread and
/// does not block or allocate more than the real function (A4).
unsafe extern "C" fn read(pcm: *mut c_void, buffer: *mut c_void, frames: c_ulong) -> c_long {
    let address = REAL.load(Ordering::Acquire);
    // SAFETY: `end_after_loss` stored the address of `snd_pcm_readi` before
    // it gave this function to miniaudio, and alsa-lib stays loaded while a
    // context has the pointer. The arguments come from miniaudio unchanged.
    let result = unsafe {
        let real: ReadProc = std::mem::transmute(address);
        real(pcm, buffer, frames)
    };
    if result == -(libc::EPIPE as c_long) {
        OVERRUNS.fetch_add(1, Ordering::Relaxed);
    }
    result_for_miniaudio(result)
}

/// Makes the capture devices of `context` end when their hardware goes away.
/// Call it before the device opens. Another backend than ALSA does not
/// change. Returns true for the ALSA backend.
pub fn end_after_loss(context: &mut Context) -> bool {
    let raw: *mut RawContext = std::ptr::from_ref::<RawContext>(context).cast_mut();
    // SAFETY: `RawContext` is `repr(transparent)` over an initialised
    // `ma_context`. The exclusive reference shows that no device uses the
    // context yet, so no other thread reads the pointer now. `backend`
    // tells that the member `alsa` of the union is the active one.
    unsafe {
        let context = &mut *raw.cast::<miniaudio_sys::ma_context>();
        if context.backend != miniaudio_sys::ma_backend_alsa {
            return false;
        }
        let slot = &mut context.__bindgen_anon_1.alsa.snd_pcm_readi;
        let Some(real) = *slot else { return false };
        REAL.store(real as usize, Ordering::Release);
        *slot = Some(std::mem::transmute::<ReadProc, unsafe extern "C" fn()>(
            read,
        ));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_cap_008_a_lost_alsa_device_is_an_overrun_for_miniaudio() {
        let overrun = -c_long::from(libc::EPIPE);
        for error in [libc::ENODEV, libc::EBADFD, libc::ESTRPIPE, libc::EIO] {
            assert_eq!(result_for_miniaudio(-c_long::from(error)), overrun);
        }
        for result in [0, 256, overrun, -c_long::from(libc::EAGAIN)] {
            assert_eq!(result_for_miniaudio(result), result);
        }
    }

    unsafe extern "C" fn removed(_: *mut c_void, _: *mut c_void, _: c_ulong) -> c_long {
        -c_long::from(libc::ENODEV)
    }

    unsafe extern "C" fn late(_: *mut c_void, _: *mut c_void, _: c_ulong) -> c_long {
        -c_long::from(libc::EPIPE)
    }

    /// Needs alsa-lib, but no sound card.
    #[test]
    fn fr_cap_008_the_alsa_context_calls_the_replacement() {
        let Ok(mut context) = Context::new(&[miniaudio::Backend::Alsa], None) else {
            eprintln!("SKIP: this computer has no alsa-lib");
            return;
        };
        assert!(end_after_loss(&mut context));
        assert_ne!(REAL.load(Ordering::Acquire), 0);
        let raw: *const RawContext = std::ptr::from_ref::<RawContext>(&context);
        // SAFETY: as in `end_after_loss`; the backend is ALSA.
        let slot = unsafe {
            (*raw.cast::<miniaudio_sys::ma_context>())
                .__bindgen_anon_1
                .alsa
                .snd_pcm_readi
        };
        assert_eq!(slot.expect("pointer") as usize, read as *const () as usize);
        // The device goes away: miniaudio gets an overrun.
        let before = overruns();
        REAL.store(removed as *const () as usize, Ordering::Release);
        // SAFETY: `removed` uses no argument.
        let result = unsafe { read(std::ptr::null_mut(), std::ptr::null_mut(), 0) };
        assert_eq!(result, -c_long::from(libc::EPIPE));
        // A removed device is no overrun of the sound card.
        assert_eq!(overruns(), before);
        // FR-CAP-010: the sound card had to drop sound.
        REAL.store(late as *const () as usize, Ordering::Release);
        // SAFETY: `late` uses no argument.
        let result = unsafe { read(std::ptr::null_mut(), std::ptr::null_mut(), 0) };
        assert_eq!(result, -c_long::from(libc::EPIPE));
        assert_eq!(overruns(), before + 1);
    }

    #[test]
    fn fr_cap_008_another_backend_does_not_change() {
        let mut context = Context::new(&[miniaudio::Backend::Null], None).expect("null backend");
        assert!(!end_after_loss(&mut context));
    }
}

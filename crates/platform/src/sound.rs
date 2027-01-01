//! Lightweight non-blocking playback of in-memory PCM WAV buffers via Win32 `PlaySoundW` (`0%` idle CPU).
use std::sync::Mutex;
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FLAGS, SND_MEMORY, SND_NODEFAULT};

static ACTIVE: Mutex<Option<Vec<u8>>> = Mutex::new(None);

/// Plays an in-memory WAV buffer asynchronously without blocking the UI thread.
/// Stops any previous cue first so the backing buffer is never freed while Windows is reading it.
pub fn play_wav(wav: Vec<u8>) {
    if wav.len() <= 44 {
        return;
    }
    let Ok(mut slot) = ACTIVE.lock() else { return };
    unsafe {
        // Synchronously stop any prior async sound before replacing its memory buffer.
        let _ = PlaySoundW(PCWSTR::null(), None, SND_FLAGS(0));
    }
    *slot = Some(wav);
    if let Some(buf) = slot.as_ref() {
        unsafe {
            let _ = PlaySoundW(PCWSTR(buf.as_ptr() as *const u16), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
        }
    }
}

/// Immediately stops any currently playing Companion sound and frees its buffer.
pub fn stop() {
    let Ok(mut slot) = ACTIVE.lock() else { return };
    unsafe {
        let _ = PlaySoundW(PCWSTR::null(), None, SND_FLAGS(0));
    }
    *slot = None;
}

//! Spider Solitaire's sounds, played from the program's own memory (Hearts' way).
//! The tones themselves are synthesized in the core
//! (`bevel_core::spider::window::Cue`): short and soft, no samples.

use std::ptr::null_mut;
use std::sync::Once;

pub use bevel_core::spider::window::Cue;
use bevel_winkit::log::log;
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

pub fn play(cue: Cue) {
    static REPORT: Once = Once::new();
    // SAFETY: SND_MEMORY takes RIFF bytes; these live as long as the process, also after this
    // asynchronous call returns.
    if unsafe { PlaySoundW(cue.wave().as_ptr().cast(), null_mut(), SND_ASYNC | SND_MEMORY | SND_NODEFAULT) } == 0 {
        REPORT.call_once(|| log("Spider Solitaire: Windows could not play the game's sounds"));
    }
}

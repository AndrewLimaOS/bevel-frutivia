//! The test seam, compiled only into a build for the trials (`cargo build --features test-seam`,
//! used by `private\probes\restore-taskbar\trial.ps1` with a target folder of its own; never by
//! `tools\install.ps1` or `tools\release.ps1`, which refuse a file that holds `TEST_BUILD_MARK`, as
//! they refuse every program built by `cargo test`). The released program has none of this (the
//! review of 2026-12-06, finding 1); with Bevel95's test switch set it refuses (`decide::mode`).
//!
//! Such a build acts only inside an explicit scratch folder (`BEVEL95_SETUP_TEST` names it;
//! `decide::scratch_ok`), against a stand-in taskbar that Bevel95 had left set to hide itself, and
//! never asks a running bar or starts a bevel95.exe.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use bevel_core::taskbar_record::{self as record, AUTOHIDE, Places, Pretend, Taskbar};
use bevel_core::taskbar_report::{Known, Outcome, View};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::{FOLDERID_LocalAppData, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows_sys::core::PWSTR;

/// The mark by which `tools\no-test-build.ps1` knows a build for the tests (the same as winkit's
/// scratch folder's name): a trial build is never installed or packed.
pub const TEST_BUILD_MARK: &str = "bevel95-tests-localappdata";

/// Whether this trial build's test mode may run here (`decide::scratch_ok` with the real local
/// application data folder as Windows knows it, not as LOCALAPPDATA says).
pub fn scratch_ok(local: &Path, exe_dir: Option<&Path>) -> bool {
    std::hint::black_box(TEST_BUILD_MARK);
    let Some(scratch) = std::env::var_os("BEVEL95_SETUP_TEST").map(PathBuf::from) else { return false };
    crate::decide::scratch_ok(&scratch, local, exe_dir, real_local().as_deref())
}

/// %LOCALAPPDATA% as Windows knows it (FOLDERID_LocalAppData).
fn real_local() -> Option<PathBuf> {
    let mut path: PWSTR = null_mut();
    // SAFETY: Windows allocates the string; it is read up to its terminating null and then freed
    // with CoTaskMemFree, as the API requires.
    unsafe {
        let ok = SHGetKnownFolderPath(&FOLDERID_LocalAppData, KF_FLAG_DEFAULT as u32, null_mut(), &mut path) == 0 && !path.is_null();
        let result = ok.then(|| {
            let len = (0..).take_while(|&i| *path.add(i) != 0).count();
            PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(path, len)))
        });
        CoTaskMemFree(path as *const _);
        result
    }
}

/// The restore here against the stand-in taskbar (scratch records only), as `guard` allows (None:
/// skipped, as in the real watch mode).
pub fn restore(places: &Places, known: Known, guard: crate::restore::Guard) -> Option<(record::Restored, Outcome)> {
    let pretend = Pretend(Cell::new(AUTOHIDE));
    let restored = crate::restore::guarded(guard, || record::restore_with(&pretend, places, &|_| {}))?;
    Some((restored, crate::restore::seen_after(restored, &PretendView(&pretend), known)))
}

/// The bar's window class in a trial build's watch mode: the trials' own (`dummybar.ps1` makes a
/// window of it), never the real bar's, which `--restore` and the person's mode look for.
pub const TRIAL_BAR_CLASS: &str = "Bevel95.TrialBar";

/// The bar's place in a trial build's watch mode: a name of the trials' own, never the real bar's
/// (`taskbar_record::PLACE_NAME`, which the person's running bar holds); `trial.ps1` holds it to stand
/// for a new bar that has taken over.
pub const TRIAL_PLACE: &str = "Local\\Bevel95.Trial.Place";

/// The look at the stand-in taskbar.
struct PretendView<'a>(&'a Pretend);

impl View for PretendView<'_> {
    fn explorer(&self) -> bool {
        true
    }
    fn visible(&self) -> bool {
        true
    }
    fn autohide(&self) -> Option<bool> {
        Some(self.0.state() & AUTOHIDE != 0)
    }
}

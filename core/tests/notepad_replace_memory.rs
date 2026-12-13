//! Notepad's Replace All on one very long line keeps no bookkeeping per place (an outside review of
//! 2026-12-12, fifth round, item 9: replacing every character of a 16 MiB line could take about
//! 1.25 GiB of temporary bookkeeping, although Undo keeps only 50 steps). The memory held is
//! counted by this test's own allocator; the peak beyond what was held before Replace All must be
//! a small multiple of the text.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use bevel_core::notepad::NotepadWindow;
use bevel_core::notepad::encoding::{Ansi, decode};
use bevel_core::notepad::find::Search;

/// Counts the bytes held on the heap (the test's own allocator).
struct Counting;

static HELD: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let now = HELD.fetch_add(l.size(), Ordering::Relaxed) + l.size();
        PEAK.fetch_max(now, Ordering::Relaxed);
        // SAFETY: passed on to the system's allocator unchanged.
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        HELD.fetch_sub(l.size(), Ordering::Relaxed);
        // SAFETY: as above.
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

#[test]
fn replace_all_on_a_16_mib_line_needs_a_small_multiple_of_the_text() {
    const LEN: usize = 16 * 1024 * 1024;
    let icon = bevel_core::fb::Icon { width: 16, height: 16, pixels: vec![0; 256] };
    let mut w = NotepadWindow::new(bevel_core::theme::Era::Win98, icon);
    w.opened(decode(&vec![b'a'; LEN], &Ansi::cp1252()), "C:\\long.text");
    let before = HELD.load(Ordering::Relaxed);
    PEAK.store(before, Ordering::Relaxed);
    let n = w.replace_all(&Search { what: "a".into(), match_case: false, down: true }, "b");
    let peak = PEAK.load(Ordering::Relaxed) - before;
    assert_eq!(n, LEN);
    assert!(w.text.line(0).bytes().all(|b| b == b'b') && w.text.line(0).len() == LEN);
    println!("Replace All of {LEN} places: {:.1} MiB at the peak beyond the text", peak as f64 / 1_048_576.0);
    assert!(peak <= 6 * LEN, "{peak} bytes at the peak for a {LEN}-byte text");
    // One Undo step takes it all back.
    assert!(w.undo());
    assert!(w.text.line(0).bytes().all(|b| b == b'a') && w.text.line(0).len() == LEN);
    assert!(!w.undo(), "one step");
}

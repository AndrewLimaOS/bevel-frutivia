//! restore-taskbar.exe asks the first taskbar window whether it answers with the same code as the
//! bar (a review of round 2 of the repairs after an outside review of 2026-12-12: this program's
//! taskbar had no probe at all, and its restore showed Windows' taskbar only after the calls that
//! wait on that window). The program has no other file of Bevel95's to share the Windows calls from
//! (only the core, which has no Windows types), so the probe is a copy, kept equal here.

/// The text between the two markers.
fn probe_in(src: &str) -> &str {
    let begin = "// first_answers_of: begin";
    let end = "// first_answers_of: end";
    let from = src.find(begin).expect("the begin marker") + begin.len();
    let to = src.find(end).expect("the end marker");
    &src[from..to]
}

#[test]
fn the_probe_is_the_bars_own() {
    let mine = include_str!("../src/restore.rs");
    let bars = include_str!("../../../platform/win/src/explorer.rs");
    let probe = probe_in(mine);
    assert_eq!(probe, probe_in(bars), "the two copies of first_answers_of differ");
    assert!(probe.contains("FindWindowExW(null_mut(), null_mut(), class.as_ptr(), null())"));
    assert!(probe.contains("IsHungAppWindow(first)") && probe.contains("first_answers_by("));
    assert!(!probe.contains("main_tray") && !probe.contains("explorer_tray"));
}

/// The restore here shows Windows' taskbar first, proves the first window before its own ABM_REMOVE,
/// and its taskbar proves the first window (the record's code asks it before every state call).
/// The proof, the strip and the setting go in the core's order (`record::give_back`), tested by
/// behaviour there and below (the fifth round replaced the order's text check); what stays a look at
/// the source: the taskbar is shown before the guard, and the program's calls go through it.
#[test]
fn the_restore_here_shows_first_and_proves_before_it_waits() {
    use bevel_core::taskbar_record as record;
    // The order, driven: a taskbar that does not answer is never asked for the strip.
    for answers in [true, false] {
        let steps = std::cell::RefCell::new(Vec::new());
        record::give_back(|| {}, || {}, || answers, || steps.borrow_mut().push("remove"), || {}, || steps.borrow_mut().push("restore"));
        assert_eq!(steps.take(), if answers { vec!["remove", "restore"] } else { vec!["restore"] });
    }
    let src = include_str!("../src/restore.rs");
    let here = &src[src.find("Mode::Real => {").unwrap()..src.find("give_back_pointers();").unwrap()];
    let (shown, give_back) = (here.find("show_trays();").unwrap(), here.find("record::give_back(").unwrap());
    assert!(shown < give_back && here.contains("Windows.first_answers()") && here.contains("record::restore_with("), "{here}");
    assert_eq!(here.matches("show_trays();").count(), 1);
    assert!(src.contains("fn first_answers(&self) -> bool {\n        first_answers_of(TRAY_CLASS, RESTORE_WAITS)\n    }"));
    let look = &src[src.find("fn autohide(&self)").unwrap()..];
    assert!(look.find("first_answers_of(TRAY_CLASS, LOOK_WAITS)").unwrap() < look.find("Windows.state()").unwrap());
}

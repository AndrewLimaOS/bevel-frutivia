use super::*;
use crate::fb::Icon;
use crate::text::Fonts;
use crate::theme::WIN98;

fn fonts() -> (crate::text::Font, crate::text::Font) {
    (crate::text::stored("MS Sans Serif", 11, false).unwrap(), crate::text::stored("MS Sans Serif", 11, true).unwrap())
}

fn window(text: &str) -> NotepadWindow {
    let mut w = NotepadWindow::new(Era::Win98, Icon { width: 16, height: 16, pixels: vec![0; 256] });
    let (r, b) = fonts();
    w.layout(&Fonts { regular: &r, bold: &b });
    if !text.is_empty() {
        w.insert_text(text);
        w.history.clear();
        w.select(Pos::default(), Pos::default());
    }
    w
}

fn all(w: &NotepadWindow) -> String {
    w.text.slice_text(Pos::default(), w.text.end())
}

fn key(w: &mut NotepadWindow, k: Key) -> Vec<Effect<Part>> {
    w.key(k, Mods::default()).unwrap_or_default()
}

fn shift(w: &mut NotepadWindow, k: Key) {
    w.key(k, Mods { shift: true, ctrl: false });
}

fn ctrl(w: &mut NotepadWindow, k: Key) -> Vec<Effect<Part>> {
    w.key(k, Mods { shift: false, ctrl: true }).unwrap_or_default()
}

/// An outside audit of 2026-12-03: Cut takes the selection away only once the clipboard holds it.
/// The host's writer refusing: nothing is removed, nothing is said, nothing to undo; accepting: the
/// selection goes, and no Copy is left for the host (it was written already).
#[test]
fn cut_removes_the_selection_only_once_the_clipboard_holds_it() {
    fn refuses(_: &str) -> bool {
        false
    }
    fn takes(_: &str) -> bool {
        true
    }
    let mut w = window("one two");
    w.select(Pos::default(), Pos { line: 0, byte: 3 });
    crate::edit::set_clipboard_writer(Some(refuses));
    assert!(ctrl(&mut w, Key::Other(u16::from(b'X'))).is_empty());
    assert_eq!(all(&w), "one two", "not written: the text stays");
    assert!(w.command(Command::Cut).is_empty(), "the menu's Cut too");
    assert_eq!(all(&w), "one two");
    assert!(w.take_copy().is_none());
    crate::edit::set_clipboard_writer(Some(takes));
    assert!(w.command(Command::Cut).is_empty(), "written already: no Copy for the host");
    assert_eq!(all(&w), " two");
    crate::edit::set_clipboard_writer(None);
}

fn typ(w: &mut NotepadWindow, s: &str) {
    for c in s.chars() {
        w.typed(c);
    }
}

const BACK: Key = Key::Other(0x08);

#[test]
fn typing_enter_backspace_delete_and_tab() {
    let mut w = window("");
    typ(&mut w, "ab\rcd");
    assert_eq!(all(&w), "ab\r\ncd");
    key(&mut w, Key::Home);
    key(&mut w, BACK);
    assert_eq!(all(&w), "abcd", "Backspace at a line's start joins it to the one before");
    key(&mut w, Key::End);
    key(&mut w, Key::Left);
    key(&mut w, Key::Delete);
    assert_eq!(all(&w), "abc");
    key(&mut w, Key::Home);
    typ(&mut w, "\t");
    assert_eq!(w.caret_place(), (0, 8), "a tab goes to the next 8th cell");
    // Control characters typed (Ctrl+letters) are no text.
    typ(&mut w, "\u{1}\u{8}");
    assert_eq!(all(&w), "\tabc");
}

#[test]
fn the_caret_keys_and_words() {
    let mut w = window("one two  three\r\nfour\r\n\r\nlast line");
    ctrl(&mut w, Key::Right);
    assert_eq!(w.caret(), Pos::new(0, 4));
    ctrl(&mut w, Key::Right);
    assert_eq!(w.caret(), Pos::new(0, 9), "spaces after a word belong to it");
    ctrl(&mut w, Key::Right);
    ctrl(&mut w, Key::Right);
    assert_eq!(w.caret(), Pos::new(1, 0), "at a line's end: the next line");
    ctrl(&mut w, Key::Left);
    assert_eq!(w.caret(), Pos::new(0, 14));
    ctrl(&mut w, Key::Left);
    assert_eq!(w.caret(), Pos::new(0, 9));
    key(&mut w, Key::End);
    key(&mut w, Key::Down);
    assert_eq!(w.caret(), Pos::new(1, 4), "Down keeps to the cell it can");
    key(&mut w, Key::Down);
    key(&mut w, Key::Down);
    assert_eq!(w.caret(), Pos::new(3, 9), "and comes back to the goal cell");
    ctrl(&mut w, Key::Home);
    assert_eq!(w.caret(), Pos::default());
    ctrl(&mut w, Key::End);
    assert_eq!(w.caret(), Pos::new(3, 9));
    key(&mut w, Key::Right);
    assert_eq!(w.caret(), Pos::new(3, 9), "nothing past the end");
}

#[test]
fn page_keys_move_a_page_of_rows() {
    let text: Vec<String> = (0..100).map(|i| format!("line {i}")).collect();
    let mut w = window(&text.join("\r\n"));
    let page = w.layout.page_rows();
    assert_eq!(page, 22, "98's window: a page of 22 rows with the horizontal bar");
    key(&mut w, Key::PageDown);
    assert_eq!(w.caret().line, 22);
    assert_eq!(w.top_row(), 22);
    key(&mut w, Key::PageUp);
    assert_eq!((w.caret().line, w.top_row()), (0, 0));
    ctrl(&mut w, Key::End);
    assert_eq!(w.top_row(), 100 - 22, "the last row at the bottom");
}

#[test]
fn shift_selects_and_typing_replaces_the_selection() {
    let mut w = window("hello world");
    ctrl(&mut w, Key::Right);
    w.key(Key::Right, Mods { shift: true, ctrl: true });
    assert_eq!(w.selected_text(), "world");
    typ(&mut w, "you");
    assert_eq!(all(&w), "hello you");
    shift(&mut w, Key::Home);
    assert_eq!(w.selected_text(), "hello you");
    key(&mut w, Key::Right);
    assert!(!w.has_selection());
    assert_eq!(w.caret(), Pos::new(0, 9), "Right without Shift: to the selection's end");
}

#[test]
fn the_clipboard_goes_through_the_host() {
    let mut w = window("abc\r\ndef");
    w.select(Pos::new(0, 1), Pos::new(1, 2));
    assert_eq!(ctrl(&mut w, Key::Other(u16::from(b'C'))), vec![Effect::Copy]);
    assert_eq!(w.take_copy().as_deref(), Some("bc\r\nde"));
    assert_eq!(ctrl(&mut w, Key::Other(u16::from(b'X'))), vec![Effect::Copy]);
    assert_eq!(w.take_copy().as_deref(), Some("bc\r\nde"));
    assert_eq!(all(&w), "af");
    assert_eq!(ctrl(&mut w, Key::Other(u16::from(b'V'))), vec![Effect::Paste]);
    w.paste("1\n2\r3");
    assert_eq!(all(&w), "a1\r\n2\r\n3f", "any line break pasted becomes a line");
    ctrl(&mut w, Key::Other(u16::from(b'A')));
    assert_eq!(w.selected_text(), all(&w));
    w.command(Command::Delete);
    assert!(w.text.is_empty());
}

#[test]
fn undo_takes_back_steps_and_selects_what_came_back() {
    let mut w = window("start");
    ctrl(&mut w, Key::End);
    typ(&mut w, " more");
    assert!(w.modified());
    ctrl(&mut w, Key::Other(u16::from(b'Z')));
    assert_eq!(all(&w), "start");
    ctrl(&mut w, Key::Other(u16::from(b'Y')));
    assert_eq!(all(&w), "start more");
    assert_eq!(w.selected_text(), " more", "what came back is selected");
    // Backspaces go on in one step.
    key(&mut w, Key::End);
    for _ in 0..5 {
        key(&mut w, BACK);
    }
    assert_eq!(all(&w), "start");
    w.command(Command::Undo);
    assert_eq!(all(&w), "start more");
    // The right-click menu has Undo first, as 98's edit box.
    let m = w.context_menu(true);
    assert!(!m.entries[0].disabled && !m.entries[3].disabled);
}

#[test]
fn a_read_only_file_is_never_changed() {
    let mut w = window("");
    let d = encoding::decode(b"MZ\0\0bytes", &encoding::Ansi::cp1252());
    w.opened(d, "C:\\x\\prog.exe");
    assert_eq!(w.read_only, Some(Unfaithful::Nul));
    let before = all(&w);
    typ(&mut w, "x\r");
    key(&mut w, Key::Delete);
    key(&mut w, BACK);
    ctrl(&mut w, Key::Other(u16::from(b'A')));
    assert!(ctrl(&mut w, Key::Other(u16::from(b'X'))).is_empty());
    assert!(ctrl(&mut w, Key::Other(u16::from(b'V'))).is_empty());
    w.paste("pasted");
    w.command(Command::TimeDate);
    assert_eq!(all(&w), before);
    assert!(!w.modified());
    assert_eq!(ctrl(&mut w, Key::Other(u16::from(b'C'))), vec![Effect::Copy], "Copy still works");
    assert_eq!(w.title(), "prog - Notepad");
}

#[test]
fn word_wrap_wraps_at_the_window_and_shows_one_bar() {
    let line: String = (1..=30).map(|i| format!("word{i:02}abc ")).collect();
    let mut w = window(&line);
    assert!(w.layout.hbar.is_some());
    assert!(w.bar_enabled(Axis::H), "a long line: the horizontal bar works");
    assert!(!w.bar_enabled(Axis::V));
    w.command(Command::WordWrap);
    assert!(w.wrap && w.layout.hbar.is_none());
    assert_eq!(w.layout.cells(), 71);
    assert_eq!(w.layout.page_rows(), 23, "23 rows without the horizontal bar");
    assert_eq!(w.text.total_rows(), 5, "7 words a row");
    ctrl(&mut w, Key::End);
    assert_eq!(w.caret_place(), (4, 20));
    key(&mut w, Key::Home);
    assert_eq!(w.caret(), Pos::new(0, 280));
    key(&mut w, Key::Up);
    key(&mut w, Key::End);
    assert_eq!(w.caret_place(), (3, 70), "End stays at the wrapped row's end");
}

/// Up or Down onto a wrapped row whose break is a hanging space (past the 71st cell), with the goal
/// past its letters: the caret stops where End puts it, after the hanging space and still on that
/// row (the edit control's soft break), never at the next row's start.
#[test]
fn up_and_down_stop_at_a_hanging_spaces_row_end() {
    let text = format!("{} b\n{}", "a".repeat(71), "c".repeat(75));
    let mut w = window(&text);
    w.command(Command::WordWrap);
    assert_eq!(w.text.total_rows(), 4, "71 a's | b | 71 c's | 4 c's");
    key(&mut w, Key::End);
    assert_eq!(w.caret_place(), (0, 72), "End: after the hanging space, on the first row");
    assert_eq!(w.caret(), Pos::new(0, 72));
    key(&mut w, Key::Down);
    assert_eq!(w.caret_place(), (1, 1), "the short row's end");
    key(&mut w, Key::Down);
    assert_eq!(w.caret_place(), (2, 71), "the goal cell kept, the c row's end");
    key(&mut w, Key::Up);
    key(&mut w, Key::Up);
    assert_eq!(w.caret_place(), (0, 72), "back on the hanging space's row, at its end");
    assert_eq!(w.caret(), Pos::new(0, 72), "the byte after the space: the next row's start, shown here");
}

#[test]
fn find_next_goes_both_ways_without_wrapping_around() {
    let mut w = window("Apple pie\r\napple tart\r\nno fruit");
    let mut s = Search { what: "apple".into(), match_case: false, down: true };
    assert!(w.find_next(&s));
    assert_eq!(w.selection(), (Pos::new(0, 0), Pos::new(0, 5)));
    assert!(w.find_next(&s));
    assert_eq!(w.selection(), (Pos::new(1, 0), Pos::new(1, 5)));
    assert!(!w.find_next(&s), "no wrap-around");
    s.down = false;
    assert!(w.find_next(&s));
    assert_eq!(w.selection().0, Pos::new(0, 0));
    s.match_case = true;
    ctrl(&mut w, Key::End);
    assert!(w.find_next(&s));
    assert_eq!(w.selection().0, Pos::new(1, 0), "Match case: only the small one");
    assert_eq!(super::super::cannot_find("zzz"), "Cannot find \"zzz\"");
}

#[test]
fn time_date_is_98s() {
    assert_eq!(time_date(Now { hour: 20, minute: 27, day: 1, month: 12, year: 2026 }), "8:27 PM 12/1/26");
    assert_eq!(time_date(Now { hour: 0, minute: 5, day: 9, month: 3, year: 2005 }), "12:05 AM 3/9/05");
}

#[test]
fn the_mouse_places_selects_and_double_clicks() {
    let mut w = window("first line\r\nsecond words here");
    let (ox, oy) = w.layout.origin();
    w.press(Some(Part::Text), ox + 3 * 8 + 5, oy + 15 + 2);
    assert_eq!(w.caret(), Pos::new(1, 4), "past a cell's middle: after it");
    w.drag(Part::Text, 0, 0, ox + 200, oy + 1);
    assert_eq!(w.selection(), (Pos::new(0, 10), Pos::new(1, 4)));
    w.dropped(Part::Text, 0, 0);
    w.double_click(ox + 9 * 8, oy + 15);
    assert_eq!(w.selected_text(), "words");
    // A drag below the text scrolls on its own (the timer's ticks).
    let text: Vec<String> = (0..60).map(|i| format!("l{i}")).collect();
    let mut w = window(&text.join("\r\n"));
    w.press(Some(Part::Text), ox, oy);
    w.drag(Part::Text, 0, 0, ox, w.layout.area.bottom() + 20);
    assert!(w.dragging_outside());
    let top = w.top_row();
    assert!(w.drag_tick());
    assert_eq!(w.top_row(), top + 1);
}

#[test]
fn the_save_question_and_the_title() {
    let mut w = window("");
    assert_eq!(w.title(), "Untitled - Notepad");
    assert_eq!(w.save_question(), "The text in the Untitled file has changed.\n\nDo you want to save the changes?");
    typ(&mut w, "x");
    assert!(w.modified());
    w.saved_as("a:\\long.txt", Format::NEW);
    assert!(!w.modified());
    assert_eq!(w.title(), "long - Notepad");
    assert_eq!(w.save_question(), "The text in the a:\\long.txt file has changed.\n\nDo you want to save the changes?");
}

/// The text painted in parts (only what each event names) is the window painted whole, after every
/// key of a session of typing, moving, selecting, scrolling, with Word Wrap off and on.
#[test]
fn painting_in_parts_equals_painting_whole() {
    let (r, b) = fonts();
    let f = Fonts { regular: &r, bold: &b };
    let text: Vec<String> = (0..80).map(|i| format!("line {i}\tof some length {}", "x".repeat(i % 90))).collect();
    let mut w = window(&text.join("\r\n"));
    let whole = |w: &NotepadWindow| {
        let (width, height) = w.size();
        let mut fb = Framebuffer::new(width, height, 0);
        w.paint(&mut fb, &WIN98, &f);
        fb
    };
    let mut kept = whole(&w);
    type Step = Box<dyn Fn(&mut NotepadWindow)>;
    let mut steps: Vec<Step> = Vec::new();
    for k in [Key::Down, Key::Down, Key::End, Key::Right, Key::PageDown, Key::Up, Key::Home, BACK, Key::Delete] {
        steps.push(Box::new(move |w| {
            w.key(k, Mods::default());
        }));
    }
    for c in "typed letters".chars() {
        steps.push(Box::new(move |w| {
            w.typed(c);
        }));
    }
    steps.push(Box::new(|w| typ(w, "\r")));
    steps.push(Box::new(|w| {
        w.key(Key::Down, Mods { shift: true, ctrl: false });
    }));
    steps.push(Box::new(|w| typ(w, "z")));
    steps.push(Box::new(|w| w.blink(false)));
    steps.push(Box::new(|w| w.blink(true)));
    steps.push(Box::new(|w| w.wheel(-2)));
    steps.push(Box::new(|w| {
        w.command(Command::WordWrap);
    }));
    for k in [Key::Down, Key::End, Key::Left] {
        steps.push(Box::new(move |w| {
            w.key(k, Mods::default());
        }));
    }
    // Each letter is an event of its own (the host takes the parts after each).
    for c in "more text that wraps around the edge of the window, and on".chars() {
        steps.push(Box::new(move |w| {
            w.typed(c);
        }));
    }
    steps.push(Box::new(|w| w.command(Command::Undo).clear()));
    for (n, step) in steps.iter().enumerate() {
        step(&mut w);
        match w.take_dirty() {
            Some(parts) => {
                for p in parts {
                    assert!(w.paint_part(&mut kept, &WIN98, &f, p), "step {n}: part {p:?} not paintable");
                }
            }
            None => kept = whole(&w),
        }
        assert!(kept.pixels == whole(&w).pixels, "step {n}: the parts differ from the whole");
    }
}

#[test]
fn ctrl_s_saves_in_notepads_own_window_only() {
    // The owner's (2026-12-02): Ctrl+S is File > Save. Not Ctrl+O, not Ctrl+N (98's had none of
    // the three), and the menu's Save keeps 98's label without "Ctrl+S".
    let mut w = window("text");
    assert_eq!(ctrl(&mut w, Key::Other(u16::from(b'S'))), vec![Effect::Activate(Part::Ask(Command::Save))]);
    assert_eq!(all(&w), "text", "nothing typed");
    for l in *b"ON" {
        assert!(ctrl(&mut w, Key::Other(u16::from(l))).is_empty(), "Ctrl+{} does nothing", l as char);
    }
    assert!(w.key(Key::Other(u16::from(b'S')), Mods { shift: true, ctrl: true }).unwrap_or_default().is_empty(), "Ctrl+Shift+S is no Save");
    assert_eq!(Command::Save.label(crate::notepad::Edition::Win98), "&Save", "98's menu shows no shortcut beside Save");
    // Embedded (Outlook Express's New Message), the edit box leaves Save to the embedding form.
    let mut e = window("text");
    e.embed(Rect::new(0, 0, 200, 100), Widths::Cells);
    let r = ctrl(&mut e, Key::Other(u16::from(b'S')));
    assert!(!r.contains(&Effect::Activate(Part::Ask(Command::Save))), "embedded: {r:?}");
}

/// The 2000 and XP looks' Notepad (2026-12-03): Lucida Console's 13-pixel rows, the keys their menus
/// show (Ctrl+G Go To, Ctrl+H Replace, Ctrl+N, Ctrl+O, Ctrl+P), Go To and the status bar grey with
/// Word Wrap, XP's Find grey on an empty text, 95's Print grey, Time/Date's whole year.
#[test]
fn each_looks_notepad_has_its_own_rows_keys_and_menus() {
    let mut w = window("one\ntwo\nthree");
    w.set_look(Era::Win2000, false);
    assert_eq!((w.edition, w.layout_now().cell.1), (Edition::Win2000, 13));
    assert_eq!(ctrl(&mut w, Key::Other(u16::from(b'G'))), vec![Effect::Activate(Part::Ask(Command::GoTo))]);
    assert_eq!(ctrl(&mut w, Key::Other(u16::from(b'H'))), vec![Effect::Activate(Part::Ask(Command::Replace))]);
    assert_eq!(ctrl(&mut w, Key::Other(u16::from(b'P'))), vec![Effect::Activate(Part::Ask(Command::Print))]);
    assert!(w.go_to_line(3) && w.caret() == Pos::new(2, 0));
    assert!(!w.go_to_line(4) && !w.go_to_line(0));
    w.set_wrap(true);
    assert!(!w.enabled(Command::GoTo));
    w.set_wrap(false);
    w.set_look(Era::Win2000, true);
    assert_eq!(w.edition, Edition::WinXp);
    assert!(!w.status_shown());
    w.command(Command::StatusBar);
    assert!(w.status_shown() && w.checked(Command::StatusBar));
    assert_eq!(w.status_words(), "   Ln 3, Col 1  ");
    w.set_wrap(true);
    assert!(!w.status_shown() && !w.enabled(Command::StatusBar), "XP: no status bar with Word Wrap");
    let mut empty = window("");
    empty.set_look(Era::Win2000, true);
    assert!(!empty.enabled(Command::Find) && !empty.enabled(Command::FindNext));
    empty.set_look(Era::Win95, false);
    assert!(!empty.enabled(Command::Print) && empty.enabled(Command::PageSetup));
    assert_eq!(ctrl(&mut empty, Key::Other(u16::from(b'G'))), Vec::new(), "95 has no Ctrl+G");
    let now = Now { hour: 20, minute: 39, day: 1, month: 12, year: 2026 };
    assert_eq!(time_date_in(Edition::Win2000, now), "8:39 PM 12/1/2026");
    assert_eq!(time_date_in(Edition::Win95, now), "8:39 PM 12/1/26");
    assert_eq!(not_yet(Command::PageSetup, Edition::Win2000), "Page Setup is not available in Bevel95's Notepad yet.");
}

/// The Replace window's Replace and Replace All (2000 and XP).
#[test]
fn replace_and_replace_all() {
    let mut w = window("a cat, a Cat, a dog");
    w.set_look(Era::Win2000, false);
    let s = Search { what: "cat".into(), match_case: false, down: true };
    assert!(w.replace_next(&s, "cow"), "the first is found");
    assert!(w.replace_next(&s, "cow"), "replaced, the second found");
    assert_eq!(all(&w), "a cow, a Cat, a dog");
    assert!(!w.replace_next(&s, "cow"), "nothing more");
    assert_eq!(all(&w), "a cow, a cow, a dog");
    let mut w = window("x x x");
    assert_eq!(w.replace_all(&Search { what: "x".into(), match_case: true, down: true }, "yy"), 3);
    assert_eq!(all(&w), "yy yy yy");
}

/// Replace All as it was until an outside review of 2026-12-12 (finding 9): Find Next and a
/// replacement, again and again. Kept here as the measure of the one-pass Replace All.
fn replace_all_one_by_one(w: &mut NotepadWindow, search: &Search, with: &str) -> usize {
    if !w.editable() || search.what.is_empty() {
        return 0;
    }
    let start = Pos::default();
    w.select(start, start);
    let down = Search { down: true, ..search.clone() };
    let mut n = 0;
    while w.find_next(&down) {
        w.put(encoding::lines_of(with), Kind::Other);
        n += 1;
    }
    w.last_search = search.clone();
    w.dirty = None;
    n
}

/// The one-pass Replace All gives what replacing one place after another gave: the count, the
/// text and the caret, for overlapping patterns, case folding, replacements holding the pattern,
/// empty and several-line replacements; and it is ONE Undo step (the fifth round of the repairs
/// after the outside review of 2026-12-12, item 9): one Undo brings the whole text back, one Redo
/// the result again.
#[test]
fn replace_all_in_one_pass_gives_what_one_by_one_gave() {
    let texts = ["", "a", "aaa", "aaaa", "abab a", "aAaA\r\nAAA\r\naa", "İi ıI iİ", "ba\r\n\r\naab\r\naaaaa", "xyz"];
    let whats = ["a", "aa", "aba", "A", "i", "İ", "aaa", "b\r\na"];
    let withs = ["", "a", "aa", "b", "x\r\ny", "\r\n", "aaa"];
    for text in texts {
        for what in whats {
            for with in withs {
                for match_case in [true, false] {
                    let s = Search { what: what.into(), match_case, down: true };
                    let (mut old, mut new) = (window(text), window(text));
                    let case = format!("{text:?} {what:?} -> {with:?} case {match_case}");
                    assert_eq!(new.replace_all(&s, with), replace_all_one_by_one(&mut old, &s, with), "{case}: the count");
                    assert_eq!(all(&new), all(&old), "{case}: the text");
                    assert_eq!(new.selection(), old.selection(), "{case}: the caret");
                    let unchanged = window(text).history.changes;
                    let replaced = old.history.changes > unchanged;
                    assert_eq!(new.history.changes - unchanged, u64::from(replaced), "{case}: one change, or none");
                    let after = all(&new);
                    assert_eq!(new.undo(), replaced, "{case}: one Undo step");
                    assert_eq!(all(&new), all(&window(text)), "{case}: the whole text back");
                    assert!(!new.undo(), "{case}: nothing more to undo");
                    if replaced {
                        assert!(new.redo());
                        assert_eq!(all(&new), after, "{case}: Redo does it again");
                    }
                }
            }
        }
    }
}

/// A save marks saved only the text as it was when its bytes were taken: a change made while it
/// ran (the Replace window's Replace All) keeps the text marked changed (an outside review of
/// 2026-12-12, finding 11).
#[test]
fn a_save_marks_only_the_revision_it_wrote() {
    let mut w = window("a cat");
    w.insert_text("!");
    assert!(w.modified());
    let revision = w.revision();
    // The bytes are written meanwhile; the Replace window changes the text.
    assert_eq!(w.replace_all(&Search { what: "cat".into(), match_case: false, down: true }, "dog"), 1);
    let format = w.format;
    w.saved_revision_as("C:\\t\\a.text", format, revision);
    assert!(w.modified(), "the change made during the save is not saved");
    w.saved_revision_as("C:\\t\\a.text", format, w.revision());
    assert!(!w.modified(), "a save of the text as it is now: saved");
}

/// 100,000 places on one line are replaced in one pass (it took about ten billion steps before).
#[test]
fn replace_all_on_one_long_line_is_quick() {
    let mut w = window(&"a".repeat(100_000));
    let started = std::time::Instant::now();
    assert_eq!(w.replace_all(&Search { what: "a".into(), match_case: false, down: true }, "b"), 100_000);
    assert_eq!(all(&w), "b".repeat(100_000));
    assert!(started.elapsed() < std::time::Duration::from_secs(10), "{:?}", started.elapsed());
}
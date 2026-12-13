//! No private text in the log (decisions.md, "Milestone 1 decisions"): people attach bevel95.log
//! to their reports. This test reads every log call of the bar, the shared Windows side and the
//! programs, and fails if one is given what was taken out of them on 2026-11-17: a window's
//! title, a notification icon's tooltip, a displayed path, what was typed into Run, a program's,
//! document's or desktop item's name, the places Windows names, a window's class. A log call is
//! `log(`, `log_win32(`, `report(` or `counted(` with everything up to its closing parenthesis.
//!
//! The one exception is `bevel95 --list-windows` (`window_list::log_all`), which writes window
//! titles because the person runs it on purpose; its first line says so.
//!
//! It reads the sources, not types: a log call is a `&str`, so a title-carrying type cannot be
//! refused by the compiler without wrapping every call; the patterns below are the ones removed.

use std::fs;
use std::path::{Path, PathBuf};

/// What a log call must not contain, with why.
const FORBIDDEN: &[(&str, &str)] = &[
    ("title(hwnd", "a window's title"),
    ("info.title", "a window's title"),
    ("raw_title", "a window's title"),
    (".tip", "a notification icon's tooltip"),
    (".display()", "a path (use log::path_kind)"),
    ("{text}", "what was typed (use log::typed_kind)"),
    ("{path}", "a path (use log::path_kind or log::typed_kind)"),
    ("{name}\\\"", "a file's or folder's name"),
    ("{places:?}", "the names of places, a folder path among them"),
    (".name)", "a program's, document's or network's name"),
    (".name,", "a program's, document's or network's name"),
    ("doc.name", "a document's name"),
    ("{target}", "a program or document"),
    // A started program's arguments (the fifth round of the repairs after the outside review of
    // 2026-12-12, item 7: no part of any argument, not even Bevel95's own).
    ("{params}", "a program's arguments"),
    ("{args}", "a program's arguments"),
    ("{arguments}", "a program's arguments"),
    ("{command_line", "a command line"),
    // An icon's or item's id is a file's whole path unless it is one of the look's own icons
    // ("::my-computer"); found 2026-11-21 in the desktop's "opening {id}" lines, which only an
    // `if id.starts_with("::")` before them kept from naming a file (log it by its kind).
    ("{id}", "an item's id, a path (use log::path_kind)"),
    ("{id:", "an item's id, a path (use log::path_kind)"),
    (".id)", "an item's id, a path (use log::path_kind)"),
    (".id,", "an item's id, a path (use log::path_kind)"),
    ("{folder}", "a folder's path (use log::path_kind)"),
    ("{file}", "a file's path or name (use log::path_kind)"),
    // A window's class can carry another program's name (WPF's "HwndWrapper[<program>;..]"):
    // the kind of window in Bevel95's own words instead (`window_list::kind_of`; the review of
    // brief 90, R5).
    ("class_name(", "a window's class (use window_list::kind_of)"),
    ("{class}", "a window's class (use window_list::kind_of)"),
    ("{class:", "a window's class (use window_list::kind_of)"),
    ("{front_class", "a window's class (use window_list::kind_of)"),
    ("_class}", "a window's class (use window_list::kind_of)"),
    // The remembered choices of notification icons (GitHub issue 13): the person's programs' paths
    // and names; only counts are logged.
    (".who", "a notification icon's program (tray_choice)"),
    (".program", "a program's path (tray_choice)"),
    ("list.text()", "the list of notification icons' programs"),
    ("entries:?", "the list of notification icons' programs"),
];

/// The forbidden patterns `call` contains, with why.
fn forbidden_in(call: &str) -> Vec<(&'static str, &'static str)> {
    FORBIDDEN.iter().copied().filter(|(pattern, _)| call.contains(pattern)).collect()
}

/// The files of the notification icons' choices (GitHub issue 13), whose local names `program`,
/// `who` and `name` hold another program's path or name: in their log calls these names are refused
/// however they are written (`{program}`, `{who:?}`, `{name}`, an argument `name`, `x.program`);
/// counts only. Elsewhere these words are common and mean other things, so only here (the review
/// of 2026-12-04, finding 9).
const TRAY_CHOICE_FILES: &[&str] = &["tray_choice.rs", "notify_window.rs", "tray_box.rs"];
const TRAY_CHOICE_NAMES: &[&str] = &["program", "who", "name"];

/// The names a log call uses as code: every identifier outside its string literals, and the
/// names inside a format string's `{...}` (before a `:`), not the words of its text.
fn names_used(call: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut word = String::new();
    let mut in_string = false;
    let mut in_braces = false;
    let mut chars = call.chars().peekable();
    fn flush(word: &mut String, names: &mut Vec<String>) {
        if !word.is_empty() && !word.starts_with(|c: char| c.is_ascii_digit()) {
            names.push(std::mem::take(word));
        }
        word.clear();
    }
    while let Some(c) = chars.next() {
        if in_string {
            if c == '\\' {
                chars.next();
                flush(&mut word, &mut names);
            } else if c == '"' {
                in_string = false;
                in_braces = false;
                flush(&mut word, &mut names);
            } else if c == '{' && chars.peek() == Some(&'{') {
                chars.next();
            } else if c == '{' {
                in_braces = true;
            } else if in_braces && (c.is_alphanumeric() || c == '_') {
                word.push(c);
            } else {
                // `}` or `:` ends the name; the text between braces is never a name.
                flush(&mut word, &mut names);
                if c == '}' || c == ':' {
                    in_braces = false;
                }
            }
        } else if c == '"' {
            flush(&mut word, &mut names);
            in_string = true;
        } else if c.is_alphanumeric() || c == '_' {
            word.push(c);
        } else {
            flush(&mut word, &mut names);
        }
    }
    flush(&mut word, &mut names);
    names
}

/// Names that hold another program's or the person's text wherever they are used (the 7 style's
/// Aero series, 2026-12-12): a window's class or title, a network's name, a profile's, a key. In a
/// log call they are refused in every form (`{ssid}`, `{class:?}`, an argument `title`, `n.ssid`),
/// however they are passed through a variable; words of the text pass.
/// (A window's title is refused by its own patterns above: `title()` is also the name of
/// Bevel95's own looks and depths.)
const PRIVATE_NAMES: &[&str] = &["ssid", "ssids", "class", "class_name", "classname", "window_class", "window_title", "profile_name", "passphrase", "password"];

/// The private names a log call uses as code.
fn private_names_in(call: &str) -> Vec<String> {
    names_used(call).into_iter().filter(|n| PRIVATE_NAMES.contains(&n.as_str())).collect()
}

/// The files of the 7 style's Aero series where a common field name holds outside text, and those
/// names (the follow-up review of 2026-12-12): `name` and `profile` in the Wi-Fi files (a network's
/// name, `InRange::name`; a saved profile's, `Available::profile`), `label` where a running
/// program's button is read (`Group::label`: its window's title). Refused there in every form, as
/// the tray-choice names are; elsewhere these words mean other things.
const OUTSIDE_TEXT_FILES: &[(&str, &[&str])] = &[
    ("seven_network.rs", &["name", "profile"]),
    ("wifi.rs", &["name", "profile"]),
    ("key_dialog.rs", &["name", "profile"]),
    ("bar.rs", &["label"]),
    ("jump_list.rs", &["label"]),
    ("preview.rs", &["label"]),
];

/// The files of the Aero series that read outside text (networks, windows' titles and pictures,
/// Jump Lists' files, the Start menu's search, the screen): a log call there may hold a helper's
/// answer only if the helper is on `HELPERS_ALLOWED`. (bar.rs, older and long, is guarded by the
/// patterns and names above, `label` among them.)
const HELPER_FILES: &[&str] = &[
    "seven_network.rs",
    "wifi.rs",
    "key_dialog.rs",
    "jump_list.rs",
    "preview.rs",
    "peek.rs",
    "glass.rs",
    "destinations.rs",
    "start_search.rs",
    "seven_volume.rs",
    "language.rs",
    "account_picture.rs",
    "tray_drag.rs",
    "progress.rs",
    "window_anim.rs",
    "frame.rs",
];

/// The only helpers whose answer a log call in `HELPER_FILES` may hold: they give counts, times,
/// Bevel95's own words or Windows' error numbers, never outside text. Any other call there is
/// refused (a helper could hand a network's name or a title through).
const HELPERS_ALLOWED: &[&str] = &["elapsed", "as_millis", "ms", "is_null"];

/// The outside-text names a log call of `file` uses (`OUTSIDE_TEXT_FILES`).
fn outside_names_in(file: &Path, call: &str) -> Vec<String> {
    let Some((_, names)) = OUTSIDE_TEXT_FILES.iter().find(|(f, _)| file.file_name().and_then(|n| n.to_str()) == Some(*f)) else {
        return Vec::new();
    };
    names_used(call).into_iter().filter(|n| names.contains(&n.as_str())).collect()
}

/// The functions and methods a log call calls in its arguments (an identifier followed by `(`
/// outside its string literals), its own name left out.
fn helpers_called(call: &str) -> Vec<String> {
    let Some(open) = call.find('(') else { return Vec::new() };
    let args = &call[open + 1..];
    let mut out = Vec::new();
    let mut word = String::new();
    let mut in_string = false;
    let mut chars = args.chars().peekable();
    while let Some(c) = chars.next() {
        if in_string {
            if c == '\\' {
                chars.next();
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        if c.is_alphanumeric() || c == '_' {
            word.push(c);
            continue;
        }
        if c == '(' && !word.is_empty() && !word.starts_with(|c: char| c.is_ascii_digit()) {
            out.push(word.clone());
        }
        word.clear();
        if c == '"' {
            in_string = true;
        }
    }
    out
}

/// The helpers a log call of `file` calls that are not allowed (only in `HELPER_FILES`).
fn helpers_refused_in(file: &Path, call: &str) -> Vec<String> {
    if !file.file_name().and_then(|n| n.to_str()).is_some_and(|f| HELPER_FILES.contains(&f)) {
        return Vec::new();
    }
    helpers_called(call).into_iter().filter(|h| !HELPERS_ALLOWED.contains(&h.as_str())).collect()
}

/// The tray-choice names a log call of `file` uses.
fn tray_choice_names_in(file: &Path, call: &str) -> Vec<String> {
    if !file.file_name().and_then(|f| f.to_str()).is_some_and(|f| TRAY_CHOICE_FILES.contains(&f)) {
        return Vec::new();
    }
    names_used(call).into_iter().filter(|n| TRAY_CHOICE_NAMES.contains(&n.as_str())).collect()
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Each log call in `source`: (line number, the call's text up to its closing parenthesis).
fn log_calls(source: &str) -> Vec<(usize, String)> {
    let bytes = source.as_bytes();
    let mut calls = Vec::new();
    for name in ["log(", "log_win32(", "report(", "counted("] {
        let mut from = 0;
        while let Some(at) = source[from..].find(name) {
            let start = from + at;
            from = start + name.len();
            // A whole name (`log(`, `log::log(`, `crate::log::log(`), not part of another one.
            let before = source[..start].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            // Not a definition.
            if source[..start].trim_end().ends_with("fn") {
                continue;
            }
            let mut depth = 0;
            let mut end = start + name.len() - 1;
            let mut in_string = false;
            let mut i = end;
            while i < bytes.len() {
                let b = bytes[i];
                if in_string {
                    if b == b'\\' {
                        i += 1;
                    } else if b == b'"' {
                        in_string = false;
                    }
                } else if b == b'"' {
                    in_string = true;
                } else if b == b'(' {
                    depth += 1;
                } else if b == b')' {
                    depth -= 1;
                    if depth == 0 {
                        end = i;
                        break;
                    }
                }
                i += 1;
            }
            let line = source[..start].lines().count().max(1);
            calls.push((line, source[start..=end.min(bytes.len() - 1)].to_string()));
        }
    }
    calls
}

#[test]
fn log_calls_carry_no_private_text() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for dir in ["platform/win/src", "platform/winkit/src", "programs"] {
        rust_files(&root.join(dir), &mut files);
    }
    assert!(files.len() > 50, "the sources were found ({} files)", files.len());
    let mut found = Vec::new();
    let mut calls = 0;
    for file in &files {
        let source = fs::read_to_string(file).unwrap();
        // `--list-windows` writes titles on purpose: everything from its function on is left out.
        let source = match source.find("pub fn log_all()") {
            Some(at) if file.ends_with("window_list.rs") => &source[..at],
            _ => &source[..],
        };
        for (line, call) in log_calls(source) {
            calls += 1;
            for (pattern, what) in forbidden_in(&call) {
                found.push(format!("{}:{line}: {what} (`{pattern}`) in {call}", file.display()));
            }
            for name in tray_choice_names_in(file, &call) {
                found.push(format!("{}:{line}: another program's path or name (`{name}`, tray_choice) in {call}", file.display()));
            }
            for name in private_names_in(&call) {
                found.push(format!("{}:{line}: a class, title, network's or profile's name or key (`{name}`) in {call}", file.display()));
            }
            for name in outside_names_in(file, &call) {
                found.push(format!("{}:{line}: a network's or profile's name or a window's title (`{name}`) in {call}", file.display()));
            }
            for helper in helpers_refused_in(file, &call) {
                found.push(format!("{}:{line}: a helper's answer not on the allow-list (`{helper}`) in {call}", file.display()));
            }
        }
    }
    assert!(calls > 300, "the log calls were found ({calls})");
    assert!(found.is_empty(), "log calls with private text:\n{}", found.join("\n"));
}

/// The files of every way Bevel95 starts or opens something the person chose (Run, the Start menu
/// and 7's search, Quick Search, Jump Lists, 7's slots, Quick Launch's start, the desktop's icons,
/// folder windows, the shell's starts, a start as administrator, the window list's starts).
const LAUNCH_FILES: &[&str] = &[
    "platform/winkit/src/elevate.rs",
    "platform/winkit/src/shell.rs",
    "platform/win/src/window_list.rs",
    "platform/win/src/desktop.rs",
    "platform/win/src/find_window.rs",
    "platform/win/src/jump_list.rs",
    "platform/win/src/seven_store.rs",
    "platform/win/src/popup.rs",
    "platform/win/src/start_search.rs",
    "programs/folders/src/main.rs",
];

/// The fifth round's item 7: in the files of the launch paths `log::path_kind` is never used (it
/// names the rest of a path inside Bevel95's installed or portable folder); their lines go by
/// `log::target_kind` or `log::typed_kind`, which never show any part of a path. (A test of the
/// behaviour, `elevate::tests::a_start_as_administrator_logs_no_part_of_its_target`, reads the
/// log back after a refused start.)
#[test]
fn a_launch_path_never_names_its_target() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found = Vec::new();
    for file in LAUNCH_FILES {
        let source = fs::read_to_string(root.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        let code = source.split("#[cfg(test)]").next().unwrap_or("");
        for (n, line) in code.lines().enumerate() {
            if line.contains("path_kind(") {
                found.push(format!("{file}:{}: {}", n + 1, line.trim()));
            }
        }
    }
    assert!(found.is_empty(), "path_kind in a launch path (use log::target_kind):\n{}", found.join("\n"));
}

#[test]
fn the_reader_finds_calls_and_their_arguments() {
    let calls = log_calls("fn log(text: &str) {}\n    log(&format!(\"Run: {text}\", f(x)));\n    catalog(1);\n");
    assert_eq!(calls, [(2, "log(&format!(\"Run: {text}\", f(x)))".to_string())]);
}

/// A class name or a network's name passed through a variable is refused in any file, in every
/// form; words of the text pass.
#[test]
fn a_class_or_a_networks_name_is_refused_through_a_variable() {
    for line in [
        "        log(&format!(\"wi-fi: connected to {ssid}\"));\n",
        "        log(&format!(\"wi-fi: {}\", n.ssid));\n",
        "        log(&format!(\"peek: {x}\", x = class));\n",
        "        log(&format!(\"peek: {class:?}\"));\n",
        "        crate::log::counted(&N, &format!(\"window {}\", window_title));\n",
        "        log(&format!(\"wi-fi: profile {}\", profile_name));\n",
    ] {
        let calls = log_calls(line);
        assert_eq!(calls.len(), 1, "{line}");
        assert!(!private_names_in(&calls[0].1).is_empty(), "not refused: {line}");
    }
    for line in [
        "        log(\"wi-fi: the network's name and class are never logged\");\n",
        "        log(&format!(\"Aero Peek: {} sheet(s)\", sheets.len()));\n",
    ] {
        let calls = log_calls(line);
        assert!(private_names_in(&calls[0].1).is_empty(), "refused: {line}");
    }
}

/// In the Aero series' files a network's name (`name`), a saved profile's (`profile`) and a
/// window's title (`label`) are refused in every form there only, and a helper's answer is refused
/// unless the helper is allowed; counts, times and words of the text pass.
#[test]
fn the_aero_series_outside_text_and_helpers_are_refused() {
    let (network, bar, other) = (Path::new("platform/win/src/seven_network.rs"), Path::new("platform/win/src/bar.rs"), Path::new("platform/win/src/popup.rs"));
    for (file, line) in [
        (network, "        log(&format!(\"wi-fi: {}\", n.name));\n"),
        (network, "        log(&format!(\"wi-fi: {name:?}\"));\n"),
        (Path::new("platform/win/src/wifi.rs"), "        log(&format!(\"wi-fi: profile {}\", a.profile));\n"),
        (bar, "        log(&format!(\"Jump List: {label}\"));\n"),
        (bar, "        log(&format!(\"button {}\", g.label));\n"),
    ] {
        let calls = log_calls(line);
        assert!(!outside_names_in(file, &calls[0].1).is_empty(), "not refused: {line}");
    }
    let calls = log_calls("        log(&format!(\"menu: {label}\"));\n");
    assert!(outside_names_in(other, &calls[0].1).is_empty(), "another file");
    let calls = log_calls("        log(&format!(\"wi-fi: the network's name and profile are never logged\"));\n");
    assert!(outside_names_in(network, &calls[0].1).is_empty(), "words of the text");
    for line in ["        log(&format!(\"wi-fi: {}\", heard(n)));\n", "        log(&format!(\"wi-fi: {}\", n.name_of()));\n"] {
        let calls = log_calls(line);
        assert!(!helpers_refused_in(network, &calls[0].1).is_empty(), "not refused: {line}");
        assert!(helpers_refused_in(other, &calls[0].1).is_empty(), "another file");
    }
    let calls = log_calls("        log(&format!(\"wi-fi: read in {} ms (\\\"name()\\\")\", began.elapsed().as_millis()));\n");
    assert!(helpers_refused_in(network, &calls[0].1).is_empty(), "allowed helpers, a call inside the text");
}

/// The lines found on 2026-11-21 would now be refused, however they are written; what replaced
/// them passes.
#[test]
fn an_items_id_is_refused() {
    for line in [
        "        log(&format!(\"desktop: opening {id}\"));\n",
        "        log(&format!(\"desktop: opening {id} in a folder window\"));\n",
        "        log(&format!(\"desktop: opening {id:?}\"));\n",
        "        log(&format!(\"desktop: opening {}\", item.id));\n",
        "        log(&format!(\"desktop: opening {} ({n})\", t.id, n = 1));\n",
    ] {
        let calls = log_calls(line);
        assert_eq!(calls.len(), 1, "{line}");
        assert!(!forbidden_in(&calls[0].1).is_empty(), "not refused: {line}");
    }
    let calls = log_calls("        log(&format!(\"desktop: opening {} in a folder window\", item_kind(id)));\n");
    assert!(forbidden_in(&calls[0].1).is_empty());
}

/// In the tray-choice files the local names of other programs' paths and names are refused in
/// every form (the review of 2026-12-04, finding 9); counts, the file's name and words of the text
/// pass, and the same names in another file are not looked at.
#[test]
fn the_tray_choice_names_are_refused_there_only() {
    let here = Path::new("platform/win/src/tray_choice.rs");
    for line in [
        "        log(&format!(\"notification icons: {program}\"));\n",
        "        log(&format!(\"notification icons: {program:?} hidden\"));\n",
        "        log(&format!(\"notification icons: {who:?}\"));\n",
        "        log(&format!(\"notification icons: {name}\"));\n",
        "        log(&format!(\"notification icons: {name:>8}\"));\n",
        "        log(&format!(\"notification icons: {}\", name));\n",
        "        log(&format!(\"notification icons: {} of {}\", n, program));\n",
        "        log(&format!(\"notification icons: {}\", e.who.program));\n",
        "        log(&format!(\"notification icons: {x}\", x = who));\n",
    ] {
        let calls = log_calls(line);
        assert_eq!(calls.len(), 1, "{line}");
        assert!(!tray_choice_names_in(here, &calls[0].1).is_empty(), "not refused: {line}");
    }
    for line in [
        "        log(&format!(\"notification icons: {} choices changed for a program's name\", changes.len()));\n",
        "        log(&format!(\"{FILE} is not Bevel95's list: who knows {{name}}\"));\n",
        "        log(&format!(\"notification icons: {dropped} of programs no longer there dropped\"));\n",
        "        log(&format!(\"notification icons: {}\", name_of_count));\n",
    ] {
        let calls = log_calls(line);
        assert!(tray_choice_names_in(here, &calls[0].1).is_empty(), "refused: {line}");
    }
    let calls = log_calls("        log(&format!(\"setting {name} changed\"));\n");
    assert!(tray_choice_names_in(Path::new("platform/win/src/bar.rs"), &calls[0].1).is_empty(), "another file");
}

/// A window's class is refused in every kind of log call, counted ones too (the review of brief 90,
/// R5); its kind in Bevel95's own words passes.
#[test]
fn a_windows_class_is_refused() {
    for line in [
        "        counted(&N, &format!(\"desktop: class {class} kept the front\"));\n",
        "        log(&format!(\"in front: class {}\", window_list::class_name(front)));\n",
        "        log(&format!(\"in front: class {front_class}\"));\n",
    ] {
        let calls = log_calls(line);
        assert_eq!(calls.len(), 1, "{line}");
        assert!(!forbidden_in(&calls[0].1).is_empty(), "not refused: {line}");
    }
    let calls = log_calls("        counted(&N, &format!(\"desktop: {} kept the front\", window_list::kind_of(front)));\n");
    assert!(forbidden_in(&calls[0].1).is_empty());
}

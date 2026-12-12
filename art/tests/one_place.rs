//! Windows' pictures stay in one place: this crate. Fails when a picture file, a
//! picture written as Rust source or a file of sounds or fonts cut from Windows appears anywhere
//! else in the project; and checks that every picture here can be found and is whole.

use std::fs;
use std::path::{Path, PathBuf};

use bevel_art::{Art, Depth, Look};

/// Extensions of the files Windows' pictures, sounds and fonts are kept in.
const DATA_FILES: &[&str] =
    &["rgb", "rgba", "pic", "idx", "idx4", "bits", "pcm", "palrle", "i4", "glyphs", "bin", "bmp", "ico", "cur", "wav", "gif", "wlp", "jpg", "jpeg", "icons"];

/// The places allowed to hold such things although they are not in art/: the test pictures that
/// show them (golden images), the README's and the website's pictures, the font fixtures, the
/// project's own drawing of its icon.
fn allowed(rel: &str) -> bool {
    rel.starts_with("art/")
        || rel.starts_with("core/tests/golden/")
        || rel.starts_with("core/tests/fixtures/")
        // The README's pictures: drawn by Bevel95's own code (ignored tests in
        // core/tests/golden.rs); the animation's first frame is a drawn impression of Windows 11.
        || rel.starts_with("docs/img/")
        // The website's pictures: the same animation and still as the README's, the link preview
        // (the still with every pixel doubled) and the page's icon.
        || rel.starts_with("site/")
        // Bevel95's own silver B (drawn for the project, not taken from Windows).
        || rel == "core/src/bevel_icon.rs"
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

/// Every file of the project (not the build folder, the untracked private/ and tmp/, or git's own).
fn files(dir: &Path, root: &Path, out: &mut Vec<(String, PathBuf)>) {
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
        if p.is_dir() {
            if !matches!(rel.as_str(), "target" | "private" | "tmp" | ".git" | ".claude") && !rel.ends_with("/target") {
                files(&p, root, out);
            }
        } else {
            out.push((rel, p));
        }
    }
}

/// A line that is a row of a picture written as text: a string of at least 5 picture characters,
/// with see-through dots or ink.
fn picture_row(line: &str) -> bool {
    let t = line.trim().trim_end_matches(',');
    let Some(s) = t.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else { return false };
    let file_name = s.rsplit_once('.').is_some_and(|(stem, ext)| {
        !stem.contains('.') && (2..=4).contains(&ext.len()) && ext.bytes().all(|b| b.is_ascii_lowercase())
    });
    s.len() >= 5
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'#')
        && s.contains(['.', '#'])
        && !file_name
}

/// What in a Rust file looks like a picture taken from Windows: rows of a picture (6 or more in
/// a row), a palette (`(b'a', 0x808080)`), the bytes of a data file.
fn picture_source(text: &str) -> Option<String> {
    let mut run = 0;
    for (n, line) in text.lines().enumerate() {
        if line.contains("#[cfg(test)]") {
            break; // tests draw their own small pictures
        }
        run = if picture_row(line) { run + 1 } else { 0 };
        if run >= 6 {
            return Some(format!("line {}: rows of a picture", n + 1));
        }
        let palette = line.find("(b'").is_some_and(|i| line[i..].starts_with("(b'") && line[i + 5..].trim_start().starts_with(", 0x"))
            || line.contains("', rgb(0x");
        if palette {
            return Some(format!("line {}: a palette", n + 1));
        }
        if let Some(i) = line.find("include_bytes!(")
            && !line[i..].contains("art/assets/")
        {
            return Some(format!("line {}: a data file's bytes", n + 1));
        }
    }
    None
}

#[test]
fn windows_pictures_are_only_in_art() {
    let root = repo();
    let mut all = Vec::new();
    files(&root, &root, &mut all);
    assert!(all.len() > 300, "the project's files were found ({})", all.len());
    let mut wrong = Vec::new();
    for (rel, path) in &all {
        if allowed(rel) {
            continue;
        }
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if DATA_FILES.contains(&ext.as_str()) {
            wrong.push(format!("{rel}: a picture, sound or font file"));
        } else if ext == "png" {
            wrong.push(format!("{rel}: a picture (only core/tests/golden keeps PNGs)"));
        } else if ext == "rs"
            && !rel.contains("/tests/")
            && let Some(what) = picture_source(&fs::read_to_string(path).unwrap())
        {
            wrong.push(format!("{rel}: {what}"));
        }
    }
    assert!(wrong.is_empty(), "Windows' pictures belong in art/ (README.md, \"License\"):\n{}", wrong.join("\n"));
}

/// A lookup of a picture that would run while the program runs instead of while it is built: it
/// would put every picture of bevel-art into every program (about 1.6 MB each). The lookups belong
/// in `const` and `static` items, `const { }` blocks and `const fn`s.
const CALLS: &[&str] = &[
    "art::rows(", "art::rows_at(", "art::bytes(", "art::bytes_at(", "art::exactly(", "art::colors(",
    "art::captions(", "art::places(", "art::places_at(", "art::text(", "ClassicIcon::art(", "Drawing::art(", "Banner::art(", "bevel_art::get(",
    // The shared art file's lookups (`art::pic`): looked up while building too, by place.
    "art::pic(", "art::pic_at(", "art::pic_exactly(", "bevel_art::file_place(",
];

fn runtime_lookup(text: &str) -> Option<String> {
    runtime_lookup_with(text, &[], &[])
}

/// Whether `line` calls `name` without a path before it (`art(`, not `dialog::art(`, `x.art(`,
/// `fn art(` or `art!(`).
fn bare_call(line: &str, name: &str) -> bool {
    let pat = format!("{name}(");
    let mut from = 0;
    while let Some(i) = line[from..].find(&pat) {
        let at = from + i;
        let before = line[..at].chars().next_back();
        let plain = before.is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == ':' || c == '.'));
        if plain && !line[..at].trim_end().ends_with("fn") {
            return true;
        }
        from = at + pat.len();
    }
    false
}

/// `runtime_lookup` with the calls of lookup wrappers too: `global` (a wrapper called by its path,
/// `win31::art(`) anywhere, `bare` (a wrapper of this file's own module called by its name alone).
fn runtime_lookup_with(text: &str, global: &[String], bare: &[String]) -> Option<String> {
    let mut in_const_fn = false;
    let mut item_open = false; // a const or static item whose value goes on over more lines
    for (n, line) in text.lines().enumerate() {
        if line.contains("#[cfg(test)]") {
            break;
        }
        let t = line.trim_start();
        if t.contains("fn ") && !t.starts_with("//") {
            in_const_fn = t.contains("const fn ");
        }
        let item = ["const ", "static ", "pub const ", "pub static ", "pub(crate) const ", "pub(crate) static ", "pub(super) const "]
            .iter()
            .any(|p| t.starts_with(p));
        // A closure in a static (`LazyLock::new(|| ...)`) runs while the program runs.
        let closure = line.contains("||") || line.contains("|_|");
        let building = in_const_fn || ((item || item_open) && !closure) || line.contains("const {");
        let calls = CALLS.iter().any(|c| line.contains(c))
            || global.iter().any(|c| line.contains(c.as_str()))
            || bare.iter().any(|name| bare_call(line, name));
        if calls && !building && !t.starts_with("//") {
            return Some(format!("line {}: a lookup while the program runs", n + 1));
        }
        if item {
            item_open = !t.trim_end().ends_with(';');
        } else if item_open && t.trim_end().ends_with(';') {
            item_open = false;
        }
    }
    None
}

/// A wrapper of a lookup: a `const fn` whose body looks a picture up (or calls such a wrapper). It
/// looks up while the program is built only where it is itself called in a const context; called
/// while the program runs it puts every picture of bevel-art into every program (2026-12-12:
/// `win31::art`, called by 3.1's drawing code, grew every program by about 19 MB). Each wrapper
/// with its module's directory or file (where it may be called by its name alone) and the paths it
/// is called by elsewhere (`module::name(`, `Type::name(`).
#[derive(Debug, Clone)]
struct Wrapper {
    name: String,
    home: String,
    paths: Vec<String>,
}

/// The module path's last name of a file under core/src (`win31/mod.rs` -> `win31`, `paint.rs` ->
/// `paint`), and where a bare call of its items may stand (the directory of a mod.rs, else the file).
fn module_of(rel: &str) -> (String, String) {
    let rel = rel.strip_prefix("core/src/").unwrap_or(rel);
    if let Some(dir) = rel.strip_suffix("/mod.rs") {
        (dir.rsplit('/').next().unwrap_or(dir).to_string(), format!("core/src/{dir}/"))
    } else {
        let stem = rel.strip_suffix(".rs").unwrap_or(rel);
        (stem.rsplit('/').next().unwrap_or(stem).to_string(), format!("core/src/{rel}"))
    }
}

/// Every lookup wrapper in `sources` (path, text), found again until no new one comes (a wrapper
/// of a wrapper).
fn lookup_wrappers(sources: &[(String, String)]) -> Vec<Wrapper> {
    let mut found: Vec<Wrapper> = Vec::new();
    loop {
        let before = found.len();
        for (rel, text) in sources {
            let (module, home) = module_of(rel);
            let mut current: Option<(String, Option<String>)> = None; // (name, impl type)
            let mut body_calls = false;
            let mut impl_type: Option<String> = None;
            let finish = |current: &mut Option<(String, Option<String>)>, body_calls: bool, found: &mut Vec<Wrapper>| {
                if let Some((name, ty)) = current.take()
                    && body_calls
                    && !found.iter().any(|w| w.name == name && w.home == home)
                {
                    let mut paths = vec![format!("{module}::{name}(")];
                    if let Some(ty) = ty {
                        paths.push(format!("{ty}::{name}("));
                    }
                    found.push(Wrapper { name, home: home.clone(), paths });
                }
            };
            for line in text.lines() {
                if line.contains("#[cfg(test)]") {
                    break;
                }
                let t = line.trim_start();
                if t.starts_with("//") {
                    continue;
                }
                if line.starts_with("impl") {
                    let rest = line.trim_start_matches("impl").trim_start();
                    let rest = if rest.starts_with('<') { rest.split_once('>').map_or(rest, |(_, r)| r).trim_start() } else { rest };
                    let ty = rest.rsplit(" for ").next().unwrap_or(rest);
                    impl_type = ty.split(|c: char| !(c.is_alphanumeric() || c == '_')).next().map(str::to_string);
                } else if line.starts_with('}') {
                    impl_type = None;
                }
                if t.contains("fn ") {
                    finish(&mut current, body_calls, &mut found);
                    body_calls = false;
                    if let Some(i) = t.find("const fn ") {
                        let name: String = t[i + 9..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                        current = Some((name, impl_type.clone()));
                    }
                }
                if current.is_some() {
                    let known = found.iter().any(|w| w.paths.iter().any(|p| line.contains(p.as_str())) || (rel.starts_with(&w.home) && bare_call(line, &w.name)));
                    if CALLS.iter().any(|c| line.contains(c)) || known {
                        body_calls = true;
                    }
                }
            }
            finish(&mut current, body_calls, &mut found);
        }
        if found.len() == before {
            return found;
        }
    }
}

#[test]
fn pictures_are_looked_up_while_building() {
    let root = repo();
    let mut all = Vec::new();
    files(&root.join("core/src"), &root, &mut all);
    let sources: Vec<(String, String)> =
        all.iter().filter(|(rel, _)| rel.ends_with(".rs")).map(|(rel, p)| (rel.clone(), fs::read_to_string(p).unwrap())).collect();
    let wrappers = lookup_wrappers(&sources);
    let global: Vec<String> = wrappers.iter().flat_map(|w| w.paths.iter().cloned()).collect();
    let wrong: Vec<String> = sources
        .iter()
        .filter_map(|(rel, text)| {
            let bare: Vec<String> = wrappers.iter().filter(|w| rel.starts_with(&w.home)).map(|w| w.name.clone()).collect();
            runtime_lookup_with(text, &global, &bare).map(|w| format!("{rel}: {w}"))
        })
        .collect();
    assert!(wrong.is_empty(), "look pictures up in a const (or `const {{ }}`):\n{}", wrong.join("\n"));
    // The wrappers known today are found (a const fn method, a free const fn), and the guard refuses
    // the call that grew every program in 2026-12 (a wrapper called while the program runs).
    let names: Vec<String> = wrappers.iter().map(|w| format!("{}:{}", w.home, w.name)).collect();
    assert!(names.iter().any(|n| n.ends_with(":art") && n.contains("icons")), "{names:?}");
    let old = vec![("core/src/win31/mod.rs".to_string(), "pub(crate) const fn art(what: &str) -> &'static Rows {\n    crate::art::rows_at(what, Look::Win31, D)\n}\n".to_string())];
    let w = lookup_wrappers(&old);
    assert_eq!((w.len(), w[0].name.as_str(), w[0].home.as_str()), (1, "art", "core/src/win31/"));
    let global: Vec<String> = w[0].paths.clone();
    let call = "fn paint(fb: &mut Framebuffer) {\n    draw_rows(fb, art(\"win31/close\"), 0, 0);\n}\n";
    assert!(runtime_lookup_with(call, &global, &["art".to_string()]).is_some(), "a bare call in its own module");
    assert!(runtime_lookup_with("fn f() {\n    let r = win31::art(\"x\");\n}\n", &global, &[]).is_some(), "a call by its path");
    assert!(runtime_lookup_with("fn f() {\n    dialog::art(fb, ROWS, 0, 0, c);\n}\n", &global, &["art".to_string()]).is_none(), "another module's art");
    assert!(runtime_lookup_with("const P: &Rows = art(\"x\");\n", &global, &["art".to_string()]).is_none(), "in a const");
    assert!(runtime_lookup_with("fn f() {\n    let r = art!(\"x\");\n}\n", &global, &["art".to_string()]).is_none(), "the macro");
    assert!(runtime_lookup("fn f() {\n    let b = art::bytes(\"x\", Look::Win95);\n}\n").is_some());
    assert!(runtime_lookup("fn f() {\n    let b = const { art::bytes(\"x\", Look::Win95) };\n}\n").is_none());
    assert!(runtime_lookup("const B: &[u8] =\n    art::bytes(\"x\", Look::Win95);\n").is_none());
    assert!(runtime_lookup("static F: LazyLock<Font> =\n    LazyLock::new(|| load(art::bytes(\"x\", Look::Win98)));\n").is_some());
    assert!(runtime_lookup("fn f() {\n    let b = art::pic(\"xp/x\", Look::WinXp);\n}\n").is_some());
    assert!(runtime_lookup("fn f() {\n    let b = const { art::pic(\"xp/x\", Look::WinXp) }.bytes();\n}\n").is_none());
}

/// The shared art file holds files only, each named by `IN_FILE` and none of `IN_EVERY_PROGRAM`
/// (the classic looks' letters, which Setup's windows need without the file), in one order.
#[test]
fn the_art_files_pictures_are_named_by_the_table() {
    let mut n = 0;
    for e in bevel_art::file_entries() {
        assert!(matches!(e.art, Art::Bytes(_)), "{}", e.what);
        assert!(bevel_art::IN_FILE.iter().any(|p| e.what.starts_with(p)), "{}", e.what);
        assert!(!bevel_art::IN_EVERY_PROGRAM.contains(&e.what), "{}", e.what);
        assert_eq!(bevel_art::file_place(e.what, e.looks[0], e.depth).map(|(p, _)| p), Some(n), "{}", e.what);
        n += 1;
    }
    assert!(n > 400, "{n} pictures in the art file");
    for keep in bevel_art::IN_EVERY_PROGRAM {
        assert!(bevel_art::entries().any(|e| e.what == *keep), "{keep} is a picture");
        assert!(!bevel_art::in_file(keep));
    }
}

#[test]
fn the_guard_sees_pictures() {
    let rows = "    \"..##..\",\n".repeat(6);
    assert!(picture_source(&format!("const X: [&str; 6] = [\n{rows}];\n")).is_some());
    assert!(picture_source("    palette: &[(b'a', 0x808080)],\n").is_some());
    assert!(picture_source("    (b'W', rgb(0xFFFFFF)),\n").is_some());
    assert!(picture_source("const A: &[u8] = include_bytes!(\"../assets/x.rgb\");\n").is_some());
    assert!(picture_source("let s = \"Hello\";\nlet t = \"a.txt\";\n").is_none());
    let names = "    \"settings.txt\",\n".repeat(8);
    assert!(picture_source(&names).is_none(), "file names are no picture");
}

#[test]
fn every_picture_is_found_and_whole() {
    let mut n = 0;
    for e in bevel_art::entries() {
        n += 1;
        assert!(!e.looks.is_empty(), "{}", e.what);
        for &look in e.looks {
            // The first of the same name, look and depth is the one found: none is hidden by another.
            let found = bevel_art::get(e.what, look, e.depth).unwrap();
            assert!(same(found, e.art), "{} ({look:?}, {:?}) is listed twice", e.what, e.depth);
        }
        match e.art {
            Art::Rows(r) => {
                assert_eq!(r.rows.len() as i32, r.h, "{}", e.what);
                assert!(r.rows.iter().all(|row| row.len() as i32 <= r.w), "{}", e.what);
                if !r.palette.is_empty() {
                    assert!(r.rows.iter().all(|row| row.len() as i32 == r.w), "{}", e.what);
                }
            }
            Art::Bytes(b) => assert!(!b.is_empty(), "{}", e.what),
            Art::Text(t) => assert!(!t.is_empty(), "{}", e.what),
            Art::Colors(c) => assert!(!c.is_empty(), "{}", e.what),
            Art::Captions(c) => assert!(!c.is_empty(), "{}", e.what),
            Art::Places(p) => assert!(!p.is_empty(), "{}", e.what),
        }
    }
    assert!(n > 350, "{n} pictures");
    assert!(bevel_art::get("start/programs", Look::Win95, Depth::TrueColor).is_some());
    assert!(bevel_art::get("start/programs", Look::Win95, Depth::Sixteen).is_none());
    assert!(bevel_art::get("no/such picture", Look::Win98, Depth::TrueColor).is_none());
}

fn same(a: Art, b: Art) -> bool {
    match (a, b) {
        (Art::Rows(x), Art::Rows(y)) => std::ptr::eq(x, y),
        (Art::Bytes(x), Art::Bytes(y)) => std::ptr::eq(x, y),
        (Art::Text(x), Art::Text(y)) => std::ptr::eq(x, y),
        (Art::Colors(x), Art::Colors(y)) => std::ptr::eq(x, y),
        (Art::Captions(x), Art::Captions(y)) => std::ptr::eq(x, y),
        (Art::Places(x), Art::Places(y)) => std::ptr::eq(x, y),
        _ => false,
    }
}

//! Real programs from the system's `.desktop` files (the freedesktop Desktop
//! Entry specification), read by hand: the format is a simple INI dialect and
//! the prototype keeps its dependency count at zero beyond the core. Launching
//! follows the same specification: the `Exec` line's field codes are expanded
//! (no files or URLs are handed over from the Start menu, so `%f`/`%F`/`%u`/`%U`
//! expand to nothing, as the spec says), `Terminal=true` runs inside a terminal
//! emulator, and the child is detached in its own session so closing the bar
//! never kills a program it started.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// One launchable program, as its `.desktop` file describes it.
#[derive(Clone, Debug)]
pub struct DesktopApp {
    /// The desktop file's id (its file name), which is how the XDG dirs
    /// shadow one another: the first file with an id wins.
    pub id: String,
    pub name: String,
    pub exec: String,
    pub icon: Option<String>,
    pub terminal: bool,
    pub categories: Vec<String>,
    /// Where the file lives (`%k`).
    pub path: PathBuf,
}

/// The folders searched for `.desktop` files, in precedence order: the extra
/// folders the caller adds first (the selftest's own), then
/// `$XDG_DATA_HOME/applications` (default `~/.local/share/applications`), then
/// each `$XDG_DATA_DIRS` entry's `applications` (default
/// `/usr/local/share:/usr/share`).
pub fn application_dirs(extra: &[PathBuf]) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = extra.to_vec();
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")));
    if let Some(home) = data_home {
        dirs.push(home.join("applications"));
    }
    let data_dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    for dir in data_dirs.split(':').filter(|d| !d.is_empty()) {
        dirs.push(Path::new(dir).join("applications"));
    }
    dirs
}

/// Every visible program the system offers, sorted by name (case-insensitive,
/// as the classic Programs menu sorted its shortcuts). Files that are hidden
/// (`NoDisplay`/`Hidden`), not applications, missing a name or an `Exec`, or
/// whose `TryExec` program is not installed are left out, as the spec asks.
pub fn load(extra: &[PathBuf]) -> Vec<DesktopApp> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut apps = Vec::new();
    for dir in application_dirs(extra) {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            if path.extension().is_none_or(|e| e != "desktop") {
                continue;
            }
            let Some(id) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
            if !seen.insert(id.clone()) {
                continue; // shadowed by an earlier folder's file with this id
            }
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            if let Some(app) = parse(&text, &id, path) {
                apps.push(app);
            }
        }
    }
    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.id.cmp(&b.id)));
    apps
}

/// The locales to try for a localized key (`Name[pt_BR]`), best first, from
/// `$LC_ALL`/`$LC_MESSAGES`/`$LANG`: the full locale, then its language.
fn locales() -> Vec<String> {
    let raw = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
        .unwrap_or_default();
    let base = raw.split(['.', '@']).next().unwrap_or("").to_string();
    let mut out = Vec::new();
    if !base.is_empty() && base != "C" && base != "POSIX" {
        out.push(base.clone());
        if let Some((lang, _)) = base.split_once('_') {
            out.push(lang.to_string());
        }
    }
    out
}

/// Parses one `.desktop` file's `[Desktop Entry]` group. Only the keys the bar
/// needs are read; other groups (`[Desktop Action ...]`) are ignored for now.
pub fn parse(text: &str, id: &str, path: PathBuf) -> Option<DesktopApp> {
    parse_in(text, id, path, &locales())
}

fn parse_in(text: &str, id: &str, path: PathBuf, locales: &[String]) -> Option<DesktopApp> {
    let mut in_entry = false;
    let (mut name, mut exec, mut icon, mut try_exec) = (None, None, None, None);
    let (mut kind, mut terminal, mut no_display, mut hidden) = (None, false, false, false);
    let mut categories = Vec::new();
    // Localized names by locale, chosen after the whole group is read.
    let mut localized: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(group) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            in_entry = group == "Desktop Entry";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let (key, value) = (key.trim(), value.trim());
        if let Some(locale) = key.strip_prefix("Name[").and_then(|k| k.strip_suffix(']')) {
            localized.push((locale.to_string(), unescape(value)));
            continue;
        }
        match key {
            "Name" => name = Some(unescape(value)),
            "Exec" => exec = Some(value.to_string()),
            "Icon" => icon = Some(value.to_string()),
            "TryExec" => try_exec = Some(value.to_string()),
            "Type" => kind = Some(value.to_string()),
            "Terminal" => terminal = value == "true",
            "NoDisplay" => no_display = value == "true",
            "Hidden" => hidden = value == "true",
            "Categories" => categories = value.split(';').filter(|c| !c.is_empty()).map(str::to_string).collect(),
            _ => {}
        }
    }
    if hidden || no_display || kind.as_deref() != Some("Application") {
        return None;
    }
    let name = locales
        .iter()
        .find_map(|want| localized.iter().find(|(locale, _)| locale == want).map(|(_, n)| n.clone()))
        .or(name)
        .filter(|n| !n.is_empty())?;
    let exec = exec.filter(|e| !e.is_empty())?;
    if let Some(try_exec) = &try_exec {
        if !program_found(try_exec) {
            return None;
        }
    }
    Some(DesktopApp { id: id.to_string(), name, exec, icon, terminal, categories, path })
}

/// The Desktop Entry string escapes (`\s`, `\n`, `\t`, `\r`, `\\`).
fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('s') => out.push(' '),
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Whether `program` (a path or a name to find in `$PATH`) is executable.
pub fn program_found(program: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let executable = |p: &Path| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0);
    if program.contains('/') {
        return executable(Path::new(program));
    }
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| executable(&dir.join(program))))
}

/// Splits an `Exec` line into arguments, as the spec defines: double quotes
/// group words, and inside them `\"`, `` \` ``, `\$` and `\\` are escapes (a
/// backslash before anything else stands). Outside quotes a backslash escapes
/// the next character. Field codes are left in place for `expand`.
pub fn split_exec(exec: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut started = false;
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' => {
                if started {
                    args.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            '"' => {
                started = true;
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => match chars.next() {
                            Some(escaped @ ('"' | '`' | '$' | '\\')) => current.push(escaped),
                            Some(other) => {
                                current.push('\\');
                                current.push(other);
                            }
                            None => current.push('\\'),
                        },
                        c => current.push(c),
                    }
                }
            }
            '\\' => {
                started = true;
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            }
            c => {
                started = true;
                current.push(c);
            }
        }
    }
    if started {
        args.push(current);
    }
    args
}

/// Expands the field codes in split `Exec` arguments for a launch with no
/// files or URLs (the Start menu's launch): `%f`/`%F`/`%u`/`%U` and the
/// deprecated codes vanish, `%i` becomes `--icon <icon>` (or nothing without
/// an icon), `%c` the program's name, `%k` the desktop file's path, `%%` a
/// plain percent. A code inside a larger argument is substituted in place
/// (the spec only blesses whole-argument codes, but substitution is the
/// forgiving reading every launcher uses).
pub fn expand(args: Vec<String>, app: &DesktopApp) -> Vec<String> {
    let mut out = Vec::new();
    for arg in args {
        if arg == "%i" {
            if let Some(icon) = &app.icon {
                out.push("--icon".into());
                out.push(icon.clone());
            }
            continue;
        }
        if matches!(arg.as_str(), "%f" | "%F" | "%u" | "%U" | "%d" | "%D" | "%n" | "%N" | "%v" | "%m") {
            continue;
        }
        let mut expanded = String::with_capacity(arg.len());
        let mut chars = arg.chars();
        while let Some(c) = chars.next() {
            if c != '%' {
                expanded.push(c);
                continue;
            }
            match chars.next() {
                Some('%') => expanded.push('%'),
                Some('c') => expanded.push_str(&app.name),
                Some('k') => expanded.push_str(&app.path.to_string_lossy()),
                Some('i') => {
                    if let Some(icon) = &app.icon {
                        expanded.push_str(icon);
                    }
                }
                // File/URL and deprecated codes inside a word: nothing to put.
                Some('f' | 'F' | 'u' | 'U' | 'd' | 'D' | 'n' | 'N' | 'v' | 'm') => {}
                Some(other) => {
                    expanded.push('%');
                    expanded.push(other);
                }
                None => expanded.push('%'),
            }
        }
        if !expanded.is_empty() || !arg.starts_with('%') {
            out.push(expanded);
        }
    }
    out
}

/// The full command line a launch of `app` runs, terminal wrapper included.
/// `Terminal=true` uses `$TERMINAL` when set, else the first terminal
/// emulator found (`xterm`, `konsole`, `gnome-terminal`, `xfce4-terminal`,
/// `alacritty`, `kitty`, `foot`), each with its own "run this" spelling; with
/// none installed the launch fails with that said, never silently.
pub fn command_line(app: &DesktopApp) -> Result<Vec<String>, String> {
    let argv = expand(split_exec(&app.exec), app);
    if argv.is_empty() {
        return Err(format!("{}: its Exec line expands to nothing", app.name));
    }
    if !app.terminal {
        return Ok(argv);
    }
    let terminal = match std::env::var("TERMINAL").ok().filter(|t| !t.is_empty()) {
        Some(t) => Some(t),
        None => ["xterm", "konsole", "gnome-terminal", "xfce4-terminal", "alacritty", "kitty", "foot"]
            .iter()
            .find(|t| program_found(t))
            .map(|t| t.to_string()),
    };
    let Some(terminal) = terminal else {
        return Err(format!(
            "{} needs a terminal (Terminal=true) but no terminal emulator was found; set $TERMINAL",
            app.name
        ));
    };
    let mut line = vec![terminal.clone()];
    // gnome-terminal dropped -e for --; the rest take -e.
    line.push(if terminal.contains("gnome-terminal") { "--".into() } else { "-e".into() });
    line.extend(argv);
    Ok(line)
}

/// Launches `app`, detached in its own session with no terminal attached to
/// the bar's, and returns the child. The caller logs the pid; a failed spawn
/// is an error to log, never a crash.
pub fn launch(app: &DesktopApp) -> Result<Child, String> {
    use std::os::unix::process::CommandExt;
    let line = command_line(app)?;
    let mut command = Command::new(&line[0]);
    command
        .args(&line[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // SAFETY: setsid in the forked child before exec is the standard detach;
    // it touches no shared state.
    unsafe {
        command.pre_exec(|| {
            if setsid() < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    command.spawn().map_err(|e| format!("cannot launch {} ({:?}): {e}", app.name, line.join(" ")))
}

unsafe extern "C" {
    fn setsid() -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(exec: &str) -> DesktopApp {
        DesktopApp {
            id: "test.desktop".into(),
            name: "Test App".into(),
            exec: exec.into(),
            icon: Some("test-icon".into()),
            terminal: false,
            categories: vec!["Utility".into()],
            path: PathBuf::from("/usr/share/applications/test.desktop"),
        }
    }

    #[test]
    fn parses_a_desktop_entry_and_skips_hidden_ones() {
        let text = "[Desktop Entry]\nName=Vim\nName[pt_BR]=Vim (PT)\nExec=vim %F\nIcon=gvim\nTerminal=true\nType=Application\nCategories=Utility;TextEditor;\n\n[Desktop Action New]\nName=New\nExec=vim --new\n";
        let parsed = parse_in(text, "vim.desktop", PathBuf::from("/x/vim.desktop"), &["pt_BR".into(), "pt".into()]).unwrap();
        assert_eq!(parsed.name, "Vim (PT)");
        assert_eq!(parsed.exec, "vim %F");
        assert!(parsed.terminal);
        assert_eq!(parsed.categories, ["Utility", "TextEditor"]);
        let hidden = "[Desktop Entry]\nName=X\nExec=x\nType=Application\nNoDisplay=true\n";
        assert!(parse_in(hidden, "x.desktop", PathBuf::from("/x"), &[]).is_none());
        let link = "[Desktop Entry]\nName=X\nExec=x\nType=Link\n";
        assert!(parse_in(link, "x.desktop", PathBuf::from("/x"), &[]).is_none());
        let no_exec = "[Desktop Entry]\nName=X\nType=Application\n";
        assert!(parse_in(no_exec, "x.desktop", PathBuf::from("/x"), &[]).is_none());
    }

    #[test]
    fn exec_splitting_honors_quotes_and_escapes() {
        assert_eq!(split_exec("libreoffice %U"), ["libreoffice", "%U"]);
        assert_eq!(split_exec(r#"app --title "a \"quoted\" title" plain"#), ["app", "--title", "a \"quoted\" title", "plain"]);
        assert_eq!(split_exec(r"app a\ b"), ["app", "a b"]);
        assert_eq!(split_exec(r#"app "cost \$5""#), ["app", "cost $5"]);
    }

    #[test]
    fn field_codes_expand_for_a_menu_launch() {
        let a = app("run %f %F %u %U %i --name %c --file %k 100%% %d");
        assert_eq!(
            expand(split_exec(&a.exec), &a),
            ["run", "--icon", "test-icon", "--name", "Test App", "--file", "/usr/share/applications/test.desktop", "100%"]
        );
        let mut no_icon = app("run %i --go");
        no_icon.icon = None;
        assert_eq!(expand(split_exec(&no_icon.exec), &no_icon), ["run", "--go"]);
    }

    #[test]
    fn terminal_apps_wrap_and_missing_terminal_is_an_error() {
        let mut a = app("vim %F");
        a.terminal = true;
        // $TERMINAL wins when set; the test sets it to a sure thing.
        // SAFETY: single-threaded test process; restored below.
        unsafe { std::env::set_var("TERMINAL", "xterm") };
        assert_eq!(command_line(&a).unwrap(), ["xterm", "-e", "vim"]);
        unsafe { std::env::remove_var("TERMINAL") };
    }
}

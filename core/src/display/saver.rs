//! The Screen Saver page of Display Properties, the per-saver Settings dialog, and every
//! decision behind them (`crate::screensaver` owns the catalogue and the animation; this
//! module owns what the person chose and what a host must do about it).
//!
//! Rules that shape everything here (docs/windows-parity.md, "Screen savers"):
//!
//! - Nothing of the system's is replaced: no `.scr` file is touched, ever. The saver is
//!   Bevel's own program (`programs/screensaver`), started by hand, by the Preview button,
//!   or — only if the person opts in — by Windows itself.
//! - Registering as the user's screen saver is **off by default** and opt-in: the page's
//!   check box, applied with OK/Apply, behind an explicit confirmation the host asks
//!   (`RegistrationPlan::needs_confirmation`). Turning it off restores exactly what was
//!   there before (`Previous`), so the undo is the same check box.
//! - The core decides, the Win32 host writes: `plan_registration` turns (desired, the
//!   registry as read, what was saved) into the exact values to set or delete under
//!   `HKCU\Control Panel\Desktop`. No registry code lives here.
//! - A password or lock on return is Windows' business only; there is no password
//!   control here and none is ever asked for, checked or stored.
//!
//! What the person chose is kept in `screensaver.txt` in the data folder (`FILE`): the
//! saver, the wait in minutes, whether registration was opted into, the seed the next
//! run starts from, each saver's own settings, and the registry values registration
//! replaced (so turning it off can put them back).

use crate::dialog::{self, TitleButtons};
use crate::display::form::{List, Part, paint_box};
use crate::edit::Edit;
use crate::fb::{Framebuffer, Icon, Rect};
use crate::kit::{self, Effect, Key, Mods, Press};
use crate::properties::{check_box, group_box};
use crate::screensaver::{self, Config, Saver, SaverEra, SaverId, SettingKind};
use crate::text::{Font, Fonts};
use crate::theme::{Era, Theme, rgb};

/// The name of screensaver.txt, where the choice is kept (the data folder).
pub const FILE: &str = "screensaver.txt";

/// The wait the page first shows, in minutes (Windows' own first wait).
pub const DEFAULT_WAIT_MINUTES: u32 = 10;
/// The wait's bounds, as the classic up-down control had them.
pub const WAIT_MINUTES: std::ops::RangeInclusive<u32> = 1..=999;

/// The seed a first run starts from, before any is saved.
pub const FIRST_SEED: u64 = 0x5EED_95A0_1995_0001;

/// The seed after `seed`: the run that uses `seed` saves this for the next one, so two
/// runs in a row differ while every run stays reproducible from the file.
pub fn next_seed(seed: u64) -> u64 {
    // xorshift64*, as the savers' own generator.
    let mut x = if seed == 0 { FIRST_SEED } else { seed };
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    let next = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
    if next == 0 { FIRST_SEED } else { next }
}

/// The registry values registration replaced, kept in screensaver.txt so turning
/// registration off puts them back exactly. `None` is "the value was not there".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Previous {
    /// `SCRNSAVE.EXE` as it was.
    pub exe: Option<String>,
    /// `ScreenSaveActive` as it was ("1"/"0").
    pub active: Option<String>,
    /// `ScreenSaveTimeOut` as it was (seconds, as text: that is how Windows keeps it).
    pub timeout: Option<String>,
}

/// Everything screensaver.txt holds.
#[derive(Clone, Debug, PartialEq)]
pub struct SaverSettings {
    /// The saver chosen on the page (`None`: "(None)").
    pub chosen: Option<SaverId>,
    /// Minutes of idleness before Windows starts it, once registered.
    pub wait_minutes: u32,
    /// The person opted into registration (off by default; only ever set by the page's
    /// check box with OK/Apply, and only once the host's confirmation said yes).
    pub registered: bool,
    /// The seed the next full-screen run starts from.
    pub seed: u64,
    /// Each saver's own settings, by catalogue order.
    pub configs: Vec<(SaverId, Config)>,
    /// What registration replaced, while it is on.
    pub previous: Option<Previous>,
}

impl Default for SaverSettings {
    fn default() -> SaverSettings {
        SaverSettings {
            chosen: None,
            wait_minutes: DEFAULT_WAIT_MINUTES,
            registered: false,
            seed: FIRST_SEED,
            configs: Vec::new(),
            previous: None,
        }
    }
}

impl SaverSettings {
    /// A saver's settings: the person's, or its defaults.
    pub fn config(&self, id: SaverId) -> Config {
        self.configs.iter().find(|(s, _)| *s == id).map(|(_, c)| c.clone()).unwrap_or_else(|| screensaver::default_config(id))
    }

    /// Keeps a saver's settings (sanitized by the core's own rule).
    pub fn set_config(&mut self, id: SaverId, config: Config) {
        let config = config.sanitized();
        match self.configs.iter_mut().find(|(s, _)| *s == id) {
            Some((_, kept)) => *kept = config,
            None => self.configs.push((id, config)),
        }
    }

    /// The choice the page opens on.
    pub fn choice(&self) -> SaverChoice {
        SaverChoice { chosen: self.chosen, wait_minutes: self.wait_minutes, registered: self.registered }
    }

    /// The file's text: `name = value` lines, like the rest of Bevel's settings files.
    pub fn to_text(&self) -> String {
        let mut out = String::from(
            "# Bevel Frutivia's screen saver (Display Properties, Screen Saver page).\n\
             # Registering as the Windows screen saver is off unless \"registered\" says yes;\n\
             # it was turned on from that page, and turning it off there restores the\n\
             # \"previous\" values below. No system .scr file is ever replaced.\n",
        );
        out += &format!("saver = {}\n", self.chosen.map_or("(None)", SaverId::slug));
        out += &format!("wait minutes = {}\n", self.wait_minutes);
        out += &format!("registered = {}\n", if self.registered { "yes" } else { "no" });
        out += &format!("seed = {}\n", self.seed);
        if let Some(previous) = &self.previous {
            for (name, value) in
                [("previous exe", &previous.exe), ("previous active", &previous.active), ("previous timeout", &previous.timeout)]
            {
                out += &format!("{name} = {}\n", value.as_deref().unwrap_or("(none)"));
            }
        }
        // Catalogue order, so the file reads the same whoever wrote it.
        for info in screensaver::catalog() {
            if let Some((_, config)) = self.configs.iter().find(|(s, _)| *s == info.id) {
                out += &format!("[{}]\n{}", info.id.slug(), config.to_text());
            }
        }
        out
    }

    /// Reads the file over the defaults. Unknown lines, unknown savers and unreadable
    /// numbers are ignored, so a hand-edited file can never break the saver. The file
    /// itself is never changed by reading it.
    pub fn parse(text: &str) -> SaverSettings {
        let mut settings = SaverSettings::default();
        let mut previous = Previous::default();
        let mut saw_previous = false;
        let mut section: Option<SaverId> = None;
        let mut section_lines: Vec<String> = Vec::new();
        let flush = |settings: &mut SaverSettings, section: Option<SaverId>, lines: &mut Vec<String>| {
            if let Some(id) = section {
                let config = Config::parse(id, &lines.join("\n"));
                settings.set_config(id, config);
            }
            lines.clear();
        };
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                flush(&mut settings, section, &mut section_lines);
                section = SaverId::from_slug(name);
                continue;
            }
            if section.is_some() {
                section_lines.push(line.to_string());
                continue;
            }
            let Some((name, value)) = line.split_once('=') else { continue };
            let (name, value) = (name.trim().to_ascii_lowercase(), value.trim());
            match name.as_str() {
                "saver" => settings.chosen = SaverId::from_slug(value),
                "wait minutes" => {
                    if let Ok(n) = value.parse::<u32>() {
                        settings.wait_minutes = n.clamp(*WAIT_MINUTES.start(), *WAIT_MINUTES.end());
                    }
                }
                "registered" => settings.registered = value.eq_ignore_ascii_case("yes") || value == "1",
                "seed" => {
                    if let Ok(n) = value.parse::<u64>() {
                        settings.seed = if n == 0 { FIRST_SEED } else { n };
                    }
                }
                "previous exe" | "previous active" | "previous timeout" => {
                    saw_previous = true;
                    let kept = (value != "(none)" && !value.is_empty()).then(|| value.to_string());
                    match name.as_str() {
                        "previous exe" => previous.exe = kept,
                        "previous active" => previous.active = kept,
                        _ => previous.timeout = kept,
                    }
                }
                _ => {}
            }
        }
        flush(&mut settings, section, &mut section_lines);
        settings.previous = saw_previous.then_some(previous);
        // Registration without a saver chosen is no registration (the page grays the
        // check box at "(None)"); the saved previous values stay, for the undo.
        if settings.chosen.is_none() {
            settings.registered = false;
        }
        settings
    }
}

/// `text` with the lines `settings` owns set from it: the whole file is Bevel's own
/// (unlike background.txt, nothing else writes it), so this is `to_text` — kept as a
/// named step so a host's `state_file::change` reads like the Background page's.
pub fn with_settings(_text: &str, settings: &SaverSettings) -> String {
    settings.to_text()
}

// ---- the classic arguments ----

/// What one start of the saver program is for, from its arguments: the classic screen
/// saver switches every Windows since 95 has used, plus one documented extension of
/// ours — a saver slug (`mystify`, `3d-pipes`, ...) naming which saver, so Display
/// Properties can preview and configure the one selected on its page before Apply.
/// Windows itself, starting the registered saver, passes only the classic switch, and
/// the chosen saver is read from screensaver.txt then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// `/s`: full screen on every monitor, until the mouse moves or a key is pressed.
    Run(Option<SaverId>),
    /// `/p <hwnd>`: the preview, a child window filling the parent window given (the
    /// little monitor in Display Properties). The parent owns the lifetime: when it
    /// goes, the preview goes.
    Preview { parent: usize, saver: Option<SaverId> },
    /// `/c`, or no argument at all: the chosen saver's Settings dialog.
    Configure(Option<SaverId>),
}

/// Reads the arguments (without the program's own name). The switches are `/s`, `/p`
/// and `/c` (a `-` serves too, any case; `/p:1234` and `/c:1234` carry the parent
/// window as some Windows versions pass it). `/a` (the old password change) is not
/// ours to answer — a password is Windows' business — so it opens the Settings dialog
/// like `/c`. Anything unrecognized is ignored; with nothing recognized the start is
/// a configuration, as a double-click on a `.scr` always was.
pub fn parse_args(args: &[String]) -> Mode {
    let mut mode: Option<Mode> = None;
    let mut saver: Option<SaverId> = None;
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].trim();
        i += 1;
        if let Some(id) = SaverId::from_slug(arg) {
            saver = Some(id);
            continue;
        }
        let Some(switch) = arg.strip_prefix(['/', '-']) else { continue };
        let (letter, attached) = match switch.split_once(':') {
            Some((letter, rest)) => (letter, Some(rest)),
            None => (switch, None),
        };
        let parent = |attached: Option<&str>, args: &[String], i: &mut usize| -> usize {
            if let Some(text) = attached
                && let Ok(n) = text.trim().parse::<usize>()
            {
                return n;
            }
            if *i < args.len()
                && let Ok(n) = args[*i].trim().parse::<usize>()
            {
                *i += 1;
                return n;
            }
            0
        };
        match letter.to_ascii_lowercase().as_str() {
            "s" => mode = Some(Mode::Run(None)),
            "p" => {
                let parent = parent(attached, args, &mut i);
                mode = Some(Mode::Preview { parent, saver: None });
            }
            "c" | "a" => {
                // The parent window some Windows pass with /c is not needed: the dialog
                // is a window of its own either way.
                let _ = parent(attached, args, &mut i);
                mode = Some(Mode::Configure(None));
            }
            _ => {}
        }
    }
    match mode.unwrap_or(Mode::Configure(None)) {
        Mode::Run(_) => Mode::Run(saver),
        Mode::Preview { parent, .. } => Mode::Preview { parent, saver },
        Mode::Configure(_) => Mode::Configure(saver),
    }
}

// ---- registering as the user's screen saver: the decision ----

/// The screen-saver values of `HKCU\Control Panel\Desktop` as the host read them.
/// `None` is "the value is not there" (or could not be read as text).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegistryState {
    pub exe: Option<String>,
    pub active: Option<String>,
    pub timeout: Option<String>,
}

/// One registry value the host must write, or delete. Only these three values, only
/// under `HKCU\Control Panel\Desktop`, only from a plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegAction {
    SetExe(String),
    DeleteExe,
    SetActive(bool),
    DeleteActive,
    /// Seconds, written as text as Windows keeps it.
    SetTimeoutSecs(u32),
    DeleteTimeout,
}

/// What applying a registration choice means, decided whole before anything is
/// written: the values to write, whether the person must confirm first (only when
/// registration would replace a screen saver that is not already ours), and what to
/// keep in screensaver.txt afterwards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegistrationPlan {
    pub actions: Vec<RegAction>,
    pub needs_confirmation: bool,
    /// The `previous` to save with the choice (`None`: nothing of ours is registered,
    /// or nothing was replaced).
    pub previous: Option<Previous>,
    /// Whether registration counts as on once the actions are written. False when the
    /// choice was on but could not be honored (no saver chosen, no program path).
    pub registered: bool,
}

/// Whether a `SCRNSAVE.EXE` value points at our program: the same path, quoted or
/// not, in any case (Windows paths compare without case).
pub fn is_ours(exe_value: Option<&str>, our_path: &str) -> bool {
    let Some(value) = exe_value else { return false };
    let value = value.trim().trim_matches('"').trim();
    let ours = our_path.trim().trim_matches('"').trim();
    !ours.is_empty() && value.eq_ignore_ascii_case(ours)
}

/// Decides registration. `desired_on` is the page's check box as applied;
/// `wait_minutes` its wait; `our_path` the saver program's full path; `current` the
/// registry as read now; `saved` the `previous` kept from when registration was
/// turned on.
///
/// - Turning on over someone else's saver (or none): confirmation first, and the
///   current values are saved whole for the undo.
/// - Turning on again while already ours (a new wait, a new saver): no confirmation,
///   the first saved values stay the ones the undo restores.
/// - Turning off while ours: the saved values go back exactly (a value that was not
///   there is deleted again). With nothing saved, our values are simply deleted.
/// - Turning off while the registry points elsewhere (the person changed their saver
///   in Windows' own settings meanwhile): nothing is touched. Their choice wins.
pub fn plan_registration(
    desired_on: bool,
    chosen: Option<SaverId>,
    wait_minutes: u32,
    our_path: &str,
    current: &RegistryState,
    saved: Option<&Previous>,
) -> RegistrationPlan {
    let ours_now = is_ours(current.exe.as_deref(), our_path);
    if !desired_on {
        if !ours_now {
            return RegistrationPlan { actions: Vec::new(), needs_confirmation: false, previous: None, registered: false };
        }
        let previous = saved.cloned().unwrap_or_default();
        let mut actions = Vec::new();
        match &previous.exe {
            Some(exe) => actions.push(RegAction::SetExe(exe.clone())),
            None => actions.push(RegAction::DeleteExe),
        }
        match previous.active.as_deref() {
            Some("1") => actions.push(RegAction::SetActive(true)),
            Some("0") => actions.push(RegAction::SetActive(false)),
            Some(other) => actions.push(RegAction::SetActive(other.trim() != "0")),
            None => actions.push(RegAction::DeleteActive),
        }
        match previous.timeout.as_deref().and_then(|t| t.trim().parse::<u32>().ok()) {
            Some(secs) => actions.push(RegAction::SetTimeoutSecs(secs)),
            None if previous.timeout.is_some() => actions.push(RegAction::DeleteTimeout),
            None => actions.push(RegAction::DeleteTimeout),
        }
        return RegistrationPlan { actions, needs_confirmation: false, previous: None, registered: false };
    }
    if chosen.is_none() || our_path.trim().is_empty() {
        // Nothing to register: the check box cannot be honored, and the registry
        // stays exactly as it is.
        return RegistrationPlan { actions: Vec::new(), needs_confirmation: false, previous: saved.cloned(), registered: false };
    }
    let wait = wait_minutes.clamp(*WAIT_MINUTES.start(), *WAIT_MINUTES.end());
    let actions = vec![
        RegAction::SetExe(our_path.to_string()),
        RegAction::SetActive(true),
        RegAction::SetTimeoutSecs(wait * 60),
    ];
    if ours_now {
        RegistrationPlan { actions, needs_confirmation: false, previous: saved.cloned(), registered: true }
    } else {
        let previous = Previous { exe: current.exe.clone(), active: current.active.clone(), timeout: current.timeout.clone() };
        RegistrationPlan { actions, needs_confirmation: true, previous: Some(previous), registered: true }
    }
}

// ---- the Screen Saver page ----

/// What the page shows, and what is in effect: the saver, the wait, and whether
/// registration was opted into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SaverChoice {
    pub chosen: Option<SaverId>,
    pub wait_minutes: u32,
    pub registered: bool,
}

impl Default for SaverChoice {
    fn default() -> SaverChoice {
        SaverChoice { chosen: None, wait_minutes: DEFAULT_WAIT_MINUTES, registered: false }
    }
}

/// The page's controls, in the window's 1x pixels (the same places in every look: the
/// classic templates and XP's put the monitor and the group in the same spots).
pub mod layout {
    use crate::fb::Rect;

    /// The group around the controls, under the monitor.
    pub const GROUP: Rect = Rect::new(24, 248, 356, 156);
    pub const LABEL: (i32, i32) = (36, 268);
    /// The saver list, closed (a drop-down, as every Windows had it).
    pub const FIELD: Rect = Rect::new(36, 284, 220, 21);
    pub const SETTINGS: Rect = Rect::new(264, 284, 104, 23);
    pub const PREVIEW: Rect = Rect::new(264, 314, 104, 23);
    /// The chosen saver's one-line description, wrapped into two lines.
    pub const DESCRIPTION: Rect = Rect::new(36, 314, 220, 26);
    pub const WAIT_LABEL: (i32, i32) = (36, 345);
    pub const WAIT_FIELD: Rect = Rect::new(76, 341, 44, 21);
    pub const WAIT_UP: Rect = Rect::new(120, 341, 16, 10);
    pub const WAIT_DOWN: Rect = Rect::new(120, 352, 16, 10);
    pub const WAIT_UNIT: (i32, i32) = (142, 345);
    /// The opt-in check box (box and words).
    pub const REGISTER: Rect = Rect::new(36, 368, 332, 16);
    pub const NOTE: (i32, i32) = (36, 388);
    /// A row of the open list.
    pub const ROW: i32 = 13;

    /// The open list's frame, under the field.
    pub fn drop_frame(rows: usize) -> Rect {
        Rect::new(FIELD.x, FIELD.bottom(), FIELD.w, rows as i32 * ROW + 2)
    }
}

/// The Screen Saver page's state: the look's savers with "(None)" first, what the
/// page shows and what is in effect (Apply grays until they differ, as every page).
#[derive(Clone, Debug)]
pub struct SaverPage {
    pub era: SaverEra,
    /// "(None)", then the look's savers in catalogue order.
    pub entries: Vec<Option<SaverId>>,
    /// The row the closed list shows.
    pub sel: usize,
    /// The open list's highlighted row.
    pub drop: Option<usize>,
    pub shown: SaverChoice,
    pub applied: SaverChoice,
}

impl SaverPage {
    pub fn new(era: SaverEra, applied: SaverChoice) -> SaverPage {
        let entries: Vec<Option<SaverId>> =
            std::iter::once(None).chain(screensaver::for_era(era).into_iter().map(|info| Some(info.id))).collect();
        let mut page = SaverPage { era, entries, sel: 0, drop: None, shown: applied, applied };
        page.sync();
        page.applied = page.shown;
        page
    }

    /// The page shows what is in effect: a saver the look does not offer is "(None)"
    /// on the page (its choice is kept in the file for the look that offers it; the
    /// host only hands a page its own look's choice, so this is the guard, not the
    /// rule), the wait within its bounds, registration only with a saver.
    fn sync(&mut self) {
        self.shown.wait_minutes = self.shown.wait_minutes.clamp(*WAIT_MINUTES.start(), *WAIT_MINUTES.end());
        self.sel = self.entries.iter().position(|&e| e == self.shown.chosen).unwrap_or(0);
        self.shown.chosen = self.entries[self.sel];
        if self.shown.chosen.is_none() {
            self.shown.registered = false;
        }
    }

    /// The savers' names as the list shows them.
    pub fn names(&self) -> Vec<String> {
        self.entries
            .iter()
            .map(|entry| entry.map_or("(None)".to_string(), |id| screensaver::info(id).name.to_string()))
            .collect()
    }

    /// The saver the page shows chosen.
    pub fn chosen(&self) -> Option<SaverId> {
        self.shown.chosen
    }

    /// Row `i` chosen on the page (the preview follows at once, as the monitor did).
    pub fn choose_row(&mut self, i: usize) -> bool {
        let Some(&entry) = self.entries.get(i) else { return false };
        let changed = self.sel != i;
        self.sel = i;
        self.shown.chosen = entry;
        if entry.is_none() {
            self.shown.registered = false;
        }
        changed
    }

    /// Moves the selection by `delta` rows (clamped); true if it moved.
    pub fn step(&mut self, delta: i32) -> bool {
        let to = (self.sel as i32 + delta).clamp(0, self.entries.len() as i32 - 1) as usize;
        self.choose_row(to)
    }

    /// The next row whose name starts with `ch` (Windows' lists).
    pub fn find(&self, ch: char) -> Option<usize> {
        let names = self.names();
        let n = names.len();
        (1..=n).map(|k| (self.sel + k) % n).find(|&i| names[i].chars().next().is_some_and(|c| c.eq_ignore_ascii_case(&ch)))
    }

    /// The wait, set within its bounds; true if it changed.
    pub fn set_wait(&mut self, minutes: u32) -> bool {
        let minutes = minutes.clamp(*WAIT_MINUTES.start(), *WAIT_MINUTES.end());
        let changed = minutes != self.shown.wait_minutes;
        self.shown.wait_minutes = minutes;
        changed
    }

    /// The wait stepped by `delta` minutes (the up-down buttons and the arrow keys).
    pub fn step_wait(&mut self, delta: i32) -> bool {
        self.set_wait((self.shown.wait_minutes as i32 + delta).max(0) as u32)
    }

    /// A digit typed in the wait field: the classic edit took the number as typed,
    /// clamped when it is left. Here each digit shifts the value (at most three
    /// digits), so what shows is always a wait the page can apply.
    pub fn type_wait_digit(&mut self, digit: u32) -> bool {
        let next = if self.shown.wait_minutes >= 100 { digit } else { self.shown.wait_minutes * 10 + digit };
        self.set_wait(next.max(1))
    }

    /// The opt-in check box flipped (nothing is registered before OK or Apply, and
    /// the host's confirmation).
    pub fn toggle_registered(&mut self) -> bool {
        if self.shown.chosen.is_none() {
            return false;
        }
        self.shown.registered = !self.shown.registered;
        true
    }

    /// The page shows something else than what is in effect.
    pub fn changed(&self) -> bool {
        self.shown != self.applied
    }

    /// OK or Apply: what the page shows is now in effect; returned for the host to
    /// save and, for the registration part, to plan and write (`plan_registration`).
    pub fn apply(&mut self) -> SaverChoice {
        self.applied = self.shown;
        self.shown
    }

    /// The registration part changed since the last Apply (the host plans only then;
    /// a wait changed while registered is part of it).
    pub fn registration_changed(&self) -> bool {
        self.shown.registered != self.applied.registered
            || (self.shown.registered && self.shown.wait_minutes != self.applied.wait_minutes)
    }
}

/// Every part of the page with its rectangle, the topmost first (the open list over
/// everything under it).
pub fn parts(page: &SaverPage) -> Vec<(Part, Rect)> {
    let mut parts = Vec::new();
    if page.drop.is_some() {
        let frame = layout::drop_frame(page.entries.len());
        for i in 0..page.entries.len() {
            parts.push((Part::SaverRow(i), Rect::new(frame.x + 1, frame.y + 1 + i as i32 * layout::ROW, frame.w - 2, layout::ROW)));
        }
    }
    parts.extend([
        (Part::SaverList, layout::FIELD),
        (Part::SaverSettings, layout::SETTINGS),
        (Part::SaverPreview, layout::PREVIEW),
        (Part::SaverWaitUp, layout::WAIT_UP),
        (Part::SaverWaitDown, layout::WAIT_DOWN),
        (Part::SaverWait, layout::WAIT_FIELD),
        (Part::SaverRegister, layout::REGISTER),
    ]);
    parts
}

/// Whether a part of the page is usable: Settings, Preview, the wait and the opt-in
/// need a saver chosen (the classic pages grayed Settings and Preview at "(None)").
pub fn enabled(page: &SaverPage, part: Part) -> bool {
    match part {
        Part::SaverSettings | Part::SaverPreview | Part::SaverWait | Part::SaverWaitUp | Part::SaverWaitDown
        | Part::SaverRegister => page.chosen().is_some(),
        _ => true,
    }
}

/// Paints the page's controls under the monitor (the caller paints the monitor and
/// the window's frame, tabs and OK/Cancel/Apply, as for every page). The monitor's
/// screen is left black here: the host's preview child window (`/p`) covers it while
/// a saver is chosen, and black is what "(None)" shows.
pub fn paint_controls(
    fb: &mut Framebuffer,
    theme: &Theme,
    font: &Font,
    page: &SaverPage,
    focus: Part,
    pressed: Option<Part>,
    keys: bool,
) {
    let c = &theme.colors;
    let held = |part: Part| pressed == Some(part);
    let frame = Rect::new(layout::GROUP.x, layout::GROUP.y + 6, layout::GROUP.w, layout::GROUP.h - 6);
    group_box(fb, c, font, frame, "Screen Saver", keys);

    font.draw_label(fb, layout::LABEL, "&Screen saver:", i32::MAX, c.text, keys);
    // The closed list: the chosen name, highlighted while it has the keyboard.
    let field = dialog::well(fb, layout::FIELD, c);
    let item = Rect::new(field.x + 1, field.y + 1, field.w - 2 - 16, field.h - 2);
    let name = page.chosen().map_or("(None)", |id| screensaver::info(id).name);
    let focused = focus == Part::SaverList && page.drop.is_none();
    let ink = if focused {
        fb.fill(item, c.menu_highlight);
        c.menu_highlight_text
    } else {
        c.text
    };
    font.draw(fb, item.x + 2, item.y + 1, name, ink);
    if focused && keys {
        crate::display::form::combo_focus(fb, theme, item);
    }
    dialog::drop_down(fb, Rect::new(field.right() - 16, field.y, 16, field.h), c, held(Part::SaverList));

    let button = |fb: &mut Framebuffer, part: Part, r: Rect, label: &str| {
        let focused = focus == part && keys;
        dialog::push_button(fb, theme, font, r, label, false, held(part), focused, enabled(page, part), keys);
    };
    button(fb, Part::SaverSettings, layout::SETTINGS, "S&ettings...");
    button(fb, Part::SaverPreview, layout::PREVIEW, "&Preview");

    // The description, wrapped to the field's width; "(None)" says what it means.
    let description = page.chosen().map_or("No screen saver.", |id| screensaver::info(id).description);
    let mut y = layout::DESCRIPTION.y;
    for line in dialog::wrap(font, description, layout::DESCRIPTION.w).into_iter().take(2) {
        font.draw(fb, layout::DESCRIPTION.x, y, &line, c.text);
        y += font.height;
    }

    // The wait: label, number, up-down, unit. Grayed at "(None)".
    let wait_on = enabled(page, Part::SaverWait);
    let label = |fb: &mut Framebuffer, at: (i32, i32), text: &str, on: bool| {
        if on {
            font.draw_label(fb, at, text, i32::MAX, c.text, keys);
        } else {
            dialog::grayed_label(fb, font, c, at, text, keys);
        }
    };
    label(fb, layout::WAIT_LABEL, "&Wait:", wait_on);
    let wait = dialog::well(fb, layout::WAIT_FIELD, c);
    if !wait_on {
        fb.fill(wait, c.face);
    }
    let wait_ink = if wait_on { c.text } else { c.shadow };
    font.draw(fb, wait.x + 3, wait.y + 1, &page.shown.wait_minutes.to_string(), wait_ink);
    if focus == Part::SaverWait && keys && wait_on {
        dialog::focus_dots(fb, wait.inset(1, 1, 1, 1), (0, 0), c.text);
    }
    for (part, r, up) in [(Part::SaverWaitUp, layout::WAIT_UP, true), (Part::SaverWaitDown, layout::WAIT_DOWN, false)] {
        dialog::push_button(fb, theme, font, r, "", false, held(part), false, wait_on, keys);
        // The little triangle, as the classic up-down drew it.
        let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
        let ink = if wait_on { c.text } else { c.shadow };
        for row in 0..3 {
            let (yy, half) = if up { (cy - 2 + row, row) } else { (cy + 1 - row, row) };
            fb.hline(cx - half, yy, 2 * half + 1, ink);
        }
    }
    label(fb, layout::WAIT_UNIT, "minutes", wait_on);

    // The opt-in: off by default, and the note says what turning it off does.
    let register_on = enabled(page, Part::SaverRegister);
    check_box(fb, c, layout::REGISTER.x, layout::REGISTER.y + 1, page.shown.registered, held(Part::SaverRegister), register_on);
    let words_x = layout::REGISTER.x + 18 + dialog::label_dx(c);
    label(fb, (words_x, layout::REGISTER.y + 1), "&Use as my Windows screen saver", register_on);
    if focus == Part::SaverRegister && keys && register_on {
        let w = font.measure_label("&Use as my Windows screen saver");
        dialog::focus_dots(fb, Rect::new(words_x - 1, layout::REGISTER.y, w + 2, font.height + 2), (0, 0), c.text);
    }
    font.draw(fb, layout::NOTE.0, layout::NOTE.1, "Off by default. Turning it off restores your previous saver.", c.shadow);

    // The open list, over everything.
    if let Some(hover) = page.drop {
        let frame = layout::drop_frame(page.entries.len());
        fb.fill(frame, rgb(0xFFFFFF));
        fb.frame(frame, c.text, c.text);
        for (i, name) in page.names().iter().enumerate() {
            let row = Rect::new(frame.x + 1, frame.y + 1 + i as i32 * layout::ROW, frame.w - 2, layout::ROW);
            let ink = if i == hover {
                fb.fill(row, c.menu_highlight);
                c.menu_highlight_text
            } else {
                c.text
            };
            font.draw(fb, row.x + 2, row.y, name, ink);
            if i == hover {
                crate::display::form::focus_dots(fb, theme, row, (row.x, row.y));
            }
        }
    }
}

/// The saver's own picture for the program file and the window: a little monitor
/// with stars on its screen, drawn here (no Microsoft artwork). `size` is 16 or 32
/// (any size is drawn scaled by whole pixels from the 32).
pub fn program_icon(size: i32) -> Icon {
    let mut fb = Framebuffer::new(32, 32, 0);
    let (face, dark, screen) = (rgb(0xC0C0C0), rgb(0x404040), rgb(0x000000));
    fb.fill(Rect::new(2, 3, 28, 22), face);
    fb.frame(Rect::new(2, 3, 28, 22), rgb(0xFFFFFF), dark);
    fb.fill(Rect::new(5, 6, 22, 16), screen);
    for (x, y, color) in
        [(8, 9, 0xFFFFFF), (14, 14, 0xFFFF80), (21, 8, 0x80C0FF), (24, 17, 0xFFFFFF), (11, 19, 0xFFC080), (18, 12, 0xFFFFFF)]
    {
        fb.set(x, y, rgb(color));
        fb.set(x + 1, y, rgb(color));
    }
    fb.fill(Rect::new(13, 25, 6, 3), face);
    fb.fill(Rect::new(8, 28, 16, 2), face);
    fb.frame(Rect::new(8, 28, 16, 2), rgb(0xFFFFFF), dark);
    let icon = Icon { width: 32, height: 32, pixels: fb.pixels };
    if size == 32 { icon } else { icon.downscaled(size.max(1)) }
}

// ---- the Settings dialog (`/c`) ----

/// The Settings dialog's parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigPart {
    TitleClose,
    /// The saver list (one stop for the keyboard) and a row of it.
    List,
    Row(usize),
    /// A setting's minus and plus, and one of its ten segments.
    Minus(SettingKind),
    Plus(SettingKind),
    Segment(SettingKind, u8),
    /// 3D Text's words.
    Text,
    Ok,
    Cancel,
}

impl ConfigPart {
    pub fn is_push_button(self) -> bool {
        matches!(self, ConfigPart::Ok | ConfigPart::Cancel | ConfigPart::Minus(_) | ConfigPart::Plus(_))
    }
}

/// The Settings dialog's places. The list holds the look's savers (choosing one here
/// also chooses it as the saver, as OK in the classic dialog did for its saver); the
/// preview beside it runs the chosen saver with the settings as they stand.
mod config_layout {
    use crate::fb::Rect;

    pub const WIDTH: i32 = 372;
    pub const LIST_LABEL: (i32, i32) = (12, 34);
    pub const LIST: Rect = Rect::new(12, 50, 156, 118);
    pub const PREVIEW: Rect = Rect::new(180, 50, 180, 118);
    /// The first setting row's top; rows are 30 apart.
    pub const ROWS_Y: i32 = 182;
    pub const ROW_H: i32 = 30;
    pub const LABEL_X: i32 = 12;
    pub const MINUS_X: i32 = 92;
    pub const SEGMENTS_X: i32 = 120;
    pub const SEGMENT_W: i32 = 15;
    pub const PLUS_X: i32 = SEGMENTS_X + 10 * SEGMENT_W + 4;
    pub const VALUE_X: i32 = PLUS_X + 28;
    pub const TEXT_FIELD: Rect = Rect::new(92, 0, 268, 21);
}

/// The Settings dialog for one saver, in one look: the saver list, a live preview,
/// and the settings the saver understands (`SaverInfo::settings`). OK hands the host
/// the saver and its settings (`take`); Cancel hands nothing.
pub struct SaverConfig {
    pub era: Era,
    pub saver_era: SaverEra,
    entries: Vec<SaverId>,
    sel: usize,
    list: List,
    /// Every saver's settings as the dialog has them (the host's file, edited here;
    /// only the chosen saver's are handed back, the rest stay as they were).
    settings: SaverSettings,
    config: Config,
    text: Edit,
    preview: Saver,
    pub focus: ConfigPart,
    pub pressed: Option<ConfigPart>,
    pub show_keys: bool,
    caret_on: bool,
    parts: Vec<(ConfigPart, Rect)>,
}

impl SaverConfig {
    /// Opens on `chosen` (the page's selection, or the file's), or the look's first
    /// saver when none is chosen yet.
    pub fn new(era: Era, saver_era: SaverEra, settings: SaverSettings, chosen: Option<SaverId>) -> SaverConfig {
        let entries: Vec<SaverId> = screensaver::for_era(saver_era).into_iter().map(|info| info.id).collect();
        let sel = chosen.and_then(|id| entries.iter().position(|&e| e == id)).unwrap_or(0);
        let list = List { rect: config_layout::LIST, row_h: 13, rows: entries.len(), sel, top: 0 };
        let id = entries[sel];
        let config = settings.config(id);
        let text = Edit::new(&config.text).with_rule(Some(64), crate::edit::Allow::Any);
        let preview = Saver::new(id, FIRST_SEED, config.clone());
        let mut form = SaverConfig {
            era,
            saver_era,
            entries,
            sel,
            list,
            settings,
            config,
            text,
            preview,
            focus: ConfigPart::List,
            pressed: None,
            show_keys: false,
            caret_on: true,
            parts: Vec::new(),
        };
        form.list.show_sel();
        form.relayout();
        form
    }

    /// The saver the dialog is configuring.
    pub fn saver(&self) -> SaverId {
        self.entries[self.sel]
    }

    /// The settings as they stand (the text field's words included).
    pub fn config(&self) -> Config {
        let mut config = self.config.clone();
        config.text = self.text.text.clone();
        config.sanitized()
    }

    /// OK: the saver and its settings, for the host to save (and to make the chosen
    /// saver, as the classic dialog's OK did).
    pub fn take(&self) -> (SaverId, Config) {
        (self.saver(), self.config())
    }

    /// The preview's next frame (the host's timer).
    pub fn step(&mut self, dt: f32) {
        self.preview.step(dt);
    }

    fn restart_preview(&mut self) {
        self.preview = Saver::new(self.saver(), FIRST_SEED, self.config());
    }

    fn choose(&mut self, i: usize) {
        if i >= self.entries.len() || i == self.sel {
            return;
        }
        // The saver left behind keeps the settings as they stood.
        let (left, config) = (self.saver(), self.config());
        self.settings.set_config(left, config);
        self.sel = i;
        self.list.sel = i;
        self.list.show_sel();
        self.config = self.settings.config(self.saver());
        self.text = Edit::new(&self.config.text).with_rule(Some(64), crate::edit::Allow::Any);
        self.restart_preview();
        self.relayout();
    }

    fn set_value(&mut self, kind: SettingKind, value: u8) {
        let value = value.clamp(1, 10);
        let slot = match kind {
            SettingKind::Speed => &mut self.config.speed,
            SettingKind::Density => &mut self.config.density,
            SettingKind::Text => return,
        };
        if *slot != value {
            *slot = value;
            self.restart_preview();
        }
    }

    fn value(&self, kind: SettingKind) -> u8 {
        match kind {
            SettingKind::Speed => self.config.speed,
            SettingKind::Density => self.config.density,
            SettingKind::Text => 0,
        }
    }

    fn size(&self) -> (i32, i32) {
        let rows = screensaver::info(self.saver()).settings.len() as i32;
        (config_layout::WIDTH, config_layout::ROWS_Y + rows * config_layout::ROW_H + 44)
    }

    fn relayout(&mut self) {
        let (w, h) = self.size();
        let mut parts = Vec::new();
        let (_, close) = dialog::title_button_rects(w);
        parts.push((ConfigPart::TitleClose, close));
        parts.extend(self.list.shown_rows().into_iter().map(|(i, r)| (ConfigPart::Row(i), r)));
        parts.push((ConfigPart::List, config_layout::LIST));
        for (row, spec) in screensaver::info(self.saver()).settings.iter().enumerate() {
            let y = config_layout::ROWS_Y + row as i32 * config_layout::ROW_H;
            match spec.kind {
                SettingKind::Text => {
                    let r = Rect::new(config_layout::TEXT_FIELD.x, y, config_layout::TEXT_FIELD.w, config_layout::TEXT_FIELD.h);
                    parts.push((ConfigPart::Text, r));
                }
                kind => {
                    parts.push((ConfigPart::Minus(kind), Rect::new(config_layout::MINUS_X, y, 24, 21)));
                    for segment in 1..=10u8 {
                        let x = config_layout::SEGMENTS_X + (segment as i32 - 1) * config_layout::SEGMENT_W;
                        parts.push((ConfigPart::Segment(kind, segment), Rect::new(x, y + 2, config_layout::SEGMENT_W, 17)));
                    }
                    parts.push((ConfigPart::Plus(kind), Rect::new(config_layout::PLUS_X, y, 24, 21)));
                }
            }
        }
        parts.push((ConfigPart::Ok, Rect::new(w - 168, h - 34, 75, 23)));
        parts.push((ConfigPart::Cancel, Rect::new(w - 87, h - 34, 75, 23)));
        self.parts = parts;
    }

    fn tab_stops(&self) -> Vec<ConfigPart> {
        let mut stops = vec![ConfigPart::List];
        for spec in screensaver::info(self.saver()).settings {
            match spec.kind {
                SettingKind::Text => stops.push(ConfigPart::Text),
                kind => stops.push(ConfigPart::Segment(kind, self.value(kind))),
            }
        }
        stops.extend([ConfigPart::Ok, ConfigPart::Cancel]);
        stops
    }

    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let c = &theme.colors;
        let font = fonts.regular;
        let keys = self.show_keys;
        let rect = |part: ConfigPart| self.parts.iter().find(|(p, _)| *p == part).map(|&(_, r)| r);
        let held = |part: ConfigPart| self.pressed == Some(part);
        let title = format!("{} Settings", screensaver::info(self.saver()).name);
        let buttons = TitleButtons { help: None, close: rect(ConfigPart::TitleClose).map(|r| (r, held(ConfigPart::TitleClose))) };
        dialog::window_frame(fb, theme, fonts, self.era, &title, &buttons);

        font.draw_label(fb, config_layout::LIST_LABEL, "&Screen saver:", i32::MAX, c.text, keys);
        let names: Vec<String> = self.entries.iter().map(|&id| screensaver::info(id).name.to_string()).collect();
        paint_box(fb, theme, font, &self.list, &names, self.focus == ConfigPart::List && keys, None, true);

        // The live preview in a sunken frame.
        let frame = dialog::well(fb, config_layout::PREVIEW, c);
        let mut picture = Framebuffer::new(frame.w, frame.h, rgb(0x000000));
        self.preview.paint(&mut picture, Some(theme));
        fb.blit(&picture, frame.x, frame.y);

        for (row, spec) in screensaver::info(self.saver()).settings.iter().enumerate() {
            let y = config_layout::ROWS_Y + row as i32 * config_layout::ROW_H;
            font.draw_label(fb, (config_layout::LABEL_X, y + 4), &format!("&{}:", spec.label), i32::MAX, c.text, keys);
            match spec.kind {
                SettingKind::Text => {
                    let r = Rect::new(config_layout::TEXT_FIELD.x, y, config_layout::TEXT_FIELD.w, config_layout::TEXT_FIELD.h);
                    let field = dialog::well(fb, r, c);
                    crate::edit::paint_line(
                        fb,
                        font,
                        &self.text,
                        field.x + 3,
                        field.y + 3,
                        field.w - 6,
                        self.focus == ConfigPart::Text,
                        self.caret_on,
                        c,
                    );
                }
                kind => {
                    for (part, label) in [(ConfigPart::Minus(kind), "-"), (ConfigPart::Plus(kind), "+")] {
                        if let Some(r) = rect(part) {
                            dialog::push_button(fb, theme, font, r, label, false, held(part), self.focus == part && keys, true, keys);
                        }
                    }
                    let value = self.value(kind);
                    for segment in 1..=10u8 {
                        let x = config_layout::SEGMENTS_X + (segment as i32 - 1) * config_layout::SEGMENT_W;
                        let r = Rect::new(x, y + 2, config_layout::SEGMENT_W - 2, 17);
                        let on = segment <= value;
                        fb.fill(r, if on { c.menu_highlight } else { rgb(0xFFFFFF) });
                        fb.frame(r, c.shadow, c.highlight);
                        if self.focus == ConfigPart::Segment(kind, value) && segment == value && keys {
                            dialog::focus_dots(fb, r.inset(-1, -1, -1, -1), (0, 0), c.text);
                        }
                    }
                    font.draw(fb, config_layout::VALUE_X, y + 4, &value.to_string(), c.text);
                }
            }
        }

        for (part, label) in [(ConfigPart::Ok, "OK"), (ConfigPart::Cancel, "Cancel")] {
            if let Some(r) = rect(part) {
                let framed = if self.focus.is_push_button() { self.focus } else { ConfigPart::Ok };
                dialog::push_button(fb, theme, font, r, label, framed == part, held(part), self.focus == part && keys, true, keys);
            }
        }
    }
}

impl kit::Form for SaverConfig {
    type Part = ConfigPart;

    fn title(&self) -> &str {
        // The painted title names the saver; the window's own title is the dialog's.
        "Screen Saver Settings"
    }
    fn size(&self) -> (i32, i32) {
        SaverConfig::size(self)
    }
    fn layout(&mut self, _fonts: &Fonts) {
        self.relayout();
    }
    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        SaverConfig::paint(self, fb, theme, fonts);
    }
    fn hit(&self, x: i32, y: i32) -> Option<ConfigPart> {
        self.parts.iter().find(|(_, r)| r.contains(x, y)).map(|&(p, _)| p)
    }
    fn rect(&self, part: ConfigPart) -> Option<Rect> {
        // A segment part answers with its row's whole strip, so the focus rectangle
        // and the host's geometry stay with the control.
        if let ConfigPart::Segment(kind, _) = part {
            let row = screensaver::info(self.saver()).settings.iter().position(|s| s.kind == kind)?;
            let y = config_layout::ROWS_Y + row as i32 * config_layout::ROW_H;
            return Some(Rect::new(config_layout::SEGMENTS_X, y + 2, 10 * config_layout::SEGMENT_W, 17));
        }
        self.parts.iter().find(|(p, _)| *p == part).map(|&(_, r)| r)
    }
    fn enabled(&self, _part: ConfigPart) -> bool {
        true
    }
    fn focus(&self) -> ConfigPart {
        self.focus
    }
    fn set_focus(&mut self, part: ConfigPart) {
        self.focus = part;
    }
    fn tab_stops(&self) -> Vec<ConfigPart> {
        SaverConfig::tab_stops(self)
    }
    fn set_pressed(&mut self, part: Option<ConfigPart>) {
        self.pressed = part;
    }
    fn show_keys(&mut self) {
        self.show_keys = true;
    }
    fn enter(&self) -> ConfigPart {
        if self.focus.is_push_button() { self.focus } else { ConfigPart::Ok }
    }
    fn escape(&self) -> ConfigPart {
        ConfigPart::Cancel
    }

    fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<ConfigPart>>> {
        match self.focus {
            ConfigPart::List => {
                let delta = match key {
                    Key::Up | Key::Left => -1,
                    Key::Down | Key::Right => 1,
                    Key::Home => -10_000,
                    Key::End => 10_000,
                    _ => return None,
                };
                let to = (self.sel as i32 + delta).clamp(0, self.entries.len() as i32 - 1) as usize;
                self.choose(to);
                Some(Vec::new())
            }
            ConfigPart::Segment(kind, _) => {
                let value = self.value(kind) as i32;
                let to = match key {
                    Key::Left | Key::Down => value - 1,
                    Key::Right | Key::Up => value + 1,
                    Key::Home => 1,
                    Key::End => 10,
                    _ => return None,
                };
                self.set_value(kind, to.clamp(1, 10) as u8);
                self.focus = ConfigPart::Segment(kind, self.value(kind));
                Some(Vec::new())
            }
            ConfigPart::Text => {
                let mut copied = None;
                let done = kit::field_key(&mut self.text, key, mods, &mut copied)?;
                if done.changed {
                    self.config.text = self.text.text.clone();
                    self.restart_preview();
                }
                Some(done.effects)
            }
            _ => None,
        }
    }

    fn typed(&mut self, ch: char) -> Vec<Effect<ConfigPart>> {
        if self.focus == ConfigPart::Text {
            if self.text.type_char(ch) {
                self.config.text = self.text.text.clone();
                self.restart_preview();
            }
            return Vec::new();
        }
        if self.focus == ConfigPart::List && ch.is_alphanumeric() {
            let names: Vec<String> = self.entries.iter().map(|&id| screensaver::info(id).name.to_string()).collect();
            if let Some(i) = self.list.find(&names, ch) {
                self.choose(i);
            }
            return Vec::new();
        }
        self.access(ch)
    }

    fn access(&mut self, ch: char) -> Vec<Effect<ConfigPart>> {
        let ch = ch.to_ascii_lowercase();
        if ch == 's' {
            self.focus = ConfigPart::List;
            return Vec::new();
        }
        for spec in screensaver::info(self.saver()).settings {
            if spec.label.chars().next().is_some_and(|first| first.eq_ignore_ascii_case(&ch)) {
                self.focus = match spec.kind {
                    SettingKind::Text => ConfigPart::Text,
                    kind => ConfigPart::Segment(kind, self.value(kind)),
                };
                return Vec::new();
            }
        }
        Vec::new()
    }

    fn space(&mut self) -> Vec<Effect<ConfigPart>> {
        match self.focus {
            part @ (ConfigPart::Minus(kind) | ConfigPart::Plus(kind)) => {
                let delta = if matches!(part, ConfigPart::Plus(_)) { 1 } else { -1 };
                self.set_value(kind, (self.value(kind) as i32 + delta).clamp(1, 10) as u8);
                Vec::new()
            }
            part if part.is_push_button() => kit::activate(self, part),
            _ => Vec::new(),
        }
    }

    fn press(&mut self, part: Option<ConfigPart>, _x: i32, _y: i32) -> Press<ConfigPart> {
        match part {
            Some(ConfigPart::Row(i)) => {
                self.focus = ConfigPart::List;
                self.choose(i);
                Press::Done
            }
            Some(ConfigPart::List) => {
                self.focus = ConfigPart::List;
                Press::Done
            }
            Some(ConfigPart::Segment(kind, segment)) => {
                self.focus = ConfigPart::Segment(kind, segment);
                self.set_value(kind, segment);
                Press::Done
            }
            Some(part) => {
                if part != ConfigPart::TitleClose {
                    self.focus = part;
                }
                Press::Hold(part)
            }
            None => Press::Nothing,
        }
    }

    fn release(&mut self, part: ConfigPart) -> Vec<Effect<ConfigPart>> {
        match part {
            ConfigPart::Minus(kind) => {
                self.set_value(kind, self.value(kind).saturating_sub(1).max(1));
                Vec::new()
            }
            ConfigPart::Plus(kind) => {
                self.set_value(kind, (self.value(kind) + 1).min(10));
                Vec::new()
            }
            ConfigPart::Ok | ConfigPart::Cancel | ConfigPart::TitleClose => vec![Effect::Activate(part)],
            _ => Vec::new(),
        }
    }

    fn wheel(&mut self, notches: i32) {
        if self.focus == ConfigPart::List {
            let to = (self.sel as i32 - notches).clamp(0, self.entries.len() as i32 - 1) as usize;
            self.choose(to);
        }
    }

    fn has_caret(&self) -> bool {
        self.focus == ConfigPart::Text
    }
    fn blink(&mut self, on: bool) {
        self.caret_on = on;
    }
    fn paste(&mut self, text: &str) {
        if self.focus == ConfigPart::Text {
            for ch in text.chars().filter(|c| !c.is_control()) {
                self.text.type_char(ch);
            }
            self.config.text = self.text.text.clone();
            self.restart_preview();
        }
    }
    fn take_copy(&mut self) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_classic_arguments_read_as_windows_passes_them() {
        let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(parse_args(&args(&[])), Mode::Configure(None), "a double-click configures");
        assert_eq!(parse_args(&args(&["/s"])), Mode::Run(None));
        assert_eq!(parse_args(&args(&["/S"])), Mode::Run(None));
        assert_eq!(parse_args(&args(&["-s"])), Mode::Run(None));
        assert_eq!(parse_args(&args(&["/c"])), Mode::Configure(None));
        assert_eq!(parse_args(&args(&["/c:1234"])), Mode::Configure(None));
        assert_eq!(parse_args(&args(&["/a", "1234"])), Mode::Configure(None), "no password is ever asked");
        assert_eq!(parse_args(&args(&["/p", "1234"])), Mode::Preview { parent: 1234, saver: None });
        assert_eq!(parse_args(&args(&["/p:1234"])), Mode::Preview { parent: 1234, saver: None });
        // Our extension: the saver named, for the page's preview and Settings.
        assert_eq!(parse_args(&args(&["/p", "1234", "mystify"])), Mode::Preview { parent: 1234, saver: Some(SaverId::Mystify) });
        assert_eq!(parse_args(&args(&["/c", "3d-pipes"])), Mode::Configure(Some(SaverId::Pipes)));
        assert_eq!(parse_args(&args(&["/s", "aurora"])), Mode::Run(Some(SaverId::Aurora)));
        assert_eq!(parse_args(&args(&["/x", "nonsense"])), Mode::Configure(None));
    }

    #[test]
    fn the_settings_file_round_trips_and_tolerates_edits() {
        let mut settings = SaverSettings::default();
        assert_eq!(settings.chosen, None);
        assert!(!settings.registered, "registration is off by default");
        settings.chosen = Some(SaverId::Mystify);
        settings.wait_minutes = 15;
        settings.registered = true;
        settings.seed = 42;
        settings.previous = Some(Previous {
            exe: Some("C:\\Windows\\System32\\Mystify.scr".into()),
            active: Some("1".into()),
            timeout: Some("600".into()),
        });
        settings.set_config(SaverId::Mystify, Config { speed: 8, density: 3, text: String::new() });
        settings.set_config(SaverId::Text3d, Config { speed: 5, density: 5, text: "Frutivia".into() });
        let read = SaverSettings::parse(&settings.to_text());
        assert_eq!(read, settings);

        // Hand edits: unknown lines and savers ignored, numbers clamped.
        let edited = SaverSettings::parse(
            "saver = no-such\nwait minutes = 5000\nregistered = yes\nseed = 0\n[starfield]\nspeed = 99\ndensity = -2\nbogus = 1\n",
        );
        assert_eq!(edited.chosen, None);
        assert!(!edited.registered, "no saver chosen: no registration");
        assert_eq!(edited.wait_minutes, 999);
        assert_eq!(edited.seed, FIRST_SEED);
        assert_eq!(edited.config(SaverId::Starfield).speed, 10);
        assert_eq!(edited.config(SaverId::Starfield).density, 1);
        assert_eq!(SaverSettings::parse(""), SaverSettings::default());
    }

    #[test]
    fn seeds_advance_and_never_stick_at_zero() {
        assert_ne!(next_seed(FIRST_SEED), FIRST_SEED);
        assert_ne!(next_seed(0), 0);
        assert_eq!(next_seed(7), next_seed(7), "deterministic");
    }

    const OURS: &str = "C:\\Bevel Frutivia\\programs\\screensaver.exe";

    fn registry(exe: Option<&str>, active: Option<&str>, timeout: Option<&str>) -> RegistryState {
        RegistryState {
            exe: exe.map(str::to_string),
            active: active.map(str::to_string),
            timeout: timeout.map(str::to_string),
        }
    }

    #[test]
    fn registering_over_another_saver_asks_first_and_saves_it_for_the_undo() {
        let current = registry(Some("C:\\Windows\\System32\\Bubbles.scr"), Some("1"), Some("600"));
        let plan = plan_registration(true, Some(SaverId::Bubbles), 10, OURS, &current, None);
        assert!(plan.needs_confirmation);
        assert!(plan.registered);
        assert_eq!(
            plan.actions,
            vec![RegAction::SetExe(OURS.into()), RegAction::SetActive(true), RegAction::SetTimeoutSecs(600)]
        );
        assert_eq!(plan.previous.as_ref().unwrap().exe.as_deref(), Some("C:\\Windows\\System32\\Bubbles.scr"));

        // The undo puts back exactly what was there.
        let now_ours = registry(Some(OURS), Some("1"), Some("600"));
        let undo = plan_registration(false, Some(SaverId::Bubbles), 10, OURS, &now_ours, plan.previous.as_ref());
        assert!(!undo.needs_confirmation && !undo.registered && undo.previous.is_none());
        assert_eq!(
            undo.actions,
            vec![
                RegAction::SetExe("C:\\Windows\\System32\\Bubbles.scr".into()),
                RegAction::SetActive(true),
                RegAction::SetTimeoutSecs(600),
            ]
        );
    }

    #[test]
    fn registering_with_nothing_there_undoes_to_nothing_there() {
        let plan = plan_registration(true, Some(SaverId::Mystify), 5, OURS, &registry(None, None, None), None);
        assert!(plan.needs_confirmation, "even over nothing, the person confirms");
        let undo = plan_registration(false, Some(SaverId::Mystify), 5, OURS, &registry(Some(OURS), Some("1"), Some("300")), plan.previous.as_ref());
        assert_eq!(undo.actions, vec![RegAction::DeleteExe, RegAction::DeleteActive, RegAction::DeleteTimeout]);
    }

    #[test]
    fn changing_the_wait_while_registered_keeps_the_first_saved_values() {
        let saved = Previous { exe: Some("C:\\old.scr".into()), active: Some("0".into()), timeout: Some("120".into()) };
        let current = registry(Some(OURS), Some("1"), Some("600"));
        let plan = plan_registration(true, Some(SaverId::Pipes), 20, OURS, &current, Some(&saved));
        assert!(!plan.needs_confirmation, "already ours: no second confirmation");
        assert_eq!(plan.previous.as_ref(), Some(&saved));
        assert!(plan.actions.contains(&RegAction::SetTimeoutSecs(1200)));
    }

    #[test]
    fn turning_off_never_touches_a_saver_that_is_not_ours() {
        // The person picked another saver in Windows' own settings meanwhile.
        let current = registry(Some("C:\\Windows\\System32\\Ribbons.scr"), Some("1"), Some("900"));
        let saved = Previous { exe: Some("C:\\old.scr".into()), active: None, timeout: None };
        let plan = plan_registration(false, Some(SaverId::Ribbons), 10, OURS, &current, Some(&saved));
        assert!(plan.actions.is_empty(), "their choice wins");
        assert!(!plan.registered);
    }

    #[test]
    fn registration_without_a_saver_or_a_path_changes_nothing() {
        let current = registry(Some("C:\\old.scr"), Some("1"), Some("60"));
        for (chosen, path) in [(None, OURS), (Some(SaverId::Mystify), "")] {
            let plan = plan_registration(true, chosen, 10, path, &current, None);
            assert!(plan.actions.is_empty() && !plan.registered && !plan.needs_confirmation);
        }
    }

    #[test]
    fn our_path_is_recognized_quoted_or_not_in_any_case() {
        assert!(is_ours(Some(OURS), OURS));
        assert!(is_ours(Some(&format!("\"{OURS}\"")), OURS));
        assert!(is_ours(Some(&OURS.to_lowercase()), OURS));
        assert!(!is_ours(Some("C:\\Windows\\System32\\Mystify.scr"), OURS));
        assert!(!is_ours(None, OURS));
        assert!(!is_ours(Some(OURS), ""));
    }

    #[test]
    fn the_page_lists_the_looks_savers_with_none_first() {
        let page = SaverPage::new(SaverEra::Win95, SaverChoice::default());
        assert_eq!(
            page.names(),
            ["(None)", "Starfield Simulation", "Flying Windows", "3D Maze", "Mystify", "3D Pipes"]
        );
        let page = SaverPage::new(SaverEra::Win7, SaverChoice::default());
        assert_eq!(page.names(), ["(None)", "Mystify", "Ribbons", "Bubbles", "Photos"]);
        assert!(!enabled(&page, Part::SaverSettings), "grayed at (None)");
        assert!(!enabled(&page, Part::SaverRegister));
    }

    #[test]
    fn the_page_tracks_changes_until_apply() {
        let mut page = SaverPage::new(SaverEra::Win98, SaverChoice::default());
        assert!(!page.changed());
        assert!(!page.toggle_registered(), "no saver: the opt-in does nothing");
        page.choose_row(4); // Mystify in 98's list
        assert_eq!(page.chosen(), Some(SaverId::Mystify));
        assert!(page.changed());
        assert!(enabled(&page, Part::SaverPreview));
        page.set_wait(0);
        assert_eq!(page.shown.wait_minutes, 1, "clamped");
        page.type_wait_digit(5);
        assert_eq!(page.shown.wait_minutes, 15);
        page.toggle_registered();
        assert!(page.registration_changed());
        let applied = page.apply();
        assert_eq!(applied, SaverChoice { chosen: Some(SaverId::Mystify), wait_minutes: 15, registered: true });
        assert!(!page.changed() && !page.registration_changed());
        // Back to (None): registration goes with it.
        page.choose_row(0);
        assert!(!page.shown.registered);
        assert!(page.registration_changed());
    }

    #[test]
    fn a_saver_the_look_does_not_offer_shows_as_none_on_its_page() {
        let choice = SaverChoice { chosen: Some(SaverId::Aurora), wait_minutes: 10, registered: true };
        let page = SaverPage::new(SaverEra::Win95, choice);
        assert_eq!(page.chosen(), None);
        assert!(!page.shown.registered);
        assert!(!page.changed(), "the page opens settled");
    }

    #[test]
    fn the_settings_dialog_edits_and_hands_back_the_chosen_saver() {
        use crate::kit::Form;
        let mut settings = SaverSettings::default();
        settings.set_config(SaverId::Text3d, Config { speed: 5, density: 5, text: "Ola".into() });
        let mut form = SaverConfig::new(Era::Win2000, SaverEra::Win2000, settings, Some(SaverId::Text3d));
        assert_eq!(form.saver(), SaverId::Text3d);
        // Speed by segment press, text by typing.
        assert_eq!(form.press(Some(ConfigPart::Segment(SettingKind::Speed, 8)), 0, 0), Press::Done);
        form.set_focus(ConfigPart::Text);
        for ch in "!" .chars() {
            form.typed(ch);
        }
        let (id, config) = form.take();
        assert_eq!(id, SaverId::Text3d);
        assert_eq!((config.speed, config.text.as_str()), (8, "Ola!"));
        // Choosing another saver in the list configures that one instead.
        let mystify = form.entries.iter().position(|&e| e == SaverId::Mystify).unwrap();
        form.press(Some(ConfigPart::Row(mystify)), 0, 0);
        assert_eq!(form.saver(), SaverId::Mystify);
        form.step(0.05);
        assert!(form.preview.frames() > 0, "the preview runs");
    }
}

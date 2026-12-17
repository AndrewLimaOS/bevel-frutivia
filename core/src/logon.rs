//! Logon, welcome and lock screens in each look's dress (lot 4, front B, 2026-12-16):
//! the screens each era's Windows showed before and after signing in, as a testable
//! model with no platform types — who is listed, which state the screen is in, where
//! everything stands, what a click or a key means, and the painting in the
//! framebuffer. The platform layers (`platform/win/src/logon.rs`, the Linux greeter
//! themes in `platform/linux/packaging/greeter/`) feed it the real users and carry
//! out its outcomes.
//!
//! The rule that shapes everything here: **this program never collects a password.**
//! Replacing the real sign-in screen would take a credential provider registered
//! with the system — a system modification, which Bevel Frutivia's generic flavors
//! do not make (see `docs/logon-screens.md`). So these screens stand only where no
//! authentication is needed:
//!
//! - a **welcome** screen after the system's own logon (or unlock) has already
//!   happened — it asks nothing and goes away on a click, a key, or its timer;
//! - our own **lock curtain** when the person locks from our bar or menu — a click
//!   or a key takes it away again, with no password of ours, and a clearly labelled
//!   button hands over to the system's real lock (`LockWorkStation` on Windows,
//!   `loginctl lock-session` on Linux) whenever a password must actually be asked;
//! - a **choose-user** screen whose other users hand over to the system's sign-in
//!   (the host locks the session; Windows or the display manager asks the password
//!   and does the switching, exactly as its own Switch User ends there).
//!
//! What each look showed, and what is drawn here (all by code from proportions;
//! never a Microsoft asset, never a generic AI-made picture — the user's own era
//! asset pack may supply the background picture and the sounds named below, hash
//! verified by the loader, `era_assets`):
//!
//! - Windows 95/98: the teal desktop with the network/password dialog centred
//!   ("Enter Network Password" / "Enter Windows Password"), user list, OK/Cancel.
//!   The password field is drawn **disabled and empty, and takes no typing**: it is
//!   there because the dialog had one, and the caption under it says the password
//!   is asked by the system itself, never here. (95/98 had no real lock; Cancel
//!   entering the desktop is theirs, kept.)
//! - Windows 2000: the blue desktop, the "Log On to Windows" dialog, and the
//!   "Press Ctrl+Alt+Del to log on" prompt (`State::SecureAttention`). Ctrl+Alt+Del
//!   is the system's secure attention sequence and cannot (and must not) be taken
//!   by a program; answering the prompt here hands over to the system's lock, so
//!   the real Ctrl+Alt+Del screen is what asks.
//! - Windows XP: the blue Welcome screen — dark bands top and bottom, "welcome"
//!   on the left, the user tiles (picture, name, detail) on the right of the
//!   divider, "Turn off computer" at the bottom left.
//! - Windows Vista/7: the glass logon — centred user picture in a glass frame,
//!   name under it, Switch User / Ease of Access / power at the bottom right,
//!   the look's name at the bottom. Vista's backdrop is a dark aurora gradient and
//!   7's a brighter blue with light rays, both drawn by code as the neutral
//!   fallback: the Vista/7 ISOs are temporarily missing from the owner's media
//!   (2026-12-16, `era_assets`), so nothing of theirs is measured or invented
//!   beyond the layout everyone remembers; the pack's `logon/background` picture
//!   replaces the backdrop where the person extracted one.
//!
//! Sizes and colours are PROVISIONAL (from the proportions in published
//! screenshots, not measured on a VM yet), in the tables below so a measurement
//! pass corrects them in one place, as `alt_tab` does.

use crate::era_assets::PackEra;
use crate::fb::{Framebuffer, Icon, Rect};
use crate::text::Fonts;
use crate::theme::{BarStyle, Colors, Era, Theme, rgb};

/// The pack picture that replaces the drawn backdrop (the era's logon background
/// as extracted from the person's own media; without it the neutral code-drawn
/// backdrop stands).
pub const BACKGROUND_PICTURE: &str = "logon/background";
/// The pack sound played as the welcome screen shows (the era's logon sound;
/// absent: silence, never a default beep).
pub const WELCOME_SOUND: &str = "logon/welcome";
/// The pack sound played as our lock curtain goes up (the era's logoff/lock sound
/// where the pack has one; absent: silence).
pub const LOCK_SOUND: &str = "logon/lock";
/// The pack sound played as the logging-off screen shows.
pub const LOGOFF_SOUND: &str = "logon/logoff";
/// The pack's branding picture (Vista/7 basebrd, XP logonui logo), lot 11.
pub const BRANDING_PICTURE: &str = "logon/branding";
/// XP's product logo from logonui (lot 11).
pub const LOGO_PICTURE: &str = "logon/logo";
/// The era's picture frame bitmap (XP logonui 113, Vista/7 authui), lot 11.
pub const FRAME_PICTURE: &str = "logon/picture-frame";
/// The era's default account picture from the medium (lot 11).
pub const DEFAULT_PICTURE: &str = "logon/default-picture";

/// How long the welcome screen stands before it goes away by itself.
pub const WELCOME_MS: u64 = 2_600;
/// How long the logging-off screen stands before the host really logs off.
pub const LOGGING_OFF_MS: u64 = 1_200;
/// How long "please wait" stands before giving the choice back (the system's
/// sign-in should have taken the screen long before; if it never came, the person
/// is not trapped behind our curtain).
pub const WAITING_MS: u64 = 30_000;

/// Which look's logon screen to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// Windows 95, 98 or 2000 (the era's own colours and dialog tell them apart).
    Classic(Era),
    Xp,
    Vista,
    Seven,
}

impl Look {
    /// The logon screen of a look, or `None` where there is none (Windows 3.1 had
    /// no logon screen; the bar shows nothing then).
    pub fn of(era: Era, style: BarStyle) -> Option<Look> {
        match style {
            BarStyle::Classic => Some(Look::Classic(era)),
            BarStyle::Xp => Some(Look::Xp),
            BarStyle::Vista => Some(Look::Vista),
            BarStyle::Seven => Some(Look::Seven),
            BarStyle::Win31 => None,
        }
    }

    /// The era whose asset pack this look draws its background and sounds from.
    pub fn pack_era(self) -> PackEra {
        match self {
            Look::Classic(Era::Win95) => PackEra::Win95,
            Look::Classic(Era::Win98) => PackEra::Win98,
            Look::Classic(Era::Win2000) => PackEra::Win2000,
            Look::Xp => PackEra::Xp,
            Look::Vista => PackEra::Vista,
            Look::Seven => PackEra::Seven,
        }
    }

    pub fn is_classic(self) -> bool {
        matches!(self, Look::Classic(_))
    }

    /// The name at the bottom of the Vista/7 screen (and in logs).
    pub fn title(self) -> &'static str {
        match self {
            Look::Classic(era) => era.title(),
            Look::Xp => "Windows XP",
            Look::Vista => "Windows Vista",
            Look::Seven => "Windows 7",
        }
    }
}

/// One real account as the platform layer names it. The picture is not here: it
/// rides in `Shown`, as the switcher's icons do, so the model stays cheap to copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct User {
    /// The account's name as the system gives it (display name where the platform
    /// has one, else the account name).
    pub name: String,
    /// The small line under the name ("Locked", "2 programs running", the domain),
    /// or empty. The platform layer words it; the core only draws it.
    pub detail: String,
    /// The account signed in to this session.
    pub current: bool,
}

impl User {
    pub fn new(name: impl Into<String>, current: bool) -> User {
        User { name: name.into(), detail: String::new(), current }
    }
}

/// Which screen stands. The user index is into `Screen::users`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// The list of users to choose from (XP's Welcome, Vista/7's tiles, the
    /// classic dialog's list).
    ChooseUser,
    /// A user was chosen and the system's sign-in is being handed to ("Please
    /// wait"); Esc gives the choice back.
    Waiting { user: usize },
    /// Just signed in (or unlocked, or the current user chosen): "welcome".
    /// Goes away on a click, a key, or `WELCOME_MS`.
    Welcome { user: usize },
    /// Our lock curtain: the session behind it is **not** protected by us; a
    /// click or a key takes the curtain away, and the labelled button hands over
    /// to the system's real lock.
    Locked { user: usize },
    /// Logging off: stands `LOGGING_OFF_MS`, then the host really logs off.
    LoggingOff { user: usize },
    /// Windows 2000's "Press Ctrl+Alt+Del to log on". Answering it hands over to
    /// the system's lock (the real secure-attention screen); Cancel dismisses.
    SecureAttention,
}

impl State {
    /// The user the state is about, where it is about one.
    pub fn user(self) -> Option<usize> {
        match self {
            State::Waiting { user } | State::Welcome { user } | State::Locked { user } | State::LoggingOff { user } => Some(user),
            State::ChooseUser | State::SecureAttention => None,
        }
    }
}

/// A button on the screen. Which ones stand depends on the look and the state
/// (`layout` decides); every one is labelled in the painting, so nothing here is
/// a mystery icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// Turn off / shut down: the host opens its shut-down dialog (never a
    /// one-click power-off).
    Power,
    /// Ease of Access: the host opens the system's own accessibility settings.
    Accessibility,
    /// The small arrow beside Windows 7's power button (power options):
    /// the host opens its shut-down dialog, as Power does.
    PowerMenu,
    /// Show the user list (from the lock curtain).
    SwitchUser,
    /// The system's real lock, where a password is asked by the system itself.
    SystemLock,
    /// Take our lock curtain away (no password of ours is asked).
    Unlock,
    Ok,
    Cancel,
}

impl Button {
    /// The label drawn with the button (XP's power button says its whole name, as
    /// XP's did; the glass looks' small buttons carry theirs beside the icon).
    pub fn label(self, look: Look) -> &'static str {
        match self {
            Button::Power => match look {
                Look::Xp => "Turn off computer",
                _ => "Shut down",
            },
            Button::Accessibility => "Ease of Access",
            Button::PowerMenu => "Shut down options",
            Button::SwitchUser => "Switch User",
            Button::SystemLock => "Lock (system password)",
            Button::Unlock => "Unlock",
            Button::Ok => "OK",
            Button::Cancel => "Cancel",
        }
    }
}

/// What a point on the screen is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    User(usize),
    Button(Button),
    /// The classic dialog's disabled password field: clicking it does nothing,
    /// ever — it takes no typing (see the module note).
    Field,
    Background,
}

/// What the host is to do after an event. The core never touches the system; the
/// host carries these out with documented APIs only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    /// The screen changed its looks (hover, selection, state): paint again.
    Repaint,
    /// Take the screen away; nothing else happens (the welcome is done, our lock
    /// curtain is lifted, the classic dialog was cancelled).
    Dismiss,
    /// Hand over to the system's real lock/sign-in, where the password is asked
    /// by the system (`LockWorkStation`; `loginctl lock-session`).
    SystemLock,
    /// The person chose another account: hand over to the system's sign-in the
    /// same way (`SystemLock`'s route — the system does the switching and asks
    /// the password). The screen stands in `Waiting` meanwhile.
    SwitchTo(usize),
    /// Open the host's shut-down dialog.
    Power,
    /// Open the system's accessibility settings.
    Accessibility,
    /// Really log off now (the logging-off screen has stood its time).
    LogOff,
}

/// A key the screen answers. Everything else is `Other`, which the lock curtain
/// and the welcome screen also answer (any key), and the classic dialog ignores
/// (it takes no typing — there is no password field to type into).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Enter,
    Escape,
    Tab,
    Up,
    Down,
    Left,
    Right,
    Other,
}

/// The screen as a state machine: the look, the real users, the state, and where
/// the pointer and the keyboard choice stand. Times are the host's milliseconds
/// on any clock that only goes forward.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screen {
    pub look: Look,
    pub users: Vec<User>,
    pub state: State,
    /// The keyboard's choice in the user list.
    pub selected: usize,
    /// What the pointer is over, for the hover light.
    pub hover: Option<Hit>,
    /// When the state began (the welcome/logging-off/waiting timers count from it).
    since_ms: u64,
}

impl Screen {
    /// A screen in `state` over `users` (at least the current account; an empty
    /// list is given a nameless current user so no state can point nowhere).
    pub fn new(look: Look, mut users: Vec<User>, state: State, now_ms: u64) -> Screen {
        if users.is_empty() {
            users.push(User::new("", true));
        }
        let current = users.iter().position(|u| u.current).unwrap_or(0);
        let selected = state.user().filter(|&u| u < users.len()).unwrap_or(current);
        Screen { look, users, state, selected, hover: None, since_ms: now_ms }
    }

    /// The current account's index.
    pub fn current(&self) -> usize {
        self.users.iter().position(|u| u.current).unwrap_or(0)
    }

    fn go(&mut self, state: State, now_ms: u64) {
        self.state = state;
        self.since_ms = now_ms;
        self.hover = None;
        if let Some(user) = state.user() {
            self.selected = user.min(self.users.len() - 1);
        }
    }

    /// The system's sign-in never came (the host's lock call failed): back to the
    /// user list, so the person can choose again or dismiss.
    pub fn back_to_choose(&mut self, now_ms: u64) {
        self.go(State::ChooseUser, now_ms);
    }

    /// The pointer moved to a point of the layout: whether the hover light moved
    /// (paint again). Only the user list and the buttons light up.
    pub fn hover_at(&mut self, layout: &Layout, x: i32, y: i32) -> bool {
        let hit = layout.hit(x, y);
        let lit = match hit {
            Hit::User(_) | Hit::Button(_) => Some(hit),
            Hit::Field | Hit::Background => None,
        };
        let changed = lit != self.hover;
        self.hover = lit;
        changed
    }

    /// A click at a point of the layout.
    pub fn click(&mut self, layout: &Layout, x: i32, y: i32, now_ms: u64) -> Action {
        let hit = layout.hit(x, y);
        match self.state {
            State::Welcome { .. } => Action::Dismiss,
            State::LoggingOff { .. } | State::Waiting { .. } => Action::None,
            State::SecureAttention => match hit {
                Hit::Button(Button::Cancel) => Action::Dismiss,
                _ => Action::SystemLock,
            },
            State::Locked { .. } => match hit {
                Hit::Button(Button::Power) | Hit::Button(Button::PowerMenu) => Action::Power,
                Hit::Button(Button::Accessibility) => Action::Accessibility,
                Hit::Button(Button::SystemLock) => Action::SystemLock,
                Hit::Button(Button::SwitchUser) => {
                    self.go(State::ChooseUser, now_ms);
                    Action::Repaint
                }
                // The curtain itself, its user, its Unlock button, OK: away it
                // goes, asking nothing (that is the documented bargain; the
                // system lock above is the one that asks).
                _ => Action::Dismiss,
            },
            State::ChooseUser => match hit {
                Hit::User(user) => self.choose(user, now_ms),
                Hit::Button(Button::Power) | Hit::Button(Button::PowerMenu) => Action::Power,
                Hit::Button(Button::Accessibility) => Action::Accessibility,
                Hit::Button(Button::SystemLock) => Action::SystemLock,
                Hit::Button(Button::Ok) => self.choose(self.selected, now_ms),
                Hit::Button(Button::Cancel) => Action::Dismiss,
                Hit::Button(_) | Hit::Field | Hit::Background => Action::None,
            },
        }
    }

    /// Choosing a user from the list: the current account is welcomed (we are
    /// already signed in as them — nothing to ask), another account is handed to
    /// the system's sign-in, which asks their password and switches.
    fn choose(&mut self, user: usize, now_ms: u64) -> Action {
        let user = user.min(self.users.len() - 1);
        if self.users[user].current {
            self.go(State::Welcome { user }, now_ms);
            Action::Repaint
        } else {
            self.go(State::Waiting { user }, now_ms);
            Action::SwitchTo(user)
        }
    }

    /// A key press.
    pub fn key(&mut self, key: Key, now_ms: u64) -> Action {
        match self.state {
            State::Welcome { .. } => Action::Dismiss,
            State::LoggingOff { .. } => Action::None,
            State::Waiting { .. } => match key {
                Key::Escape => {
                    self.go(State::ChooseUser, now_ms);
                    Action::Repaint
                }
                _ => Action::None,
            },
            State::SecureAttention => match key {
                Key::Escape => Action::Dismiss,
                _ => Action::SystemLock,
            },
            State::Locked { .. } => Action::Dismiss,
            State::ChooseUser => match key {
                Key::Enter => self.choose(self.selected, now_ms),
                Key::Escape => Action::Dismiss,
                Key::Up | Key::Left => self.step(-1),
                Key::Down | Key::Right | Key::Tab => self.step(1),
                // No typing anywhere on this screen: there is no password field
                // of ours to type into, in any look.
                Key::Other => Action::None,
            },
        }
    }

    fn step(&mut self, by: i32) -> Action {
        let n = self.users.len() as i32;
        let next = (self.selected as i32 + by).rem_euclid(n) as usize;
        if next == self.selected {
            Action::None
        } else {
            self.selected = next;
            Action::Repaint
        }
    }

    /// The clock: the welcome and logging-off screens end by themselves, the
    /// waiting screen gives the choice back if the system never took over.
    pub fn tick(&mut self, now_ms: u64) -> Action {
        let stood = now_ms.saturating_sub(self.since_ms);
        match self.state {
            State::Welcome { .. } if stood >= WELCOME_MS => Action::Dismiss,
            State::LoggingOff { .. } if stood >= LOGGING_OFF_MS => Action::LogOff,
            State::Waiting { .. } if stood >= WAITING_MS => {
                self.go(State::ChooseUser, now_ms);
                Action::Repaint
            }
            _ => Action::None,
        }
    }

    /// The spinner's frame (the glass looks' welcome/waiting ring, XP's dots):
    /// a step every 90 ms from the state's start, so the host only repaints.
    pub fn frame(&self, now_ms: u64) -> u64 {
        now_ms.saturating_sub(self.since_ms) / 90
    }
}

/// One user's place on the screen, in the screen's own 1× pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UserCell {
    pub user: usize,
    /// The whole tile/row (the click target).
    pub cell: Rect,
    /// Where the picture goes (empty in the classic list, which had none).
    pub picture: Rect,
    /// Where the name (and detail) go.
    pub name: Rect,
}

/// The screen laid out for a state: where every user and button stands, in the
/// screen's own 1× pixels (the platform layer divides the monitor by the size in
/// force, so the screen grows with the bar, as the switcher's box does).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub look: Look,
    pub state: State,
    /// The whole screen (the rectangle given to `layout`).
    pub window: Rect,
    pub users: Vec<UserCell>,
    pub buttons: Vec<(Button, Rect)>,
    /// The classic dialog, where the look has one.
    pub dialog: Option<Rect>,
    /// The classic dialog's disabled password field, where it stands.
    pub field: Option<Rect>,
    /// Where the heading stands ("welcome", "Please wait", the dialog's text).
    pub heading: Rect,
}

impl Layout {
    /// What is at a point (buttons first, then users, then the field).
    pub fn hit(&self, x: i32, y: i32) -> Hit {
        if let Some(&(button, _)) = self.buttons.iter().find(|(_, r)| r.contains(x, y)) {
            return Hit::Button(button);
        }
        // The field stands inside the single user's cell (glass looks);
        // it wins the hit so clicking it never picks the user.
        if self.field.is_some_and(|r| r.contains(x, y)) {
            return Hit::Field;
        }
        if let Some(cell) = self.users.iter().find(|c| c.cell.contains(x, y)) {
            return Hit::User(cell.user);
        }
        Hit::Background
    }

    pub fn button(&self, button: Button) -> Option<Rect> {
        self.buttons.iter().find(|(b, _)| *b == button).map(|(_, r)| *r)
    }
}

/// Lays the screen out: `count` users in `state`, filling `screen` (1× pixels).
/// A state about one user lays out that user alone (the others are not shown, as
/// the real welcome/locked screens showed one account); `ChooseUser` lays out
/// them all. Counts past what fits are cut to what the screen holds — the host
/// lists the current account first, so it always stands.
pub fn layout(look: Look, state: State, count: usize, screen: Rect) -> Layout {
    let count = count.max(1);
    match look {
        Look::Classic(era) => layout_classic(era, state, count, screen),
        Look::Xp => layout_xp(state, count, screen),
        Look::Vista | Look::Seven => layout_glass(look, state, count, screen),
    }
}

/// The users a state shows: all of them to choose from, the one it is about
/// otherwise (the current account where the state names none).
fn shown_users(state: State, count: usize) -> Vec<usize> {
    match state {
        State::ChooseUser => (0..count).collect(),
        _ => vec![state.user().unwrap_or(0).min(count - 1)],
    }
}

fn layout_classic(era: Era, state: State, count: usize, screen: Rect) -> Layout {
    let users_shown = shown_users(state, count);
    let choosing = state == State::ChooseUser;
    // The dialog grows with the user list (rows of 20) and holds the disabled
    // password field under it in every state but the Ctrl+Alt+Del prompt.
    let list_h = if choosing { (users_shown.len() as i32 * 20 + 4).min(screen.h - 190) } else { 34 };
    let w = 400.min(screen.w - 16).max(280);
    let h = (150 + list_h).min(screen.h - 16).max(180);
    let dialog = Rect::new(screen.x + (screen.w - w) / 2, screen.y + (screen.h - h) / 2, w, h);
    let inner = dialog.inset(12, 30, 12, 12);
    let heading = Rect::new(inner.x, inner.y, inner.w, 28);
    let mut users = Vec::new();
    let mut field = None;
    if state != State::SecureAttention {
        if choosing {
            let list = Rect::new(inner.x, heading.bottom() + 4, inner.w, list_h);
            for (i, &user) in users_shown.iter().enumerate() {
                let cell = Rect::new(list.x + 2, list.y + 2 + i as i32 * 20, list.w - 4, 20);
                if cell.bottom() <= list.bottom() {
                    users.push(UserCell { user, cell, picture: Rect::new(cell.x, cell.y, 0, 0), name: cell.inset(6, 0, 6, 0) });
                }
            }
            field = Some(Rect::new(inner.x + 92, list.bottom() + 10, inner.w - 92, 21));
        } else {
            let user = users_shown[0];
            let cell = Rect::new(inner.x, heading.bottom() + 4, inner.w, 30);
            users.push(UserCell { user, cell, picture: Rect::new(cell.x, cell.y, 0, 0), name: cell });
            field = Some(Rect::new(inner.x + 92, cell.bottom() + 8, inner.w - 92, 21));
        }
    }
    let _ = era;
    // OK/Cancel at the dialog's bottom right, 75×23 as the classic dialogs had.
    let by = dialog.bottom() - 12 - 23;
    let mut buttons = vec![(Button::Cancel, Rect::new(dialog.right() - 12 - 75, by, 75, 23))];
    match state {
        State::Locked { .. } => {
            // Unlock (OK's place) and the system's real lock beside it, wider
            // because its label says what it is.
            buttons.push((Button::Unlock, Rect::new(dialog.right() - 12 - 75 - 8 - 75, by, 75, 23)));
            buttons.push((Button::SystemLock, Rect::new(dialog.x + 12, by, 170, 23)));
        }
        State::SecureAttention => {
            buttons.push((Button::Ok, Rect::new(dialog.right() - 12 - 75 - 8 - 75, by, 75, 23)));
        }
        State::Welcome { .. } | State::LoggingOff { .. } | State::Waiting { .. } => {
            buttons.clear();
        }
        State::ChooseUser => {
            buttons.push((Button::Ok, Rect::new(dialog.right() - 12 - 75 - 8 - 75, by, 75, 23)));
        }
    }
    Layout { look: Look::Classic(era), state, window: screen, users, buttons, dialog: Some(dialog), field, heading }
}

fn layout_xp(state: State, count: usize, screen: Rect) -> Layout {
    let users_shown = shown_users(state, count);
    // Measured in logonui's UIFILE on the owner's XP ISO (lot 11): top
    // panel 80rp, right panel 384rp, account row 80rp, picture frame
    // 58rp holding the 48x48 account picture.
    let band = (screen.h * 80 / 768).clamp(40, 96);
    let tile_w = 340.min(screen.w / 2 - 24).max(200);
    let tile_h = (screen.h * 80 / 768).clamp(58, 84);
    let fits = (((screen.h - 2 * band - 16) / (tile_h + 8)).max(1)) as usize;
    let shown = &users_shown[..users_shown.len().min(fits)];
    let column_h = shown.len() as i32 * tile_h + (shown.len() as i32 - 1).max(0) * 8;
    let x = screen.x + screen.w * 46 / 100 + 36;
    let y0 = screen.y + band + (screen.h - 2 * band - column_h) / 2;
    let users = shown
        .iter()
        .enumerate()
        .map(|(i, &user)| {
            let cell = Rect::new(x, y0 + i as i32 * (tile_h + 8), tile_w, tile_h);
            UserCell {
                user,
                cell,
                picture: Rect::new(cell.x + 10, cell.y + (tile_h - 48) / 2, 48, 48),
                name: Rect::new(cell.x + 68, cell.y + 8, tile_w - 76, tile_h - 14),
            }
        })
        .collect();
    let heading = Rect::new(screen.x + 24, screen.y + band, screen.w * 46 / 100 - 48, screen.h - 2 * band);
    let mut buttons = Vec::new();
    if !matches!(state, State::Welcome { .. } | State::LoggingOff { .. } | State::Waiting { .. }) {
        // "Turn off computer" at the bottom left, as XP's had it.
        buttons.push((Button::Power, Rect::new(screen.x + 24, screen.bottom() - band + (band - 32) / 2, 190, 32)));
    }
    if matches!(state, State::Locked { .. }) {
        buttons.push((Button::SwitchUser, Rect::new(screen.right() - 24 - 150, screen.bottom() - band + (band - 32) / 2, 150, 32)));
        buttons.push((Button::SystemLock, Rect::new(screen.right() - 24 - 150 - 8 - 210, screen.bottom() - band + (band - 32) / 2, 210, 32)));
    }
    Layout { look: Look::Xp, state, window: screen, users, buttons, dialog: None, field: None, heading }
}

fn layout_glass(look: Look, state: State, count: usize, screen: Rect) -> Layout {
    let users_shown = shown_users(state, count);
    let choosing = state == State::ChooseUser && users_shown.len() > 1;
    let mut users = Vec::new();
    if choosing {
        // Tiles in rows of at most four, picture 96 in its glass frame, name under.
        let (tile_w, tile_h) = (168, 160);
        let cols = users_shown.len().min(4);
        let rows = users_shown.len().div_ceil(cols);
        let grid_w = cols as i32 * tile_w;
        let grid_h = rows as i32 * tile_h;
        let x0 = screen.x + (screen.w - grid_w) / 2;
        let y0 = screen.y + (screen.h - grid_h) / 2 - 24;
        for (i, &user) in users_shown.iter().enumerate() {
            let cell = Rect::new(x0 + (i % cols) as i32 * tile_w, y0 + (i / cols) as i32 * tile_h, tile_w, tile_h);
            if cell.bottom() <= screen.bottom() - 72 {
                users.push(UserCell {
                    user,
                    cell,
                    picture: Rect::new(cell.x + (tile_w - 96) / 2, cell.y + 8, 96, 96),
                    name: Rect::new(cell.x + 6, cell.y + 112, tile_w - 12, 44),
                });
            }
        }
    } else {
        // One user centred: picture 128, name and detail under it.
        let user = users_shown[0];
        let cell = Rect::new(screen.x + (screen.w - 320) / 2, screen.y + screen.h / 2 - 168, 320, 300);
        users.push(UserCell {
            user,
            cell,
            picture: Rect::new(cell.x + (320 - 128) / 2, cell.y, 128, 128),
            name: Rect::new(cell.x, cell.y + 140, 320, 76),
        });
    }
    let heading = Rect::new(screen.x + 24, screen.y + 20, screen.w - 48, 64);
    // The password field the originals drew under the single user: inert
    // here (never typed into; the system asks), with its blue arrow.
    let field = if choosing {
        None
    } else {
        users.first().map(|cell| Rect::new(cell.cell.x + (cell.cell.w - 232) / 2, cell.name.bottom() + 4, 196, 30))
    };
    let mut buttons = Vec::new();
    if !matches!(state, State::Welcome { .. } | State::LoggingOff { .. } | State::Waiting { .. }) {
        // Bottom right, as Vista/7 had them: Ease of Access, Switch User (from
        // the lock curtain), the red power button; the system lock labelled
        // beside them where the curtain stands.
        let by = screen.bottom() - 56;
        let mut bx = screen.right() - 24;
        if look == Look::Seven {
            // 7's power button carries the small options arrow beside it.
            bx -= 22;
            buttons.push((Button::PowerMenu, Rect::new(bx, by, 22, 36)));
            bx -= 2;
        }
        bx -= 44;
        buttons.push((Button::Power, Rect::new(bx, by, 44, 36)));
        if matches!(state, State::Locked { .. }) {
            bx -= 8 + 150;
            buttons.push((Button::SwitchUser, Rect::new(bx, by, 150, 36)));
            bx -= 8 + 216;
            buttons.push((Button::SystemLock, Rect::new(bx, by, 216, 36)));
            // Unlock under the user, where the eye already is.
            if let Some(cell) = users.first() {
                buttons.push((Button::Unlock, Rect::new(cell.cell.x + (cell.cell.w - 140) / 2, cell.name.bottom() + 6, 140, 34)));
            }
        }
        buttons.push((Button::Accessibility, Rect::new(screen.x + 24, by, 44, 36)));
    }
    Layout { look, state, window: screen, users, buttons, dialog: None, field, heading }
}

/// One user as painted: their real picture where the platform read one (`None`:
/// the neutral silhouette drawn by code — never a stock Microsoft picture).
pub struct ShownUser<'a> {
    pub picture: Option<&'a Icon>,
}

/// What the painting needs beyond the model: the users' pictures (in
/// `Screen::users` order), the pack's background picture where it has one, and
/// the clock and date lines for the glass lock screen (empty: none drawn; the
/// host words them in the person's own format).
pub struct Shown<'a> {
    pub users: &'a [ShownUser<'a>],
    pub background: Option<&'a Icon>,
    pub clock: &'a str,
    pub date: &'a str,
    /// The pack's branding/logo picture (basebrd / logonui), lot 11.
    pub branding: Option<&'a Icon>,
    /// The pack's picture-frame bitmap, drawn around account pictures.
    pub frame: Option<&'a Icon>,
}

/// Paints the screen into `fb`, whose size is the layout's window size. `frame`
/// is `Screen::frame` (the spinner/dots step).
pub fn paint(fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, screen: &Screen, layout: &Layout, shown: &Shown, frame: u64) {
    match layout.look {
        Look::Classic(_) => paint_classic(fb, theme, fonts, screen, layout, shown),
        Look::Xp => paint_xp(fb, fonts, screen, layout, shown, frame),
        Look::Vista | Look::Seven => paint_glass(fb, screen, layout, shown, frame),
    }
}

/// A colour mixed toward another by `share` of 255.
fn mix(a: u32, b: u32, share: u32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = ((a >> s) & 0xFF, (b >> s) & 0xFF);
        (x * (255 - share) + y * share) / 255
    };
    0xFF00_0000 | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// `color` laid over `r` with `alpha` of 255 (glass, glows, hover lights).
fn veil(fb: &mut Framebuffer, r: Rect, color: u32, alpha: u32) {
    let premultiplied = {
        let ch = |s: u32| (((color >> s) & 0xFF) * alpha / 255) << s;
        (alpha << 24) | ch(16) | ch(8) | ch(0)
    };
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            fb.over_premultiplied(x, y, premultiplied);
        }
    }
}

/// A vertical gradient filling `r`, `top` to `bottom`.
fn gradient_v(fb: &mut Framebuffer, r: Rect, top: u32, bottom: u32) {
    for y in r.y..r.bottom() {
        let share = if r.h > 1 { ((y - r.y) * 255 / (r.h - 1)) as u32 } else { 0 };
        fb.hline(r.x, y, r.w, mix(top, bottom, share));
    }
}

/// A filled circle (the power/accessibility glyphs, the spinner's dots, 7's
/// bokeh), clipped by the framebuffer.
fn circle(fb: &mut Framebuffer, cx: i32, cy: i32, radius: i32, color: u32, alpha: u32) {
    for y in cy - radius..=cy + radius {
        for x in cx - radius..=cx + radius {
            let (dx, dy) = (x - cx, y - cy);
            if dx * dx + dy * dy <= radius * radius {
                if alpha >= 255 {
                    fb.set(x, y, color);
                } else {
                    veil(fb, Rect::new(x, y, 1, 1), color, alpha);
                }
            }
        }
    }
}

/// A ring (circle outline) of `thickness`.
fn ring(fb: &mut Framebuffer, cx: i32, cy: i32, radius: i32, thickness: i32, color: u32, alpha: u32) {
    for y in cy - radius..=cy + radius {
        for x in cx - radius..=cx + radius {
            let (dx, dy) = (x - cx, y - cy);
            let d2 = dx * dx + dy * dy;
            let inner = (radius - thickness).max(0);
            if d2 <= radius * radius && d2 > inner * inner {
                if alpha >= 255 {
                    fb.set(x, y, color);
                } else {
                    veil(fb, Rect::new(x, y, 1, 1), color, alpha);
                }
            }
        }
    }
}

/// The pack's background picture covering the whole screen (centre-cropped, as
/// a logon background fills it; scaled in memory only, the file untouched).
fn cover(fb: &mut Framebuffer, picture: &Icon) {
    if picture.width <= 0 || picture.height <= 0 || fb.width <= 0 || fb.height <= 0 {
        return;
    }
    // The source rectangle with the screen's shape, centred.
    let (sw, sh) = (picture.width as i64, picture.height as i64);
    let (fw, fh) = (fb.width as i64, fb.height as i64);
    let (cw, ch) = if sw * fh > sh * fw { (sh * fw / fh, sh) } else { (sw, sw * fh / fw) };
    let (cx, cy) = ((sw - cw) / 2, (sh - ch) / 2);
    for y in 0..fb.height {
        let sy = cy + i64::from(y) * ch / fh;
        for x in 0..fb.width {
            let sx = cx + i64::from(x) * cw / fw;
            fb.set(x, y, picture.pixels[(sy * sw + sx) as usize] | 0xFF00_0000);
        }
    }
}

/// A user's picture in `r`: their real one fitted square, or the neutral
/// silhouette (head and shoulders on a soft gradient) drawn by code.
fn user_picture(fb: &mut Framebuffer, picture: Option<&Icon>, r: Rect, glass: bool) {
    match picture {
        Some(icon) if icon.width > 0 && icon.height > 0 => {
            let fitted = icon.square(r.w.min(r.h));
            fb.draw_icon(&fitted, r.x + (r.w - fitted.width) / 2, r.y + (r.h - fitted.height) / 2);
        }
        _ => {
            gradient_v(fb, r, rgb(0x8FB6D9), rgb(0x4A6FA5));
            let (cx, head_r) = (r.x + r.w / 2, r.w / 5);
            circle(fb, cx, r.y + r.h * 38 / 100, head_r, rgb(0xE8EEF4), 255);
            // Shoulders: a wide half-disc at the bottom.
            for y in r.y + r.h * 62 / 100..r.bottom() {
                let t = (y - (r.y + r.h * 62 / 100)) as f32 / (r.h * 38 / 100).max(1) as f32;
                let half = (r.w as f32 * 0.36 * (0.45 + 0.55 * t.sqrt())) as i32;
                fb.hline(cx - half, y, half * 2, rgb(0xE8EEF4));
            }
        }
    }
    if glass {
        // The glass frame: a light edge and a soft top shine.
        fb.frame(r.inset(-6, -6, -6, -6), rgb(0xDCE9F5), rgb(0x7E97AD));
        fb.frame(r.inset(-5, -5, -5, -5), rgb(0xFFFFFF), rgb(0xA9BFD2));
        veil(fb, Rect::new(r.x, r.y, r.w, r.h / 3), rgb(0xFFFFFF), 36);
    } else {
        fb.frame(r, rgb(0xFFFFFF), rgb(0xFFFFFF));
        fb.frame(r.inset(-1, -1, -1, -1), rgb(0x2A4A8F), rgb(0x2A4A8F));
    }
}

/// The power glyph: a ring broken at the top with the stem through it.
fn power_glyph(fb: &mut Framebuffer, cx: i32, cy: i32, radius: i32, color: u32) {
    ring(fb, cx, cy + 1, radius, 2, color, 255);
    // The break at the top, and the stem.
    fb.fill(Rect::new(cx - 3, cy - radius - 1, 7, 5), fb.get(cx, cy - radius - 2));
    fb.fill(Rect::new(cx - 1, cy - radius - 2, 3, radius), color);
}

/// The Ease of Access glyph: a person, as the glass looks drew it in spirit.
fn accessibility_glyph(fb: &mut Framebuffer, cx: i32, cy: i32, color: u32) {
    circle(fb, cx, cy - 8, 3, color, 255);
    fb.fill(Rect::new(cx - 1, cy - 4, 3, 9), color);
    fb.hline(cx - 7, cy - 2, 15, color);
    fb.hline(cx - 7, cy - 1, 15, color);
    for i in 0..6 {
        fb.set(cx - 1 - i, cy + 5 + i, color);
        fb.set(cx + i, cy + 5 + i, color);
        fb.set(cx - i, cy + 5 + i, color);
        fb.set(cx + 1 + i, cy + 5 + i, color);
    }
}

/// The spinner ring of the glass welcome/waiting screens: eight dots, the lit
/// one stepping with `frame`.
fn spinner(fb: &mut Framebuffer, cx: i32, cy: i32, frame: u64) {
    for i in 0..8u64 {
        let angle = i as f32 * std::f32::consts::TAU / 8.0;
        let (x, y) = (cx + (angle.sin() * 13.0) as i32, cy - (angle.cos() * 13.0) as i32);
        let behind = (frame + 8 - i) % 8;
        let alpha = 255 - (behind as u32 * 28).min(210);
        circle(fb, x, y, 3, rgb(0xFFFFFF), alpha);
    }
}

/// Text centred in `r` (one line, elided to fit), with the soft shadow the glass
/// and XP screens gave their letters.
fn centred(fb: &mut Framebuffer, font: &crate::text::Font, r: Rect, text: &str, color: u32, shadow: bool) {
    if text.is_empty() || r.w <= 0 {
        return;
    }
    let text = font.elide(text, r.w);
    let x = r.x + (r.w - font.measure(&text)) / 2;
    if shadow {
        font.draw(fb, x + 1, r.y + 1, &text, rgb(0x10203A));
    }
    font.draw(fb, x, r.y, &text, color);
}

/// A raised 2px bevel (the classic dialog and its buttons).
fn raised(fb: &mut Framebuffer, r: Rect, c: &Colors) {
    fb.frame(r, c.highlight, c.dark_shadow);
    fb.frame(r.inset(1, 1, 1, 1), c.light, c.shadow);
}

/// A sunken 2px bevel (the classic list and field).
fn sunken(fb: &mut Framebuffer, r: Rect, c: &Colors) {
    fb.frame(r, c.dark_shadow, c.highlight);
    fb.frame(r.inset(1, 1, 1, 1), c.shadow, c.light);
}

fn paint_classic(fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, screen: &Screen, layout: &Layout, shown: &Shown) {
    let c = &theme.colors;
    let whole = Rect::new(0, 0, fb.width, fb.height);
    match shown.background {
        Some(picture) => cover(fb, picture),
        None => fb.fill(whole, c.desktop),
    }
    let Some(dialog) = layout.dialog else { return };
    fb.fill(dialog, c.face);
    raised(fb, dialog, c);
    // The title bar: solid navy in 95, the navy-to-blue gradient in 98/2000.
    let title = Rect::new(dialog.x + 3, dialog.y + 3, dialog.w - 6, 18);
    match screen.look {
        Look::Classic(Era::Win95) => fb.fill(title, rgb(0x000080)),
        _ => {
            for x in title.x..title.right() {
                let share = ((x - title.x) * 255 / title.w.max(1)) as u32;
                fb.vline(x, title.y, title.h, mix(rgb(0x000080), rgb(0x1084D0), share));
            }
        }
    }
    let title_text = match (screen.look, screen.state) {
        (_, State::Locked { .. }) => "Computer Locked",
        (_, State::SecureAttention) => "Log On to Windows",
        (Look::Classic(Era::Win95), _) => "Enter Network Password",
        (Look::Classic(Era::Win98), _) => "Enter Windows Password",
        _ => "Log On to Windows",
    };
    fonts.bold.draw(fb, title.x + 4, title.y + (title.h - fonts.bold.height) / 2, title_text, rgb(0xFFFFFF));

    let heading_x = if let Some(icon) = shown.branding {
        // The era's logon dialog icon (98's password.cpl keys) at the
        // heading's left; the words stand beside it, not under it.
        let fitted = icon.square(32);
        fb.draw_icon(&fitted, layout.heading.x, layout.heading.y);
        layout.heading.x + 40
    } else {
        layout.heading.x
    };
    let user = &screen.users[screen.state.user().unwrap_or(screen.selected).min(screen.users.len() - 1)];
    let heading = match screen.state {
        State::SecureAttention => "Press Ctrl+Alt+Del to log on.\nWindows itself answers it; this screen never asks a password.".to_string(),
        State::Locked { .. } => format!("This computer is in use and has been locked.\nOnly {} or an administrator can unlock it.", user.name),
        State::Welcome { .. } => format!("Welcome, {}.", user.name),
        State::LoggingOff { .. } => "Logging off...".to_string(),
        State::Waiting { .. } => format!("Please wait: signing in as {} is Windows' own screen.", user.name),
        State::ChooseUser => match screen.look {
            Look::Classic(Era::Win2000) => "Type a user name and password to log on to Windows.".to_string(),
            _ => "Enter your user name and password to log on.".to_string(),
        },
    };
    for (i, line) in heading.lines().enumerate() {
        let line = fonts.regular.elide(line, layout.heading.right() - heading_x);
        fonts.regular.draw(fb, heading_x, layout.heading.y + i as i32 * (fonts.regular.height + 2), &line, c.text);
    }

    // The user list (choosing) or the one user's name (the other states).
    if screen.state == State::ChooseUser {
        if let (Some(first), Some(last)) = (layout.users.first(), layout.users.last()) {
            let list = Rect::new(first.cell.x - 2, first.cell.y - 2, first.cell.w + 4, last.cell.bottom() - first.cell.y + 4);
            fb.fill(list, rgb(0xFFFFFF));
            sunken(fb, list, c);
        }
        for cell in &layout.users {
            let chosen = cell.user == screen.selected;
            if chosen {
                fb.fill(cell.cell, c.menu_highlight);
            }
            let name = &screen.users[cell.user].name;
            let text = fonts.regular.elide(name, cell.name.w);
            let color = if chosen { c.menu_highlight_text } else { c.text };
            fonts.regular.draw(fb, cell.name.x, cell.cell.y + (cell.cell.h - fonts.regular.height) / 2, &text, color);
        }
    } else if let Some(cell) = layout.users.first() {
        let label = "User name:";
        fonts.regular.draw(fb, cell.cell.x, cell.cell.y + 4, label, c.text);
        let field = Rect::new(cell.cell.x + 92, cell.cell.y, cell.cell.w - 92, 21);
        fb.fill(field, rgb(0xFFFFFF));
        sunken(fb, field, c);
        let text = fonts.regular.elide(&user.name, field.w - 8);
        fonts.regular.draw(fb, field.x + 4, field.y + (field.h - fonts.regular.height) / 2, &text, c.text);
    }

    // The password field: drawn as the dialog had it, disabled and empty, with
    // the caption that says who really asks. It takes no typing (module note).
    if let Some(field) = layout.field {
        fonts.regular.draw(fb, field.x - 92, field.y + 4, "Password:", c.text);
        fb.fill(field, mix(c.face, rgb(0xFFFFFF), 90));
        sunken(fb, field, c);
        let caption = "Asked by Windows itself, never here.";
        let caption = fonts.regular.elide(caption, field.w);
        fonts.regular.draw(fb, field.x, field.bottom() + 3, &caption, c.shadow);
    }

    for &(button, r) in &layout.buttons {
        fb.fill(r, c.face);
        raised(fb, r, c);
        if layout.hover_is(screen, button) {
            fb.frame(r.inset(3, 3, 3, 3), c.shadow, c.shadow);
        }
        let label = button.label(screen.look);
        let label = fonts.regular.elide(label, r.w - 6);
        let x = r.x + (r.w - fonts.regular.measure(&label)) / 2;
        fonts.regular.draw(fb, x, r.y + (r.h - fonts.regular.height) / 2, &label, c.text);
    }
}

impl Layout {
    fn hover_is(&self, screen: &Screen, button: Button) -> bool {
        screen.hover == Some(Hit::Button(button))
    }
}


/// Draws a pack picture fitted inside `max_w`x`max_h` keeping its aspect
/// (the XP logo is 137x86, basebrd branding 525x75: square-cropping them
/// cut the words, lot 11).
fn draw_fitted(fb: &mut Framebuffer, picture: &Icon, cx: i32, y: i32, max_w: i32, max_h: i32) {
    if picture.width <= 0 || picture.height <= 0 {
        return;
    }
    let scale = (max_w as f32 / picture.width as f32).min(max_h as f32 / picture.height as f32).min(1.0);
    let (w, h) = (((picture.width as f32 * scale) as i32).max(1), ((picture.height as f32 * scale) as i32).max(1));
    let mut scaled = Icon { width: w, height: h, pixels: vec![0; (w * h) as usize] };
    for dy in 0..h {
        for dx in 0..w {
            let sx = dx * picture.width / w;
            let sy = dy * picture.height / h;
            scaled.pixels[(dy * w + dx) as usize] = picture.pixels[(sy * picture.width + sx) as usize];
        }
    }
    fb.draw_icon(&scaled, cx - w / 2, y);
}

fn paint_xp(fb: &mut Framebuffer, fonts: &Fonts, screen: &Screen, layout: &Layout, shown: &Shown, frame: u64) {
    // Measured in logonui's UIFILE on the owner's XP ISO (lot 11): field
    // rgb(90,126,220), top panel rgb(0,48,156), bottom panel gradient
    // rgb(57,52,173) to rgb(0,48,156), text rgb(239,247,255), welcome
    // shadow rgb(49,81,181), divider bitmaps 124/125/126, glow bitmap 100
    // at the top left, product logo 137x86 right-aligned in the left
    // panel, help text under it, account rows 80rp with 58rp frames.
    let whole = Rect::new(0, 0, fb.width, fb.height);
    let band = (fb.height * 80 / 768).clamp(40, 96);
    match shown.background {
        Some(picture) => cover(fb, picture),
        None => {
            fb.fill(whole, rgb(0x5A7EDC));
            // The soft light at the top left (bitmap 100's glow, by code).
            for y in band..fb.height - band {
                for x in 0..fb.width {
                    let (dx, dy) = (x as f32 / (fb.width as f32 * 0.42), (y - band) as f32 / (fb.height as f32 * 0.42));
                    let d = (dx * dx + dy * dy).min(1.0);
                    if d < 1.0 {
                        veil(fb, Rect::new(x, y, 1, 1), rgb(0xA9C2F0), ((1.0 - d) * 64.0) as u32);
                    }
                }
            }
            fb.fill(Rect::new(0, 0, fb.width, band), rgb(0x00309C));
            for x in 0..fb.width {
                let share = (x * 255 / fb.width.max(1)) as u32;
                fb.vline(x, fb.height - band, band, mix(rgb(0x3934AD), rgb(0x00309C), share));
            }
            fb.hline(0, band, fb.width, rgb(0xE5974C));
            fb.hline(0, fb.height - band - 1, fb.width, rgb(0xE5974C));
            let dx = fb.width * 46 / 100;
            veil(fb, Rect::new(dx, band + 20, 1, fb.height - 2 * band - 40), rgb(0xFFFFFF), 80);
        }
    }

    let big = crate::text::segoe(24, true);
    let left_right = layout.heading.right() - 24;
    match screen.state {
        State::ChooseUser => {
            // The product logo and "To begin, click your user name", as the
            // reference Athrio sent shows them (logo from the pack where
            // it has one, else the words drawn by code).
            let logo_y = layout.heading.y + layout.heading.h / 5;
            match shown.branding {
                Some(logo) => {
                    draw_fitted(fb, logo, left_right - 80, logo_y, 180, 110);
                }
                None => {
                    let word = "Windows XP";
                    big.draw(fb, left_right - big.measure(word) + 1, logo_y + 1, word, rgb(0x3151B5));
                    big.draw(fb, left_right - big.measure(word), logo_y, word, rgb(0xEFF7FF));
                }
            }
            let help = "To begin, click your user name";
            let help = fonts.bold.elide(help, layout.heading.w - 24);
            fonts.bold.draw(fb, left_right - fonts.bold.measure(&help), logo_y + 108, &help, rgb(0xEFF7FF));
        }
        _ => {
            let word = match screen.state {
                State::Welcome { .. } => "welcome",
                State::Locked { .. } => "locked",
                State::LoggingOff { .. } => "logging off",
                _ => "please wait",
            };
            let wy = layout.heading.y + (layout.heading.h - big.height) / 2;
            big.draw(fb, left_right - big.measure(word) + 2, wy + 3, word, rgb(0x3151B5));
            big.draw(fb, left_right - big.measure(word), wy, word, rgb(0xEFF7FF));
            if matches!(screen.state, State::Waiting { .. } | State::LoggingOff { .. }) {
                let dots = ".".repeat(1 + (frame % 3) as usize);
                big.draw(fb, left_right + 4, wy, &dots, rgb(0xEFF7FF));
            }
        }
    }

    let name_font = crate::text::xp_user_name();
    for cell in &layout.users {
        let user = &screen.users[cell.user];
        let lit = screen.hover == Some(Hit::User(cell.user)) || (screen.state == State::ChooseUser && cell.user == screen.selected);
        if lit && screen.state == State::ChooseUser {
            veil(fb, cell.cell, rgb(0xFFFFFF), 34);
            fb.frame(cell.cell, rgb(0xBFD2F2), rgb(0xBFD2F2));
        }
        // The 58rp picture frame (bitmap 113/119 from the pack) around
        // the 48x48 account picture.
        let frame_rect = cell.picture.inset(-5, -5, -5, -5);
        match shown.frame {
            Some(frame_pic) => {
                let fitted = frame_pic.square(frame_rect.w);
                fb.draw_icon(&fitted, frame_rect.x, frame_rect.y);
            }
            None => {
                fb.fill(frame_rect, rgb(0xFFFFFF));
                fb.frame(frame_rect, rgb(0x2A4A8F), rgb(0x2A4A8F));
            }
        }
        user_picture(fb, shown.users.get(cell.user).and_then(|u| u.picture), cell.picture, false);
        let name = name_font.elide(&user.name, cell.name.w);
        name_font.draw(fb, cell.name.x + 1, cell.name.y + 1, &name, rgb(0x3151B5));
        name_font.draw(fb, cell.name.x, cell.name.y, &name, rgb(0xEFF7FF));
        let detail = match screen.state {
            State::Locked { .. } => "Locked".to_string(),
            _ if !user.detail.is_empty() => user.detail.clone(),
            _ => String::new(),
        };
        if !detail.is_empty() {
            let detail = fonts.regular.elide(&detail, cell.name.w);
            fonts.regular.draw(fb, cell.name.x, cell.name.y + name_font.height + 3, &detail, rgb(0xD6E2F7));
        }
    }

    for &(button, r) in &layout.buttons {
        if screen.hover == Some(Hit::Button(button)) {
            veil(fb, r, rgb(0xFFFFFF), 36);
        }
        match button {
            Button::Power => {
                // XP's square red power button (bitmap 107 in the pack).
                let sq = Rect::new(r.x, r.y + (r.h - 26) / 2, 26, 26);
                gradient_v(fb, sq, rgb(0xD96A55), rgb(0xA83A28));
                fb.frame(sq, rgb(0xF0B9AC), rgb(0x6E2013));
                power_glyph(fb, sq.x + 13, sq.y + 13, 6, rgb(0xFFFFFF));
                fonts.bold.draw(fb, r.x + 34, r.y + (r.h - fonts.bold.height) / 2, button.label(screen.look), rgb(0xFFFFFF));
            }
            _ => {
                let label = fonts.regular.elide(button.label(screen.look), r.w - 8);
                let x = r.x + (r.w - fonts.regular.measure(&label)) / 2;
                fonts.regular.draw(fb, x, r.y + (r.h - fonts.regular.height) / 2, &label, rgb(0xFFFFFF));
            }
        }
    }
    if screen.state == State::ChooseUser {
        for (i, hint) in ["After you log on, you can add or change accounts.", "Just go to Control Panel and click User Accounts."].iter().enumerate() {
            let hint = fonts.regular.elide(hint, fb.width / 2);
            fonts.regular.draw(
                fb,
                fb.width - 24 - fonts.regular.measure(&hint),
                fb.height - band + 8 + i as i32 * (fonts.regular.height + 2),
                &hint,
                rgb(0xB9CBEF),
            );
        }
    }
}


fn paint_glass(fb: &mut Framebuffer, screen: &Screen, layout: &Layout, shown: &Shown, frame: u64) {
    let whole = Rect::new(0, 0, fb.width, fb.height);
    match shown.background {
        Some(picture) => cover(fb, picture),
        None => match screen.look {
            Look::Vista => {
                // Vista's aurora (Athrio's references, lot 11): green light
                // at the top falling through teal to blue, diagonal bands.
                // Neutral fallback; the pack's background replaces it.
                gradient_v(fb, whole, rgb(0x75B664), rgb(0x3279A5));
                gradient_v(fb, Rect::new(0, fb.height / 3, fb.width, fb.height / 3), rgb(0x4E9A8E), rgb(0x3C8999));
                for band in 0..3 {
                    let base = fb.height * (30 + band * 22) / 100;
                    for x in 0..fb.width {
                        let wave = ((x as f32 / fb.width as f32) * 5.0 + band as f32 * 1.7).sin() * fb.height as f32 * 0.06;
                        let y = base + wave as i32 - x * fb.height / (fb.width.max(1) * 4);
                        for dy in -26i32..26 {
                            let alpha = (26 - dy.abs()) as u32 * 2;
                            veil(fb, Rect::new(x, y + dy, 1, 1), rgb(0xB6E3A2), alpha / 2);
                        }
                    }
                }
            }
            _ => {
                // Windows 7's blue (Athrio's references, lot 11): deep blue
                // top-left to bright blue at the bottom, thin light lines
                // and the green branch at the right. Neutral fallback.
                gradient_v(fb, whole, rgb(0x0A3A7E), rgb(0x36A3E8));
                for i in 0..5 {
                    let bx = fb.width * (86 + i * 3) / 100;
                    ring(fb, bx, fb.height * (18 + i * 9) / 100, 26 + i * 7, 2, rgb(0x7ED957), 40);
                }
                let (cx, cy) = (fb.width / 2, fb.height + fb.height / 4);
                for y in 0..fb.height {
                    for x in 0..fb.width {
                        let angle = ((x - cx) as f32).atan2((cy - y) as f32);
                        let ray = (angle * 14.0).sin().max(0.0);
                        if ray > 0.55 {
                            veil(fb, Rect::new(x, y, 1, 1), rgb(0xFFFFFF), ((ray - 0.55) * 46.0) as u32);
                        }
                    }
                }
                for (i, &(fx, fy, r)) in [(18, 30, 46), (82, 22, 34), (70, 68, 58), (26, 76, 28), (90, 82, 22)].iter().enumerate() {
                    let (x, y) = (fb.width * fx / 100, fb.height * fy / 100);
                    ring(fb, x, y, r, 2, rgb(0xFFFFFF), 26 + i as u32 * 6);
                    circle(fb, x, y, r, rgb(0xFFFFFF), 10);
                }
            }
        },
    }
    // The glass strip along the bottom (Vista's and 7's logon furniture):
    // a translucent band with a bright top edge, branding centred on it.
    veil(fb, Rect::new(0, fb.height - 72, fb.width, 72), rgb(0xFFFFFF), 26);
    veil(fb, Rect::new(0, fb.height - 72, fb.width, 72), rgb(0x0A2438), 46);
    fb.hline(0, fb.height - 72, fb.width, rgb(0xDCE9F5));

    // The clock and date, top left, on the lock curtain where the host gave them.
    if !shown.clock.is_empty() && matches!(screen.state, State::Locked { .. }) {
        let big = crate::text::segoe(24, false);
        big.draw(fb, 25, 21, shown.clock, rgb(0x10203A));
        big.draw(fb, 24, 20, shown.clock, rgb(0xFFFFFF));
        if !shown.date.is_empty() {
            let small = crate::text::segoe(12, false);
            small.draw(fb, 24, 20 + big.height + 2, shown.date, rgb(0xE4EEF8));
        }
    }

    let name_font = crate::text::segoe(18, false);
    let detail_font = crate::text::segoe(12, false);
    for cell in &layout.users {
        let user = &screen.users[cell.user];
        let lit = screen.hover == Some(Hit::User(cell.user)) || (screen.state == State::ChooseUser && cell.user == screen.selected);
        if lit && screen.state == State::ChooseUser {
            veil(fb, cell.cell.inset(2, 2, 2, 2), rgb(0xFFFFFF), 34);
            fb.frame(cell.cell.inset(2, 2, 2, 2), rgb(0xCFE2F2), rgb(0xCFE2F2));
        }
        if let Some(frame_pic) = shown.frame {
            // authui's picture frame bitmap (190 in the pack) around it.
            let fr = cell.picture.inset(-14, -14, -14, -14);
            let fitted = frame_pic.square(fr.w);
            fb.draw_icon(&fitted, fr.x, fr.y);
        }
        user_picture(fb, shown.users.get(cell.user).and_then(|u| u.picture), cell.picture, shown.frame.is_none());
        let display_name = if screen.look == Look::Seven { user.name.to_uppercase() } else { user.name.clone() };
        centred(fb, name_font, Rect::new(cell.name.x, cell.name.y, cell.name.w, name_font.height), &display_name, rgb(0xFFFFFF), true);
        let detail = match screen.state {
            State::Locked { .. } => "Locked".to_string(),
            _ => user.detail.clone(),
        };
        if !detail.is_empty() {
            centred(fb, detail_font, Rect::new(cell.name.x, cell.name.y + name_font.height + 4, cell.name.w, detail_font.height), &detail, rgb(0xD8E6F2), true);
        }
    }

    // The state's word under the user, with the spinner beside it.
    if let Some(cell) = layout.users.first() {
        let word = match screen.state {
            State::Welcome { .. } => Some("Welcome"),
            State::LoggingOff { .. } => Some("Logging off..."),
            State::Waiting { .. } => Some("Please wait"),
            _ => None,
        };
        if let Some(word) = word {
            let y = cell.name.y + name_font.height + 14;
            let w = name_font.measure(word);
            spinner(fb, cell.cell.x + (cell.cell.w - w) / 2 - 26, y + name_font.height / 2, frame);
            centred(fb, name_font, Rect::new(cell.cell.x, y, cell.cell.w, name_font.height), word, rgb(0xFFFFFF), true);
        }
        if screen.state == State::ChooseUser && layout.users.len() > 1 {
            // Nothing: the tiles say it, as Vista/7's did.
        }
    }

    for &(button, r) in &layout.buttons {
        let hover = screen.hover == Some(Hit::Button(button));
        match button {
            Button::Power => {
                gradient_v(fb, r, if hover { rgb(0xD96A55) } else { rgb(0xC7503C) }, rgb(0x9E3524));
                fb.frame(r, rgb(0xF0B9AC), rgb(0x6E2013));
                power_glyph(fb, r.x + r.w / 2, r.y + r.h / 2, 8, rgb(0xFFFFFF));
            }
            Button::PowerMenu => {
                gradient_v(fb, r, if hover { rgb(0xD96A55) } else { rgb(0xC7503C) }, rgb(0x9E3524));
                fb.frame(r, rgb(0xF0B9AC), rgb(0x6E2013));
                for i in 0..5 {
                    fb.hline(r.x + r.w / 2 - (4 - i), r.y + r.h / 2 - 2 + i, (4 - i) * 2 + 1, rgb(0xFFFFFF));
                }
            }
            Button::Accessibility => {
                veil(fb, r, rgb(0xFFFFFF), if hover { 70 } else { 36 });
                fb.frame(r, rgb(0xCFE2F2), rgb(0xCFE2F2));
                accessibility_glyph(fb, r.x + r.w / 2, r.y + r.h / 2, rgb(0xFFFFFF));
            }
            _ => {
                veil(fb, r, rgb(0xFFFFFF), if hover { 70 } else { 36 });
                fb.frame(r, rgb(0xCFE2F2), rgb(0xCFE2F2));
                let label = detail_font.elide(button.label(screen.look), r.w - 10);
                centred(fb, detail_font, Rect::new(r.x, r.y + (r.h - detail_font.height) / 2, r.w, detail_font.height), &label, rgb(0xFFFFFF), true);
            }
        }
    }

    // The inert password field with its blue arrow, as the originals drew
    // it under the single user. It takes no typing (module note): the
    // caption under it says who really asks.
    if let Some(field) = layout.field {
        if matches!(screen.state, State::ChooseUser | State::Locked { .. }) {
            fb.fill(field, rgb(0xFFFFFF));
            fb.frame(field, rgb(0x7E97AD), rgb(0x7E97AD));
            let hint = detail_font.elide("Password", field.w - 12);
            detail_font.draw(fb, field.x + 8, field.y + (field.h - detail_font.height) / 2, &hint, rgb(0x6E7E8E));
            let arrow = Rect::new(field.right() + 6, field.y, 30, field.h);
            gradient_v(fb, arrow, rgb(0x5B9BD5), rgb(0x2E6DA8));
            fb.frame(arrow, rgb(0xCFE2F2), rgb(0x1D4E79));
            for i in 0..7 {
                fb.vline(arrow.x + 10 + i, arrow.y + arrow.h / 2 - (6 - i), (6 - i) * 2 + 1, rgb(0xFFFFFF));
            }
            let caption = "Asked by Windows itself, never here.";
            centred(fb, detail_font, Rect::new(field.x - 20, field.bottom() + 4, field.w + 76, detail_font.height), caption, rgb(0xD8E6F2), true);
        }
    }

    // The branding: basebrd's picture from the pack, centred on the glass
    // strip; without it, the look's name in words.
    if let Some(branding) = shown.branding {
        draw_fitted(fb, branding, fb.width / 2, fb.height - 62, 300, 46);
    }
    // The look's name at the bottom centre, as Vista/7 signed their logon; on
    // the lock curtain the wide labelled buttons stand there, so it moves left.
    let name_at = if layout.button(Button::SystemLock).is_some() {
        Rect::new(84, fb.height - 30, 200, detail_font.height)
    } else {
        Rect::new(0, fb.height - 30, fb.width, detail_font.height)
    };
    if shown.branding.is_none() {
        centred(fb, detail_font, name_at, screen.look.title(), rgb(0xE4EEF8), true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Depth, bar_theme, theme};

    fn users() -> Vec<User> {
        vec![
            User { name: "Andrew".into(), detail: String::new(), current: true },
            User { name: "Guest".into(), detail: String::new(), current: false },
        ]
    }

    fn fonts_for(look: Look) -> (crate::text::Font, crate::text::Font) {
        let theme = match look {
            Look::Classic(era) => theme(era),
            Look::Xp => bar_theme(Era::Win2000, Depth::TrueColor, BarStyle::Xp),
            Look::Vista => bar_theme(Era::Win2000, Depth::TrueColor, BarStyle::Vista),
            Look::Seven => bar_theme(Era::Win2000, Depth::TrueColor, BarStyle::Seven),
        };
        let regular = crate::text::stored(theme.font_face, theme.font_px, false)
            .unwrap_or_else(|| crate::text::segoe(12, false).clone());
        let bold = crate::text::stored(theme.font_face, theme.font_px, true).unwrap_or_else(|| regular.clone());
        (regular, bold)
    }

    /// Every look has its logon screen and pack era; 3.1 has none.
    #[test]
    fn logon_look_of_each_style() {
        assert_eq!(Look::of(Era::Win95, BarStyle::Classic), Some(Look::Classic(Era::Win95)));
        assert_eq!(Look::of(Era::Win98, BarStyle::Classic), Some(Look::Classic(Era::Win98)));
        assert_eq!(Look::of(Era::Win2000, BarStyle::Classic), Some(Look::Classic(Era::Win2000)));
        assert_eq!(Look::of(Era::Win2000, BarStyle::Xp), Some(Look::Xp));
        assert_eq!(Look::of(Era::Win2000, BarStyle::Vista), Some(Look::Vista));
        assert_eq!(Look::of(Era::Win2000, BarStyle::Seven), Some(Look::Seven));
        assert_eq!(Look::of(Era::Win95, BarStyle::Win31), None);
        assert_eq!(Look::Seven.pack_era(), PackEra::Seven);
        assert_eq!(Look::Classic(Era::Win98).pack_era(), PackEra::Win98);
        for name in [BACKGROUND_PICTURE, WELCOME_SOUND, LOCK_SOUND, LOGOFF_SOUND] {
            assert!(crate::era_assets::valid_name(name), "{name}");
        }
    }

    /// Choosing the current user welcomes them (nothing to ask: already signed
    /// in); choosing another hands over to the system's sign-in and waits; Esc
    /// in the wait gives the choice back, and so does the waiting timer.
    #[test]
    fn logon_choose_user_welcomes_current_and_hands_over_others() {
        let screen_rect = Rect::new(0, 0, 960, 540);
        for look in [Look::Classic(Era::Win98), Look::Classic(Era::Win2000), Look::Xp, Look::Vista, Look::Seven] {
            let mut s = Screen::new(look, users(), State::ChooseUser, 0);
            let l = layout(look, s.state, s.users.len(), screen_rect);
            assert_eq!(l.users.len(), 2, "{look:?}: both users listed");
            let guest = l.users.iter().find(|c| c.user == 1).unwrap().cell;
            assert_eq!(s.click(&l, guest.x + 2, guest.y + 2, 100), Action::SwitchTo(1), "{look:?}");
            assert_eq!(s.state, State::Waiting { user: 1 });
            assert_eq!(s.key(Key::Escape, 200), Action::Repaint);
            assert_eq!(s.state, State::ChooseUser);

            let l = layout(look, s.state, s.users.len(), screen_rect);
            let me = l.users.iter().find(|c| c.user == 0).unwrap().cell;
            assert_eq!(s.click(&l, me.x + 2, me.y + 2, 300), Action::Repaint, "{look:?}");
            assert_eq!(s.state, State::Welcome { user: 0 });
            // The welcome ends on its timer, or at once on a key.
            assert_eq!(s.tick(300 + WELCOME_MS - 1), Action::None);
            assert_eq!(s.tick(300 + WELCOME_MS), Action::Dismiss);
        }
        // The waiting timer gives the choice back if the system never came.
        let mut s = Screen::new(Look::Seven, users(), State::Waiting { user: 1 }, 0);
        assert_eq!(s.tick(WAITING_MS - 1), Action::None);
        assert_eq!(s.tick(WAITING_MS), Action::Repaint);
        assert_eq!(s.state, State::ChooseUser);
        // And the host can say the handover failed.
        s.state = State::Waiting { user: 1 };
        s.back_to_choose(50_000);
        assert_eq!(s.state, State::ChooseUser);
    }

    /// The lock curtain: a click or any key lifts it asking nothing; its
    /// labelled buttons are the real routes (system lock, switch user, power,
    /// accessibility). Logging off stands its time, then asks the host.
    #[test]
    fn logon_lock_curtain_lifts_freely_and_system_lock_is_labelled() {
        let screen_rect = Rect::new(0, 0, 960, 540);
        for look in [Look::Classic(Era::Win95), Look::Classic(Era::Win2000), Look::Xp, Look::Vista, Look::Seven] {
            let mut s = Screen::new(look, users(), State::Locked { user: 0 }, 0);
            let l = layout(look, s.state, s.users.len(), screen_rect);
            let system = l.button(Button::SystemLock).expect("the real lock is offered");
            assert_eq!(s.click(&l, system.x + 2, system.y + 2, 10), Action::SystemLock, "{look:?}");
            assert_eq!(s.state, State::Locked { user: 0 }, "the curtain stands until the system takes over");
            if let Some(power) = l.button(Button::Power) {
                assert_eq!(s.click(&l, power.x + 2, power.y + 2, 10), Action::Power, "{look:?}");
            }
            if let Some(switch) = l.button(Button::SwitchUser) {
                assert_eq!(s.click(&l, switch.x + 2, switch.y + 2, 10), Action::Repaint, "{look:?}");
                assert_eq!(s.state, State::ChooseUser);
                s.state = State::Locked { user: 0 };
            }
            if let Some(access) = l.button(Button::Accessibility) {
                assert_eq!(s.click(&l, access.x + 2, access.y + 2, 10), Action::Accessibility, "{look:?}");
            }
            // Any key lifts the curtain; so does a click on the background.
            assert_eq!(s.key(Key::Other, 20), Action::Dismiss, "{look:?}");
            let l = layout(look, s.state, s.users.len(), screen_rect);
            assert_eq!(s.click(&l, 4, 4, 20), Action::Dismiss, "{look:?}");
        }
        // Logging off: nothing cancels it, the timer asks the host.
        let mut s = Screen::new(Look::Xp, users(), State::LoggingOff { user: 0 }, 0);
        assert_eq!(s.key(Key::Escape, 100), Action::None);
        assert_eq!(s.tick(LOGGING_OFF_MS - 1), Action::None);
        assert_eq!(s.tick(LOGGING_OFF_MS), Action::LogOff);
    }

    /// No state takes typing: the classic dialog's password field is inert,
    /// letter keys do nothing in the user list, and the Ctrl+Alt+Del prompt
    /// hands over to the system instead of pretending to be it.
    #[test]
    fn logon_never_collects_a_password() {
        let screen_rect = Rect::new(0, 0, 960, 540);
        let mut s = Screen::new(Look::Classic(Era::Win98), users(), State::ChooseUser, 0);
        let l = layout(s.look, s.state, s.users.len(), screen_rect);
        let field = l.field.expect("the classic dialog draws its field");
        assert_eq!(l.hit(field.x + 2, field.y + 2), Hit::Field);
        assert_eq!(s.click(&l, field.x + 2, field.y + 2, 0), Action::None, "the field is inert");
        assert_eq!(s.key(Key::Other, 0), Action::None, "typing goes nowhere");
        assert_eq!(s.state, State::ChooseUser);
        // Keyboard choice still works, and Enter chooses.
        assert_eq!(s.key(Key::Down, 0), Action::Repaint);
        assert_eq!(s.selected, 1);
        assert_eq!(s.key(Key::Enter, 0), Action::SwitchTo(1));

        let mut s = Screen::new(Look::Classic(Era::Win2000), users(), State::SecureAttention, 0);
        assert_eq!(s.key(Key::Other, 0), Action::SystemLock, "the real Ctrl+Alt+Del screen is the system's");
        assert_eq!(s.key(Key::Escape, 0), Action::Dismiss);
        let l = layout(s.look, s.state, s.users.len(), screen_rect);
        assert!(l.field.is_none(), "the prompt has no field at all");
    }

    /// Layouts fit the screen at the sizes the bar gives them, buttons do not
    /// overlap the user tiles, and hit-testing finds what was laid out.
    #[test]
    fn logon_layout_fits_and_hits() {
        for screen_rect in [Rect::new(0, 0, 960, 540), Rect::new(0, 0, 640, 480), Rect::new(100, 50, 1280, 720)] {
            for look in [Look::Classic(Era::Win95), Look::Classic(Era::Win2000), Look::Xp, Look::Vista, Look::Seven] {
                for state in [State::ChooseUser, State::Locked { user: 0 }, State::Welcome { user: 0 }] {
                    let l = layout(look, state, 3, screen_rect);
                    for cell in &l.users {
                        assert!(cell.cell.x >= screen_rect.x && cell.cell.right() <= screen_rect.right(), "{look:?} {state:?} {cell:?}");
                        assert!(cell.cell.y >= screen_rect.y && cell.cell.bottom() <= screen_rect.bottom(), "{look:?} {state:?} {cell:?}");
                        assert_eq!(l.hit(cell.cell.x + cell.cell.w / 2, cell.cell.y + cell.cell.h / 2), Hit::User(cell.user), "{look:?} {state:?}");
                    }
                    for &(button, r) in &l.buttons {
                        assert!(r.x >= screen_rect.x && r.right() <= screen_rect.right(), "{look:?} {button:?} {r:?}");
                        assert!(r.y >= screen_rect.y && r.bottom() <= screen_rect.bottom(), "{look:?} {button:?} {r:?}");
                        assert_eq!(l.hit(r.x + r.w / 2, r.y + r.h / 2), Hit::Button(button), "{look:?} {state:?} {button:?}");
                    }
                    if let Some(dialog) = l.dialog {
                        assert!(dialog.x >= screen_rect.x && dialog.right() <= screen_rect.right());
                        assert!(dialog.y >= screen_rect.y && dialog.bottom() <= screen_rect.bottom());
                    }
                }
            }
        }
        // Many users: the list is cut to what fits, never past the screen.
        let l = layout(Look::Seven, State::ChooseUser, 12, Rect::new(0, 0, 960, 540));
        assert!(l.users.len() < 12 && !l.users.is_empty());
        assert!(l.users.iter().all(|c| c.cell.bottom() <= 540));
    }

    /// Painting every look and state fills the screen, marks the chosen user
    /// differently, and works with and without pictures and a pack background.
    #[test]
    fn logon_painting_each_look() {
        let screen_rect = Rect::new(0, 0, 960, 540);
        let picture = Icon { width: 64, height: 64, pixels: vec![0xFF3A_7CA5; 64 * 64] };
        let background = Icon { width: 32, height: 18, pixels: vec![0xFF20_4060; 32 * 18] };
        for look in [Look::Classic(Era::Win95), Look::Classic(Era::Win98), Look::Classic(Era::Win2000), Look::Xp, Look::Vista, Look::Seven] {
            let (regular, bold) = fonts_for(look);
            let fonts = Fonts { regular: &regular, bold: &bold };
            let theme = match look {
                Look::Classic(era) => theme(era),
                Look::Xp => bar_theme(Era::Win2000, Depth::TrueColor, BarStyle::Xp),
                Look::Vista => bar_theme(Era::Win2000, Depth::TrueColor, BarStyle::Vista),
                Look::Seven => bar_theme(Era::Win2000, Depth::TrueColor, BarStyle::Seven),
            };
            for state in [State::ChooseUser, State::Locked { user: 0 }, State::Welcome { user: 0 }, State::Waiting { user: 1 }] {
                let s = Screen::new(look, users(), state, 0);
                let l = layout(look, state, s.users.len(), screen_rect);
                let shown_users = [ShownUser { picture: Some(&picture) }, ShownUser { picture: None }];
                for bg in [None, Some(&background)] {
                    let shown = Shown { users: &shown_users, background: bg, clock: "14:32", date: "Wednesday, 16 December", branding: None, frame: None };
                    let mut fb = Framebuffer::new(960, 540, 0);
                    paint(&mut fb, theme, &fonts, &s, &l, &shown, 3);
                    assert!(fb.pixels.iter().all(|&p| p != 0), "{look:?} {state:?}: painted whole");
                }
            }
            // The chosen tile differs from the unchosen one (XP/glass hover light,
            // the classic selection bar).
            let s = Screen::new(look, users(), State::ChooseUser, 0);
            let l = layout(look, s.state, s.users.len(), screen_rect);
            let shown = Shown { users: &[ShownUser { picture: None }, ShownUser { picture: None }], background: None, clock: "", date: "", branding: None, frame: None };
            let mut fb = Framebuffer::new(960, 540, 0);
            paint(&mut fb, theme, &fonts, &s, &l, &shown, 0);
            let (a, b) = (l.users[0].cell, l.users[1].cell);
            assert_ne!(fb.get(a.x + 2, a.y + 2), fb.get(b.x + 2, b.y + 2), "{look:?}: the choice is marked");
        }
    }

    /// Lot 11: the glass looks draw the originals' password field and
    /// blue arrow under the single user, inert like the classic one;
    /// 7's power button carries its options arrow, Vista's does not;
    /// XP's choose screen and welcome screen differ (logo/help against
    /// the italic word).
    #[test]
    fn logon_glass_field_inert_and_seven_power_arrow() {
        let screen_rect = Rect::new(0, 0, 1280, 720);
        for look in [Look::Vista, Look::Seven] {
            let mut s = Screen::new(look, users(), State::Locked { user: 0 }, 0);
            let l = layout(look, s.state, s.users.len(), screen_rect);
            let field = l.field.expect("the glass field stands");
            assert_eq!(l.hit(field.x + 2, field.y + 2), Hit::Field, "{look:?}");
            assert_eq!(s.key(Key::Other, 0), Action::Dismiss, "typing lifts the curtain, never enters a field");
            assert_eq!(l.button(Button::PowerMenu).is_some(), look == Look::Seven, "{look:?}");
            if let Some(menu) = l.button(Button::PowerMenu) {
                let mut s = Screen::new(look, users(), State::ChooseUser, 0);
                let l = layout(look, s.state, 1, screen_rect);
                let menu = l.button(Button::PowerMenu).unwrap_or(menu);
                assert_eq!(s.click(&l, menu.x + 2, menu.y + 2, 0), Action::Power);
            }
        }
        // XP choose against welcome paint differently on the left panel.
        let (regular, bold) = fonts_for(Look::Xp);
        let fonts = Fonts { regular: &regular, bold: &bold };
        let theme = bar_theme(Era::Win2000, Depth::TrueColor, BarStyle::Xp);
        let shown = Shown {
            users: &[ShownUser { picture: None }, ShownUser { picture: None }],
            background: None, clock: "", date: "", branding: None, frame: None,
        };
        let mut paints = Vec::new();
        for state in [State::ChooseUser, State::Welcome { user: 0 }] {
            let s = Screen::new(Look::Xp, users(), state, 0);
            let l = layout(Look::Xp, state, s.users.len(), screen_rect);
            let mut fb = Framebuffer::new(1280, 720, 0);
            paint(&mut fb, theme, &fonts, &s, &l, &shown, 0);
            paints.push(fb.pixels.clone());
        }
        assert_ne!(paints[0], paints[1], "choose and welcome are different screens");
    }

    /// An empty user list still gives a screen that points somewhere, and a
    /// state naming a user past the list is clamped.
    #[test]
    fn logon_empty_users_never_panics() {
        let s = Screen::new(Look::Seven, Vec::new(), State::Locked { user: 9 }, 0);
        assert_eq!(s.users.len(), 1);
        assert_eq!(s.current(), 0);
        let l = layout(Look::Seven, s.state, s.users.len(), Rect::new(0, 0, 960, 540));
        assert_eq!(l.users[0].user, 0);
    }
}

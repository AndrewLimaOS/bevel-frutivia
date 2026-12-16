//! The Windows key and Ctrl+Esc open our Start menu instead of Windows' own, while our bar
//! is showing. Combinations (Win+R, ...) keep working. Win+E opens Bevel95's own Windows Explorer
//! on My Computer in the looks that have Bevel95's folder windows, unless `win_e = windows`
//! (`decide_e`, 2026-12-09); Shift+Win+E is always Windows' own.
//!
//! A low-level keyboard hook watches the keys. When the Windows key is pressed and released
//! with nothing in between, the release is held back; the hook's thread then sends an
//! unassigned key (0xE8) followed by the release, so Windows sees "Windows key + something" and
//! does not open its own menu, and the bar opens ours. (The same trick AutoHotkey and
//! Open-Shell use.) The hook's thread sends it, not the bar: while the bar is busy, Windows
//! would think the key still down and turn a typed letter into a Win+letter shortcut (the code
//! review of 2026-11-09).
//! Ctrl+Esc is swallowed and opens ours too (Ctrl+Shift+Esc still opens Task Manager). Nothing
//! is changed outside this process: the hook goes away when the bar exits.
//!
//! Alt+Tab is the look's own classic switcher while the bar shows (`alt_tab = classic`, the
//! default; `alt_tab = windows` leaves it the host Windows' untouched, and Windows 3.1 keeps
//! its Task List): the hook takes only Alt+Tab/Shift+Alt+Tab and, while the box stands, the
//! keys that work it (Tab, Esc, Enter, the arrows, Alt's own release), by the core's pure
//! rule (`bevel_core::alt_tab::decide_key`, tested headless), and posts each to the
//! bar (`crate::alt_tab::WM_ALT_TAB`). Every other key passes untouched, injected keys always pass,
//! and Win+Tab is never taken (Flip 3D is not recreated). Switching the setting off stops
//! the taking at once; the hook itself still goes away with the bar.
//!
//! The hook runs on a thread of its own: Windows silently removes a low-level hook that keeps
//! the keyboard waiting longer than about a second, and the bar's thread is sometimes busy that
//! long (reading a big Programs folder's icons).

use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_CONTROL, VK_DOWN,
    VK_ESCAPE, VK_LEFT, VK_LWIN, VK_MENU, VK_RETURN, VK_RIGHT, VK_RWIN, VK_SHIFT, VK_TAB, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, PM_NOREMOVE, PeekMessageW,
    PostMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYUP, WM_QUIT,
    WM_SYSKEYUP,
};

use crate::log::log_win32;


/// Posted to the bar: open (or close) the Start menu. wParam: the Windows key that was
/// released (its release already sent on by the hook's thread), or 0 for Ctrl+Esc.
/// Registered by name (Bevel95.Bar.StartKey, the fourth safety review of 2026-11-18, C3).
pub static WM_START_KEY: crate::util::Private = crate::util::Private::new("Bevel95.Bar.StartKey");
/// Posted to the bar: Esc was pressed while a task button is being dragged (`set_dragging`):
/// the button goes back. The bar never has the keyboard focus, so it hears Esc only here.
/// Registered by name (Bevel95.Bar.DragEsc).
pub static WM_DRAG_ESC: crate::util::Private = crate::util::Private::new("Bevel95.Bar.DragEsc");
/// Posted by the hook to its own thread: send the mask key and the held-back release of the
/// Windows key in wParam (right after the hook returns).
const WM_RELEASE_WIN: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 1;
/// Posted by the hook to its own thread: send the mask key alone (Win+E was taken: Windows then
/// sees "Windows key + something" and keeps its own Start menu shut at the Win release).
const WM_MASK: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 2;
/// Posted to the bar: Windows key + E was taken (2026-12-09): Bevel95's own Windows Explorer opens
/// on My Computer. The hook only posts it; the bar starts the folder program. Registered by name.
pub static WM_EXPLORE: crate::util::Private = crate::util::Private::new("Bevel95.Bar.Explore");
/// Win+E is Bevel95's: the setting `win_e = classic` and the look has Bevel95's own folder windows
/// (the classic looks; XP with its own folder windows). Kept up to date by the bar (`set_explore`).
static EXPLORE: AtomicBool = AtomicBool::new(false);
/// An E press was taken: its repeats and its release are swallowed too.
static E_TAKEN: AtomicBool = AtomicBool::new(false);
/// A mask key for a taken Win+E is posted to the hook's thread and not sent yet: a Windows key's
/// release arriving meanwhile is held back and sent after the mask (`WM_RELEASE_WIN`).
static MASK_PENDING: AtomicBool = AtomicBool::new(false);
const VK_E: u16 = 0x45;

/// An unassigned virtual key, sent so the lone Windows key press is not lone any more.
const MASK_KEY: u16 = 0xE8;

/// The hook's thread (0 while there is none).
static THREAD: AtomicU32 = AtomicU32::new(0);
static BAR: AtomicUsize = AtomicUsize::new(0);
/// Our bar is showing (otherwise every key goes to Windows untouched).
static ACTIVE: AtomicBool = AtomicBool::new(false);
static WIN_DOWN: AtomicBool = AtomicBool::new(false);
static OTHER_KEY: AtomicBool = AtomicBool::new(false);
static ESC_SWALLOWED: AtomicBool = AtomicBool::new(false);
/// A task button is being dragged: Esc is the bar's (it puts the button back).
static DRAGGING: AtomicBool = AtomicBool::new(false);
/// Alt+Tab is the look's own switcher now (the setting allows it and the look has one;
/// told on every tick by `alt_tab::set_enabled`, as `EXPLORE` is).
static ALT_TAB: AtomicBool = AtomicBool::new(false);
/// The switcher's box stands (set when the hook takes the opening Alt+Tab, cleared by
/// the bar when the box goes, `alt_tab_closed`: a click or the safety poll can end it
/// without a key).
static ALT_TAB_OPEN: AtomicBool = AtomicBool::new(false);
/// The switcher keys whose press was taken and whose release has not come yet, one bit
/// each (`alt_tab_bit`): their releases are swallowed with them.
static ALT_TAB_TAKEN: AtomicU32 = AtomicU32::new(0);

/// Whether Alt+Tab is Bevel95's now: the bar says so on every tick. Switching it off
/// forgets any open box here (the bar takes the box itself away, `alt_tab::close`);
/// taken presses keep their releases swallowed.
pub fn set_alt_tab(on: bool) {
    ALT_TAB.store(on, Ordering::Relaxed);
    if !on {
        ALT_TAB_OPEN.store(false, Ordering::Relaxed);
    }
}

/// The switcher's box is gone (chosen, cancelled, clicked away, timed out, switched
/// off): the next Alt+Tab opens afresh.
pub fn alt_tab_closed() {
    ALT_TAB_OPEN.store(false, Ordering::Relaxed);
}

/// The bit of a switcher key in `ALT_TAB_TAKEN`.
fn alt_tab_bit(key: bevel_core::alt_tab::Key) -> u32 {
    use bevel_core::alt_tab::Key;
    match key {
        Key::Tab => 1,
        Key::Escape => 2,
        Key::Enter => 4,
        Key::Left => 8,
        Key::Right => 16,
        Key::Up => 32,
        Key::Down => 64,
        Key::Alt | Key::Other => 0,
    }
}

/// A task button's drag begins or ends: while it lasts, Esc goes to the bar and not to the
/// window in front.
pub fn set_dragging(on: bool) {
    DRAGGING.store(on, Ordering::SeqCst);
}

/// Starts watching the keyboard (once), on the hook's own thread.
pub fn install(bar: HWND) {
    BAR.store(bar as usize, Ordering::SeqCst);
    if THREAD.load(Ordering::SeqCst) != 0 {
        return;
    }
    let (sender, receiver) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new().name("keyboard hook".into()).spawn(move || {
        let mut msg = MSG::default();
        // SAFETY: `hook` stays valid for the life of the program; our own module handle. The
        // peek gives this thread its message queue before anyone can post to it; the loop is
        // what Windows calls the hook through.
        unsafe {
            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), GetModuleHandleW(null_mut()), 0);
            if hook.is_null() {
                log_win32("SetWindowsHookExW(WH_KEYBOARD_LL): the Windows key will open Windows' Start menu");
            }
            PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
            let _ = sender.send(GetCurrentThreadId());
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                if msg.hwnd.is_null() && msg.message == WM_RELEASE_WIN {
                    release_windows_key(msg.wParam as u16);
                }
                // (Not sent when a Windows key's release came first: that release is held back
                // and `WM_RELEASE_WIN` sends the mask with it.)
                if msg.hwnd.is_null() && msg.message == WM_MASK && MASK_PENDING.swap(false, Ordering::Relaxed) {
                    send_mask_key();
                }
            }
            if !hook.is_null() {
                UnhookWindowsHookEx(hook);
            }
        }
    });
    match spawned {
        Ok(_) => THREAD.store(receiver.recv().unwrap_or(0), Ordering::SeqCst),
        Err(e) => crate::log::log(&format!("could not start the keyboard hook's thread: {e}")),
    }
}

/// Stops watching the keyboard (the hook's thread ends and removes the hook).
pub fn uninstall() {
    let thread = THREAD.swap(0, Ordering::SeqCst);
    if thread != 0 {
        // SAFETY: a message to the hook's own thread.
        unsafe { PostThreadMessageW(thread, WM_QUIT, 0, 0) };
    }
}

/// Whether the keys are ours to take (our bar is showing).
pub fn set_active(active: bool) {
    ACTIVE.store(active, Ordering::SeqCst);
    WIN_DOWN.store(false, Ordering::SeqCst);
    E_TAKEN.store(false, Ordering::SeqCst);
    MASK_PENDING.store(false, Ordering::SeqCst);
    // The bar hidden: no switcher box stands (the bar takes it away as it hides), and
    // no taken press is remembered across the hiding.
    ALT_TAB_OPEN.store(false, Ordering::SeqCst);
    ALT_TAB_TAKEN.store(0, Ordering::SeqCst);
}

/// Whether a Windows key pressed while the bar showed is REALLY held now (`real`: GetAsyncKeyState of
/// either Windows key, the state before the event the hook is handling). `WIN_DOWN` alone can be
/// stale: after Win+L the hook never sees the release (the review of e1b1c96, its first finding).
/// Pure: the caller clears `WIN_DOWN` when this says it is stale (`win_down && !real`).
pub fn win_really_held(win_down: bool, real: bool) -> bool {
    win_down && real
}

/// `win_really_held` for the hook, clearing a stale `WIN_DOWN` on the way.
fn win_held_now(held: impl Fn(u16) -> bool) -> bool {
    let down = WIN_DOWN.load(Ordering::Relaxed);
    let real = held(VK_LWIN) || held(VK_RWIN);
    if down && !real {
        WIN_DOWN.store(false, Ordering::Relaxed);
    }
    win_really_held(down, real)
}

/// Whether Win+E opens Bevel95's own Windows Explorer now (the setting allows it and the look has
/// Bevel95's own folder windows): the bar says so on every tick.
pub fn set_explore(on: bool) {
    EXPLORE.store(on, Ordering::Relaxed);
}

/// One E key event as the hook sees it, for `decide_e`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EPress {
    /// Our bar is showing (`set_active`).
    pub active: bool,
    /// Win+E is Bevel95's now (`set_explore`).
    pub explore: bool,
    /// Sent by a program, not typed.
    pub injected: bool,
    /// The key's release.
    pub up: bool,
    /// A Windows key is REALLY held now (`win_really_held`: pressed for real while the bar showed and
    /// down by GetAsyncKeyState), either of the two.
    pub win: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// E was already down before this event (GetAsyncKeyState): this press is its auto-repeat, and
    /// the program in front has had its first press. (A swallowed press leaves E up: the repeats of
    /// a taken press are known by `taken`.)
    pub e_was_down: bool,
    /// An earlier press of E was taken and its release has not come yet.
    pub taken: bool,
}

/// What the hook does with an E key event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EDecision {
    /// Windows and the program in front get it untouched.
    Pass,
    /// Bevel95's: a fresh press with the Windows key held, nothing else held. Swallowed, the mask
    /// key sent, the bar told (`WM_EXPLORE`).
    Take,
    /// The repeat or the release of a taken press: swallowed, nothing else.
    Swallow,
    /// The mark of a taken press is stale (its release was never seen: the secure desktop, an
    /// elevated window took the front): the mark is cleared and the key goes on untouched.
    Stale,
}

/// Win+E (2026-12-09, repaired after the review of e1b1c96): taken only while the bar shows, the
/// setting allows it and the look has Bevel95's own folder windows, for a typed (not injected),
/// fresh (E up before it) press of E with a Windows key really held and neither Ctrl, Alt nor Shift
/// (Shift+Win+E is Windows' own File Explorer). A taken press keeps its release and its repeats while
/// the Windows key is held; a taken mark met by a press without a Windows key held (or with E already
/// down for Windows) is stale. (Repeats of a taken E after the Windows key was let go are typed:
/// they cannot be told from a fresh press.)
pub fn decide_e(e: EPress) -> EDecision {
    if e.taken {
        return match (e.up, e.win && !e.e_was_down) {
            (true, _) => EDecision::Swallow,
            (false, true) => EDecision::Swallow,
            (false, false) => EDecision::Stale,
        };
    }
    if e.up || e.injected || e.e_was_down || !e.active || !e.explore || !e.win || e.ctrl || e.alt || e.shift {
        return EDecision::Pass;
    }
    EDecision::Take
}

/// One key event for SendInput.
fn key_input(vk: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: 0 } },
    }
}

/// Sends the masking key alone, while the Windows key is still held (on the hook's thread, after
/// Win+E was taken).
fn send_mask_key() {
    let inputs = [key_input(MASK_KEY, false), key_input(MASK_KEY, true)];
    // SAFETY: a valid array of fully initialized keyboard inputs.
    let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        log_win32("SendInput (the mask key after Win+E)");
    }
}

/// Sends the masking key and then the held-back release of Windows key `vk` (on the hook's
/// thread).
fn release_windows_key(vk: u16) {
    let inputs = [key_input(MASK_KEY, false), key_input(MASK_KEY, true), key_input(vk, true)];
    // SAFETY: a valid array of fully initialized keyboard inputs.
    let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        log_win32("SendInput (releasing the Windows key)");
    }
}

fn post(vk: u32) {
    // SAFETY: posting to our own bar window (a stale handle just fails).
    unsafe { PostMessageW(BAR.load(Ordering::SeqCst) as HWND, WM_START_KEY.id(), vk as usize, 0) };
}

/// One key event offered to the classic switcher: true when it was taken (swallowed,
/// and posted to the bar unless it was a taken press's release). Only Alt+Tab and,
/// while the box stands, Tab/Esc/Enter/the arrows/Alt's release can be taken, by
/// `decide_key`; everything else returns false and the hook goes on as before.
fn alt_tab_key(k: &KBDLLHOOKSTRUCT, wparam: WPARAM) -> bool {
    use bevel_core::alt_tab::{Key, KeyDecision, Press, decide_key};
    let key = match k.vkCode as u16 {
        VK_TAB => Key::Tab,
        VK_ESCAPE => Key::Escape,
        VK_RETURN => Key::Enter,
        VK_LEFT => Key::Left,
        VK_RIGHT => Key::Right,
        VK_UP => Key::Up,
        VK_DOWN => Key::Down,
        // Either Alt (VK_MENU is the generic one some keyboards report).
        0xA4 | 0xA5 | VK_MENU => Key::Alt,
        _ => return false,
    };
    if key == Key::Escape && DRAGGING.load(Ordering::Relaxed) {
        return false;
    }
    // Nothing to decide: the switcher is off, no box stands, and no taken press is
    // waiting for its release (the common case, kept to three atomic reads).
    let idle = !ALT_TAB.load(Ordering::Relaxed)
        && !ALT_TAB_OPEN.load(Ordering::Relaxed)
        && ALT_TAB_TAKEN.load(Ordering::Relaxed) == 0;
    if idle {
        return false;
    }
    let up = matches!(wparam as u32, WM_KEYUP | WM_SYSKEYUP);
    // SAFETY: plain queries (the state from before this key event).
    let held = |key: u16| unsafe { GetAsyncKeyState(i32::from(key)) } < 0;
    let bit = alt_tab_bit(key);
    let press = Press {
        enabled: ALT_TAB.load(Ordering::Relaxed),
        active: true,
        open: ALT_TAB_OPEN.load(Ordering::Relaxed),
        injected: k.flags & LLKHF_INJECTED != 0,
        up,
        key,
        alt: held(VK_MENU),
        shift: held(VK_SHIFT),
        ctrl: held(VK_CONTROL),
        win: held(VK_LWIN) || held(VK_RWIN),
        taken: bit != 0 && ALT_TAB_TAKEN.load(Ordering::Relaxed) & bit != 0,
    };
    match decide_key(press) {
        KeyDecision::Pass => false,
        KeyDecision::Swallow => {
            if up {
                ALT_TAB_TAKEN.fetch_and(!bit, Ordering::Relaxed);
            }
            true
        }
        decision => {
            if bit != 0 {
                ALT_TAB_TAKEN.fetch_or(bit, Ordering::Relaxed);
            }
            if matches!(decision, KeyDecision::Open { .. }) {
                ALT_TAB_OPEN.store(true, Ordering::Relaxed);
            }
            if let Some(action) = crate::alt_tab::encode(decision) {
                // SAFETY: posting to our own bar window (a stale handle just fails).
                unsafe { PostMessageW(BAR.load(Ordering::SeqCst) as HWND, crate::alt_tab::WM_ALT_TAB.id(), action, 0) };
            }
            true
        }
    }
}

/// Kept tiny: Windows drops hooks that keep the keyboard waiting.
unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && ACTIVE.load(Ordering::Relaxed) {
        // SAFETY: for HC_ACTION, lParam points to a KBDLLHOOKSTRUCT.
        let k = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        // Alt+Tab and the open switcher box's keys (lot 3): taken by the core's rule,
        // posted to the bar, swallowed here. Esc during a task button's drag stays the
        // drag's (below), so it is not offered to the switcher then.
        if alt_tab_key(k, wparam) {
            return 1;
        }
        // Esc during a task button's drag, typed or sent by a program (a test's): the bar's.
        // Its release is swallowed too.
        if k.vkCode == u32::from(VK_ESCAPE) {
            let up = matches!(wparam as u32, WM_KEYUP | WM_SYSKEYUP);
            if !up && DRAGGING.swap(false, Ordering::Relaxed) {
                ESC_SWALLOWED.store(true, Ordering::Relaxed);
                // SAFETY: posting to our own bar window (a stale handle just fails).
                unsafe { PostMessageW(BAR.load(Ordering::SeqCst) as HWND, WM_DRAG_ESC.id(), 0, 0) };
                return 1;
            }
            if up && ESC_SWALLOWED.swap(false, Ordering::Relaxed) {
                return 1;
            }
        }
        // Windows key + E (2026-12-09): Bevel95's own Windows Explorer, under the rule of `decide_e`.
        if k.vkCode == u32::from(VK_E) {
            // SAFETY: plain queries (the state from before this key event).
            let held = |key: u16| unsafe { GetAsyncKeyState(i32::from(key)) } < 0;
            let up = matches!(wparam as u32, WM_KEYUP | WM_SYSKEYUP);
            let press = EPress {
                active: ACTIVE.load(Ordering::Relaxed),
                explore: EXPLORE.load(Ordering::Relaxed),
                injected: k.flags & LLKHF_INJECTED != 0,
                up,
                win: win_held_now(held),
                ctrl: held(VK_CONTROL),
                alt: held(VK_MENU),
                shift: held(VK_SHIFT),
                e_was_down: held(VK_E),
                taken: E_TAKEN.load(Ordering::Relaxed),
            };
            match decide_e(press) {
                EDecision::Take => {
                    E_TAKEN.store(true, Ordering::Relaxed);
                    // The Windows key's release then goes on (neither Start menu opens): after the mask,
                    // held back if it comes before the mask is sent (`MASK_PENDING`).
                    OTHER_KEY.store(true, Ordering::Relaxed);
                    MASK_PENDING.store(true, Ordering::Relaxed);
                    // SAFETY: a message to this thread's own queue, and one to our own bar window.
                    unsafe {
                        PostThreadMessageW(GetCurrentThreadId(), WM_MASK, 0, 0);
                        PostMessageW(BAR.load(Ordering::SeqCst) as HWND, WM_EXPLORE.id(), 0, 0);
                    }
                    return 1;
                }
                EDecision::Swallow => {
                    if up {
                        E_TAKEN.store(false, Ordering::Relaxed);
                    }
                    return 1;
                }
                EDecision::Stale => {
                    E_TAKEN.store(false, Ordering::Relaxed);
                    static STALE: AtomicU32 = AtomicU32::new(0);
                    bevel_winkit::log::counted(&STALE, "Win+E: a taken E's release was never seen; the next E goes on as typed");
                }
                EDecision::Pass => {}
            }
        }
        if k.flags & LLKHF_INJECTED == 0 {
            let up = matches!(wparam as u32, WM_KEYUP | WM_SYSKEYUP);
            let vk = k.vkCode as u16;
            // SAFETY: a plain query. Inside the hook it still gives the state from before this
            // key event.
            let held = |key: u16| unsafe { GetAsyncKeyState(i32::from(key)) } < 0;
            match vk {
                // A fresh press (not the key repeating): also when the release was missed, as
                // on the lock screen, where this hook sees nothing.
                VK_LWIN | VK_RWIN if !up => {
                    if !WIN_DOWN.swap(true, Ordering::Relaxed) || !held(vk) {
                        OTHER_KEY.store(false, Ordering::Relaxed);
                    }
                }
                VK_LWIN | VK_RWIN => {
                    if WIN_DOWN.swap(false, Ordering::Relaxed) && !OTHER_KEY.load(Ordering::Relaxed) {
                        // held back: this thread sends it on after the mask key, as soon as the
                        // hook has returned
                        // SAFETY: a message to this thread's own queue.
                        unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_RELEASE_WIN, vk as usize, 0) };
                        post(k.vkCode);
                        return 1;
                    }
                    // Win+E's mask not sent yet: the release waits for it (it is sent with the
                    // mask, as for a lone press; the pending WM_MASK then sends nothing).
                    if MASK_PENDING.swap(false, Ordering::Relaxed) {
                        // SAFETY: a message to this thread's own queue.
                        unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_RELEASE_WIN, vk as usize, 0) };
                        return 1;
                    }
                }
                // Ctrl+Esc, not Ctrl+Shift+Esc (Task Manager) or Ctrl+Alt+Esc. (A Windows key
                // only counts if it is really held: `WIN_DOWN` can be stale after Win+L.)
                VK_ESCAPE if !up && !win_held_now(held) && held(VK_CONTROL) && !held(VK_SHIFT) && !held(VK_MENU) => {
                    ESC_SWALLOWED.store(true, Ordering::Relaxed);
                    post(0);
                    return 1;
                }
                VK_ESCAPE if up && ESC_SWALLOWED.swap(false, Ordering::Relaxed) => return 1,
                _ if !up && win_held_now(held) => OTHER_KEY.store(true, Ordering::Relaxed),
                _ => {}
            }
        }
    }
    // SAFETY: passing the event on to the rest of the chain.
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::{EDecision, EPress, decide_e};

    /// A fresh, typed press of E with a Windows key held, the bar showing and Win+E Bevel95's.
    fn win_e() -> EPress {
        EPress { active: true, explore: true, win: true, ..EPress::default() }
    }

    /// Win+E (2026-12-09): every combination of Ctrl, Alt and Shift; only the plain chord is taken.
    #[test]
    fn only_the_plain_chord_is_taken() {
        for bits in 0..8u8 {
            let (ctrl, alt, shift) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0);
            let want = if bits == 0 { EDecision::Take } else { EDecision::Pass };
            assert_eq!(decide_e(EPress { ctrl, alt, shift, ..win_e() }), want, "ctrl {ctrl} alt {alt} shift {shift}");
        }
        // Shift+Win+E in particular: Windows' own File Explorer.
        assert_eq!(decide_e(EPress { shift: true, ..win_e() }), EDecision::Pass);
        // E without the Windows key is typing.
        assert_eq!(decide_e(EPress { win: false, ..win_e() }), EDecision::Pass);
    }

    /// A taken press keeps its release whatever is held by then (the Windows key let go first, the
    /// bar hidden) and its repeats while a Windows key is really held (a swallowed press leaves E up
    /// for GetAsyncKeyState); a press not taken keeps nothing.
    #[test]
    fn a_taken_press_keeps_its_repeats_and_release() {
        let taken = EPress { taken: true, ..win_e() };
        assert_eq!(decide_e(taken), EDecision::Swallow, "a repeat");
        assert_eq!(decide_e(EPress { up: true, ..taken }), EDecision::Swallow, "the release");
        assert_eq!(decide_e(EPress { up: true, win: false, ..taken }), EDecision::Swallow, "released after the Windows key");
        assert_eq!(decide_e(EPress { shift: true, ..taken }), EDecision::Swallow);
        assert_eq!(decide_e(EPress { active: false, explore: false, ..taken }), EDecision::Swallow);
        assert_eq!(decide_e(EPress { up: true, ..win_e() }), EDecision::Pass, "a release of a press not taken");
    }

    /// The review of e1b1c96, finding 1: after Win+L the hook never sees the Windows key's release, so
    /// its mark stays set; a plain "e" typed after unlocking is typing (the Windows key is not REALLY
    /// held), and the stale mark is seen as such. Either Windows key counts.
    #[test]
    fn after_the_lock_screen_a_plain_e_is_typing() {
        use super::win_really_held;
        assert!(!win_really_held(true, false), "the mark set, neither key down: stale");
        assert!(win_really_held(true, true), "left or right Windows key really down");
        assert!(!win_really_held(false, true), "pressed while the bar did not show (or injected)");
        let typed = EPress { win: win_really_held(true, false), ..win_e() };
        assert_eq!(decide_e(typed), EDecision::Pass);
        assert_eq!(decide_e(EPress { win: win_really_held(true, true), ..win_e() }), EDecision::Take);
    }

    /// Finding 2: an E already held when a Windows key goes down is not taken on its auto-repeat (the
    /// program in front had its press and must get its release).
    #[test]
    fn an_e_already_held_is_not_taken() {
        assert_eq!(decide_e(EPress { e_was_down: true, ..win_e() }), EDecision::Pass, "a repeat of an E typed before");
        assert_eq!(decide_e(win_e()), EDecision::Take, "a fresh press");
    }

    /// Finding 3: a taken mark whose release was never seen (secure desktop, an elevated window) is
    /// stale at the next fresh press without a Windows key really held: cleared, the key goes on.
    #[test]
    fn a_stale_taken_mark_lets_the_next_e_through() {
        let taken = EPress { taken: true, ..win_e() };
        assert_eq!(decide_e(EPress { win: false, ..taken }), EDecision::Stale, "a plain e after a lost release");
        assert_eq!(decide_e(EPress { e_was_down: true, ..taken }), EDecision::Stale, "E down for Windows: not our press");
        assert_eq!(decide_e(EPress { win: true, e_was_down: false, ..taken }), EDecision::Swallow, "a repeat of our press");
    }

    /// Injected keys, the setting off or a look without Bevel95's folder windows (the 7 and Vista
    /// styles, XP with Windows' own: `explore` false), and the bar not showing: E goes on untouched.
    #[test]
    fn otherwise_e_goes_on_untouched() {
        assert_eq!(decide_e(EPress { injected: true, ..win_e() }), EDecision::Pass, "sent by a program");
        assert_eq!(decide_e(EPress { explore: false, ..win_e() }), EDecision::Pass, "win_e = windows, or 7 / Vista");
        assert_eq!(decide_e(EPress { active: false, ..win_e() }), EDecision::Pass, "the bar not showing");
    }

    /// When Win+E is Bevel95's: the setting is classic and the look has Bevel95's own folder windows
    /// (`bar::explore_is_ours`).
    #[test]
    fn win_e_is_ours_only_where_our_folder_windows_are() {
        use bevel_core::config::WinE;
        use bevel_core::theme::BarStyle;
        let ours = crate::bar::explore_is_ours;
        assert!(ours(WinE::Classic, BarStyle::Classic, false));
        assert!(ours(WinE::Classic, BarStyle::Xp, true));
        assert!(!ours(WinE::Classic, BarStyle::Xp, false), "XP with Windows' own folder windows");
        assert!(!ours(WinE::Classic, BarStyle::Seven, true));
        assert!(!ours(WinE::Classic, BarStyle::Vista, true));
        assert!(!ours(WinE::Windows, BarStyle::Classic, true), "the setting off");
    }
}

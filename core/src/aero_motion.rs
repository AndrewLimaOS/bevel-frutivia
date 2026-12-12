//! Windows 7's controls fade from one state to the next (2026-12-10): under the 7 style the property
//! sheets' push buttons, check boxes, radio buttons and drop-down lists cross-fade, as uxtheme's
//! buffered-paint animations did on Windows 7, and the default push button pulses.
//!
//! The model (ours, not Microsoft's code): each control (a part of `aero_controls`' table at its
//! rectangle) keeps the picture it last showed. When its state changes, that picture is where a
//! linear cross-fade to the new state's picture starts, over the time aero.msstyles gives for that
//! pair of states (its TRANSITIONDURATIONS, theme data: the tables below). A change during a fade
//! starts again from what shows then, as a buffered animation does. The default button at rest
//! fades from its state to the next one (PBS_DEFAULTED to PBS_DEFAULTED_ANIMATING) and back, 1000
//! ms each way, while its window is in front. Measured on the contributor's Windows 7 VM's Taskbar and Start Menu
//! Properties at 96 DPI (films of about 30 frames a second): a push button 225 ms in and 1000 ms
//! out, a check box pressed in 100 ms and checked in 100 ms, a drop-down list 225 ms in and 635 ms
//! out, the default button's pulse 2 seconds round; the tabs change at once (their theme data says
//! 750 ms, which Windows 7's tab control does not use).
//!
//! The host paints through `with_motion`, with the time, and keeps painting about 60 times a
//! second while `Motion::busy` (the last paint had a fade under way). The pulse is slow: the host
//! paints only the button again (`Motion::pulse_at`), a few times a second.

use std::cell::RefCell;
use std::time::Instant;

use bevel_art::seven_theme::{CAPTION_CLOSE, CHECK_BOX, DROP_LIST, PUSH_BUTTON, RADIO_BUTTON};

use crate::fb::{Framebuffer, Rect};

/// How long the default button takes from one end of its pulse to the other (PBS_DEFAULTED to
/// PBS_DEFAULTED_ANIMATING's 1000 ms; the contributor's VM's films: back again in as long).
const PULSE_MS: u64 = 1000;

/// The milliseconds a part of `aero_controls`' table (its name) takes from state `from` to `to`.
/// Parts without durations (the tabs, the group box, the scroll bar, the caption's X) change at once.
pub fn duration(part: &str, from: i32, to: i32) -> u32 {
    let table = match part {
        "push button" => PUSH_BUTTON,
        "radio button" => RADIO_BUTTON,
        "check box" => CHECK_BOX,
        "drop-down list" => DROP_LIST,
        "caption close" => CAPTION_CLOSE,
        _ => return 0,
    };
    let at = |s: i32| usize::try_from(s).ok();
    match (at(from), at(to)) {
        (Some(f), Some(t)) => table.get(f).and_then(|row| row.get(t)).map_or(0, |&ms| u32::from(ms)),
        _ => 0,
    }
}

/// One control's fade.
#[derive(Clone, Debug)]
struct Shown {
    part: &'static str,
    r: Rect,
    state: i32,
    /// What showed when the state last changed, and when (ms) and for how long it fades out.
    from: Option<Vec<u32>>,
    start: u64,
    ms: u32,
    /// What it shows now.
    last: Vec<u32>,
}

/// A window's fades: what each of its controls shows, and the clock.
#[derive(Clone, Debug, Default)]
pub struct Motion {
    /// When the host started the clock; `None` (tests, pictures): no fades, every state at once.
    pub since: Option<Instant>,
    now: u64,
    scene: u64,
    shown: Vec<Shown>,
    busy: bool,
    pulse: bool,
    /// Where the default button pulsed in the last paint.
    pulse_at: Option<Rect>,
}

impl Motion {
    /// Fades on, the clock starting now.
    pub fn started() -> Motion {
        Motion { since: Some(Instant::now()), ..Motion::default() }
    }

    /// Whether the last paint had a fade under way: the host paints again a frame later.
    pub fn busy(&self) -> bool {
        self.busy
    }

    /// Where the default button pulsed in the last paint (the canvas's pixels): the host paints
    /// that again, slowly, and nothing else for it.
    pub fn pulse_at(&self) -> Option<Rect> {
        self.pulse_at
    }
}

thread_local! {
    /// The fades of the window being painted (`with_motion`).
    static MOTION: RefCell<Option<Motion>> = const { RefCell::new(None) };
}

/// Runs `f` (a window's 1x painting) with its fades at `now` ms: `scene` names what the window
/// shows (a property sheet's page; another page's controls start without fading), `pulse` whether
/// the default button pulses (its window in front).
pub fn with_motion<R>(m: &mut Motion, now: u64, scene: u64, pulse: bool, f: impl FnOnce() -> R) -> R {
    if m.scene != scene {
        m.shown.clear();
        m.scene = scene;
    }
    (m.now, m.busy, m.pulse, m.pulse_at) = (now, false, pulse, None);
    let outer = MOTION.with_borrow_mut(|cur| cur.replace(std::mem::take(m)));
    let out = f();
    *m = MOTION.with_borrow_mut(|cur| std::mem::replace(cur, outer)).unwrap_or_default();
    out
}

/// Whether control `part` of the window being painted is fading now (its last paint).
pub fn is_fading(part: &str) -> bool {
    MOTION.with_borrow(|m| m.as_ref().is_some_and(|m| m.shown.iter().any(|s| s.part == part && s.from.is_some())))
}

fn grab(fb: &Framebuffer, r: Rect) -> Vec<u32> {
    (r.y..r.bottom()).flat_map(|y| (r.x..r.right()).map(move |x| (x, y))).map(|(x, y)| fb.get(x, y)).collect()
}

fn put(fb: &mut Framebuffer, r: Rect, px: &[u32]) {
    for (i, (x, y)) in (r.y..r.bottom()).flat_map(|y| (r.x..r.right()).map(move |x| (x, y))).enumerate() {
        fb.set(x, y, px[i]);
    }
}

/// `a` to `b` by `t` (0 to 256), each channel, alpha too.
fn mix(a: u32, b: u32, t: u32) -> u32 {
    (0..4).fold(0, |out, k| {
        let (ca, cb) = ((a >> (8 * k)) & 255, (b >> (8 * k)) & 255);
        out | ((ca * (256 - t) + cb * t + 128) >> 8) << (8 * k)
    })
}

fn mix_all(from: &[u32], to: &mut [u32], t: u32) {
    for (b, &a) in to.iter_mut().zip(from) {
        *b = mix(a, *b, t);
    }
}

/// Paints control `part` over `r` in `state` (`paint` lays a state's picture), fading from what it
/// showed if its state changed. `pulse`: the state the default button pulses towards at rest.
pub(crate) fn fade(fb: &mut Framebuffer, part: &'static str, state: i32, r: Rect, pulse: Option<i32>, paint: impl Fn(&mut Framebuffer, i32)) {
    let on = MOTION.with_borrow(|m| m.as_ref().map(|m| (m.now, m.pulse)));
    let Some((now, pulsing)) = on else {
        paint(fb, state);
        return;
    };
    // Only the canvas's pixels (a part may stand partly outside it).
    let (x0, y0) = (r.x.max(0), r.y.max(0));
    let clip = Rect::new(x0, y0, (r.right().min(fb.width) - x0).max(0), (r.bottom().min(fb.height) - y0).max(0));
    let under = grab(fb, clip);
    paint(fb, state);
    let pulse = pulse.filter(|_| pulsing);
    if let Some(to) = pulse {
        let rest = grab(fb, clip);
        put(fb, clip, &under);
        paint(fb, to);
        let phase = now % (2 * PULSE_MS);
        let t = if phase < PULSE_MS { phase } else { 2 * PULSE_MS - phase };
        let mut px = grab(fb, clip);
        mix_all(&rest, &mut px, (t * 256 / PULSE_MS) as u32);
        put(fb, clip, &px);
    }
    let mut target = grab(fb, clip);
    MOTION.with_borrow_mut(|m| {
        let Some(m) = m.as_mut() else { return };
        if pulse.is_some() {
            m.pulse_at = Some(clip);
        }
        let Some(s) = m.shown.iter_mut().find(|s| s.part == part && s.r == clip) else {
            m.shown.push(Shown { part, r: clip, state, from: None, start: now, ms: 0, last: target });
            return;
        };
        if s.state != state {
            s.ms = duration(part, s.state, state);
            s.from = Some(std::mem::take(&mut s.last));
            (s.state, s.start) = (state, now);
        }
        let gone = now.saturating_sub(s.start);
        match &s.from {
            Some(from) if gone < u64::from(s.ms) => {
                mix_all(from, &mut target, (gone * 256 / u64::from(s.ms)) as u32);
                put(fb, clip, &target);
                m.busy = true;
            }
            _ => s.from = None,
        }
        s.last = target;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: Rect = Rect::new(0, 0, 2, 1);

    /// State 0 paints black, any other white.
    fn paint_at(m: &mut Motion, now: u64, state: i32) -> u32 {
        let mut fb = Framebuffer::new(2, 1, 0xFF80_8080);
        with_motion(m, now, 0, false, || fade(&mut fb, "push button", state, R, None, |fb, s| fb.fill(R, if s == 0 { 0xFF00_0000 } else { 0xFFFF_FFFF })));
        fb.get(1, 0)
    }

    #[test]
    fn the_durations_are_the_themes() {
        assert_eq!(duration("push button", 0, 1), 225);
        assert_eq!(duration("push button", 1, 0), 1000);
        assert_eq!(duration("check box", 2, 5), 100);
        assert_eq!(duration("radio button", 2, 5), 0);
        assert_eq!(duration("drop-down list", 1, 0), 635);
        assert_eq!(duration("tab", 0, 1), 0);
        assert_eq!(duration("push button", 9, 1), 0);
    }

    #[test]
    fn a_state_change_cross_fades_over_the_themes_time() {
        let mut m = Motion::started();
        assert_eq!(paint_at(&mut m, 0, 0), 0xFF00_0000);
        assert!(!m.busy());
        // Hot: 225 ms from black to white, linearly.
        assert_eq!(paint_at(&mut m, 100, 1), 0xFF00_0000);
        assert!(m.busy());
        let half = paint_at(&mut m, 212, 1);
        assert!((0x7C..=0x83).contains(&(half & 255)), "{half:08X}");
        assert_eq!(paint_at(&mut m, 325, 1), 0xFFFF_FFFF);
        assert!(!m.busy());
    }

    #[test]
    fn a_change_during_a_fade_starts_from_what_shows() {
        let mut m = Motion::started();
        paint_at(&mut m, 0, 0);
        paint_at(&mut m, 0, 1);
        let mid = paint_at(&mut m, 112, 1) & 255;
        // Back to normal (1000 ms): it starts from the half-faded picture, not from white.
        assert_eq!(paint_at(&mut m, 112, 0) & 255, mid);
        assert!(paint_at(&mut m, 612, 0) & 255 < mid);
    }

    #[test]
    fn without_a_clock_every_state_shows_at_once() {
        let mut fb = Framebuffer::new(2, 1, 0);
        fade(&mut fb, "push button", 1, R, Some(5), |fb, _| fb.fill(R, 0xFFFF_FFFF));
        assert_eq!(fb.get(0, 0), 0xFFFF_FFFF);
    }

    #[test]
    fn the_default_button_pulses_two_seconds_round_while_in_front() {
        let shade = |now: u64, pulse: bool| {
            let mut m = Motion::started();
            let mut fb = Framebuffer::new(2, 1, 0);
            with_motion(&mut m, now, 0, pulse, || fade(&mut fb, "push button", 4, R, Some(5), |fb, s| fb.fill(R, if s == 4 { 0xFF00_0000 } else { 0xFFFF_FFFF })));
            assert!(!m.busy(), "a pulse alone is not a fade");
            (fb.get(0, 0) & 255, m.pulse_at())
        };
        assert_eq!(shade(0, true), (0, Some(R)));
        assert_eq!(shade(1000, true), (255, Some(R)));
        assert_eq!(shade(2000, true), (0, Some(R)));
        assert!((0x7C..=0x83).contains(&shade(1500, true).0));
        assert_eq!(shade(1000, false), (0, None));
    }
}

//! XP's window parts above size 1, the "upscaled" way (`xp_drawn = upscaled`; XP folder windows,
//! second round, step 1): every part of an XP window that has a 4x master (`art` `xp4/window/...`,
//! stand-ins made by a worker on 2026-11-30, `private/probes/xp-folders/masters-kit`) is noted while
//! the window paints at 1x (`parts`, `lay_part`), and laid again over the enlarged picture from its
//! master shrunk by area to the part's picture times the size, by XP's theme rule with the margins
//! times the size (`lay_masters`), as the bar's `xp4` kit does. Every 1x pixel the parts do not
//! explain (letters, icons, lines drawn over them) stays as the EXACT way enlarged it. The caption's
//! top corners follow the master's smooth arc (`corner_insets`: the window's shape at the real
//! size). At size 1 and with `xp_drawn = exact` nothing of this runs: XP's own pixels. A part XP
//! itself has larger (the toolbar's Search picture, `native`) is laid the same way from XP's own
//! larger picture at the final size instead of a master.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use crate::art::{Look, Pic};
use crate::fb::{Framebuffer, Icon, Rect};
use crate::luna::Part;
use crate::scale::Scale;
use crate::window::TitleButton;

/// One part laid at 1x while a window painted: where (the window's 1x picture), what may be drawn
/// (`clip`), its picture and state, and the 1x pixels it was laid over.
#[derive(Clone, Debug)]
pub struct Op {
    pub part: Part,
    pub pic: Icon,
    pub states: i32,
    pub state: i32,
    pub margins: (i32, i32, i32, i32),
    pub rect: Rect,
    pub clip: Rect,
    pub under: Framebuffer,
    /// Laid as an icon (`Framebuffer::draw_icon`'s blending) rather than by the theme rule.
    pub icon: bool,
    /// Laid one row taller by the theme rule and that row of it left out (a fixed window's bottom:
    /// 4 rows without the second).
    pub dropped: Option<i32>,
}

/// `pic` laid by the theme rule over a strip one row taller than `h` (over nothing), with its row
/// rows `cut` (a range of the strip's rows) left out: `h` rows `w` wide.
#[allow(clippy::too_many_arguments)] // the theme rule's inputs as `xp::paint_part` takes them, and the strip's size
fn without_rows(
    pic: &Icon,
    states: i32,
    state: i32,
    margins: (i32, i32, i32, i32),
    w: i32,
    h: i32,
    tall: i32,
    cut: std::ops::Range<i32>,
) -> Framebuffer {
    let mut strip = Framebuffer::new(w, tall, 0);
    crate::xp::paint_part(&mut strip, pic, states, state, margins, Rect::new(0, 0, w, tall), false);
    let mut out = Framebuffer::new(w, h, 0);
    for (y, sy) in (0..tall).filter(|r| !cut.contains(r)).enumerate() {
        let y = y as i32;
        if y < h {
            out.blit_part(&strip, Rect::new(0, sy, w, 1), 0, y);
        }
    }
    out
}

impl Op {
    /// The same part moved by (`dx`, `dy`) 1x pixels.
    pub fn moved(mut self, dx: i32, dy: i32) -> Op {
        self.rect = Rect::new(self.rect.x + dx, self.rect.y + dy, self.rect.w, self.rect.h);
        self.clip = Rect::new(self.clip.x + dx, self.clip.y + dy, self.clip.w, self.clip.h);
        self
    }
}

thread_local! {
    static PARTS: RefCell<Option<Vec<Op>>> = const { RefCell::new(None) };
    /// Where the framebuffer being painted lies in the window (1x), and what of it may show.
    static PLACE: Cell<((i32, i32), Option<Rect>)> = const { Cell::new(((0, 0), None)) };
    static SHRUNK: RefCell<HashMap<(Part, i32, i32, i32), Icon>> = RefCell::new(HashMap::new());
    static NATIVE: RefCell<HashMap<(Part, i32, i32), Placed>> = RefCell::new(HashMap::new());
}

/// A picture and where it sits against its 1x box (1x pixels).
type Placed = (Icon, (i32, i32));

/// Runs `f` (a window's 1x painting), noting the parts with masters it lays when `on` (above size 1,
/// upscaled), in order.
pub fn parts<R>(on: bool, f: impl FnOnce() -> R) -> (R, Vec<Op>) {
    if !on {
        return (f(), Vec::new());
    }
    let outer = PARTS.with(|p| p.borrow_mut().replace(Vec::new()));
    let place = PLACE.with(|p| p.replace(((0, 0), None)));
    let out = f();
    PLACE.with(|p| p.set(place));
    let got = PARTS.with(|p| std::mem::replace(&mut *p.borrow_mut(), outer)).unwrap_or_default();
    (out, got)
}

/// Runs `f`, which paints into a framebuffer that is then copied into the one painted before at
/// `at` (its 1x top-left there); `clip`: the part of it that is copied (its own pixels), if not all.
pub fn within<R>(at: (i32, i32), clip: Option<Rect>, f: impl FnOnce() -> R) -> R {
    let ((ox, oy), outer) = PLACE.with(Cell::get);
    let origin = (ox + at.0, oy + at.1);
    let clip = match (clip.map(|c| Rect::new(c.x + origin.0, c.y + origin.1, c.w, c.h)), outer) {
        (Some(c), Some(o)) => Some(meet(c, o)),
        (c, o) => c.or(o),
    };
    PLACE.with(|p| p.set((origin, clip)));
    let out = f();
    PLACE.with(|p| p.set(((ox, oy), outer)));
    out
}

/// The part two rectangles share (empty: no width or height).
fn meet(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    Rect::new(x, y, (a.right().min(b.right()) - x).max(0), (a.bottom().min(b.bottom()) - y).max(0))
}

fn noting() -> bool {
    PARTS.with(|p| p.borrow().is_some())
}

/// The 1x pixels of `r` in `fb` (outside it: nothing).
pub fn snapshot(fb: &Framebuffer, r: Rect) -> Framebuffer {
    let mut under = Framebuffer::new(r.w.max(0), r.h.max(0), 0);
    for y in 0..under.height {
        for x in 0..under.width {
            if (0..fb.width).contains(&(r.x + x)) && (0..fb.height).contains(&(r.y + y)) {
                under.set(x, y, fb.get(r.x + x, r.y + y));
            }
        }
    }
    under
}

#[allow(clippy::too_many_arguments)] // the theme rule's inputs as `xp::paint_part` takes them, and where
fn note(
    fb: &Framebuffer,
    part: Part,
    pic: &Icon,
    states: i32,
    state: i32,
    margins: (i32, i32, i32, i32),
    r: Rect,
    icon: bool,
) {
    if !noting() || (master_source(part, state).is_none() && !has_native(part, state)) {
        return;
    }
    let ((ox, oy), clip) = PLACE.with(Cell::get);
    let own = Rect::new(ox, oy, fb.width, fb.height);
    let clip = clip.map_or(own, |c| meet(c, own));
    let op = Op {
        part,
        pic: pic.clone(),
        states,
        state,
        margins,
        rect: Rect::new(r.x + ox, r.y + oy, r.w, r.h),
        clip,
        under: snapshot(fb, r),
        icon,
        dropped: None,
    };
    PARTS.with(|p| {
        if let Some(list) = p.borrow_mut().as_mut() {
            list.push(op);
        }
    });
}

/// `xp::paint_part` (stretched, never tiled), noted as `part` while a window's parts are noted.
pub fn lay_part(
    fb: &mut Framebuffer,
    part: Part,
    pic: &Icon,
    states: i32,
    state: i32,
    margins: (i32, i32, i32, i32),
    r: Rect,
) {
    note(fb, part, pic, states, state, margins, r, false);
    crate::xp::paint_part(fb, pic, states, state, margins, r, false);
}

/// One state of `pic` (`states` of them, one under the other) drawn as an icon at (x, y)
/// (`Framebuffer::draw_icon`), noted as `part`.
pub fn lay_icon_part(fb: &mut Framebuffer, part: Part, pic: &Icon, states: i32, state: i32, x: i32, y: i32) {
    let cell = one_state(pic, states, state);
    note(fb, part, pic, states, state, (0, 0, 0, 0), Rect::new(x, y, cell.width, cell.height), true);
    fb.draw_icon(&cell, x, y);
}

fn one_state(pic: &Icon, states: i32, state: i32) -> Icon {
    let sh = pic.height / states.max(1);
    let n = (pic.width * sh) as usize;
    let k = state.clamp(0, states.max(1) - 1) as usize;
    Icon { width: pic.width, height: sh, pixels: pic.pixels[k * n..(k + 1) * n].to_vec() }
}

// ---------------------------------------------------------------------------------------------
// The masters (bevel-art `xp4/window/...`, looked up while the program is built).

#[rustfmt::skip]
const MASTERS: &[(&str, Pic)] = &[
    ("caption-active", crate::art::pic("xp4/window/caption-active", Look::WinXp)),
    ("caption-inactive", crate::art::pic("xp4/window/caption-inactive", Look::WinXp)),
    ("caption-maximized-active", crate::art::pic("xp4/window/caption-maximized-active", Look::WinXp)),
    ("caption-maximized-inactive", crate::art::pic("xp4/window/caption-maximized-inactive", Look::WinXp)),
    ("frame-left-active", crate::art::pic("xp4/window/frame-left-active", Look::WinXp)),
    ("frame-left-inactive", crate::art::pic("xp4/window/frame-left-inactive", Look::WinXp)),
    ("frame-right-active", crate::art::pic("xp4/window/frame-right-active", Look::WinXp)),
    ("frame-right-inactive", crate::art::pic("xp4/window/frame-right-inactive", Look::WinXp)),
    ("frame-bottom-active", crate::art::pic("xp4/window/frame-bottom-active", Look::WinXp)),
    ("frame-bottom-inactive", crate::art::pic("xp4/window/frame-bottom-inactive", Look::WinXp)),
    ("caption-button-normal", crate::art::pic("xp4/window/caption-button-normal", Look::WinXp)),
    ("caption-button-hot", crate::art::pic("xp4/window/caption-button-hot", Look::WinXp)),
    ("caption-button-pressed", crate::art::pic("xp4/window/caption-button-pressed", Look::WinXp)),
    ("caption-button-disabled", crate::art::pic("xp4/window/caption-button-disabled", Look::WinXp)),
    ("caption-button-inactive-normal", crate::art::pic("xp4/window/caption-button-inactive-normal", Look::WinXp)),
    ("caption-button-inactive-hot", crate::art::pic("xp4/window/caption-button-inactive-hot", Look::WinXp)),
    ("caption-button-inactive-pressed", crate::art::pic("xp4/window/caption-button-inactive-pressed", Look::WinXp)),
    ("caption-button-inactive-disabled", crate::art::pic("xp4/window/caption-button-inactive-disabled", Look::WinXp)),
    ("close-button-normal", crate::art::pic("xp4/window/close-button-normal", Look::WinXp)),
    ("close-button-hot", crate::art::pic("xp4/window/close-button-hot", Look::WinXp)),
    ("close-button-pressed", crate::art::pic("xp4/window/close-button-pressed", Look::WinXp)),
    ("close-button-disabled", crate::art::pic("xp4/window/close-button-disabled", Look::WinXp)),
    ("close-button-inactive-normal", crate::art::pic("xp4/window/close-button-inactive-normal", Look::WinXp)),
    ("close-button-inactive-hot", crate::art::pic("xp4/window/close-button-inactive-hot", Look::WinXp)),
    ("close-button-inactive-pressed", crate::art::pic("xp4/window/close-button-inactive-pressed", Look::WinXp)),
    ("close-button-inactive-disabled", crate::art::pic("xp4/window/close-button-inactive-disabled", Look::WinXp)),
    ("glyph-minimize-normal", crate::art::pic("xp4/window/glyph-minimize-normal", Look::WinXp)),
    ("glyph-minimize-hot", crate::art::pic("xp4/window/glyph-minimize-hot", Look::WinXp)),
    ("glyph-minimize-pressed", crate::art::pic("xp4/window/glyph-minimize-pressed", Look::WinXp)),
    ("glyph-minimize-disabled", crate::art::pic("xp4/window/glyph-minimize-disabled", Look::WinXp)),
    ("glyph-minimize-inactive-normal", crate::art::pic("xp4/window/glyph-minimize-inactive-normal", Look::WinXp)),
    ("glyph-minimize-inactive-hot", crate::art::pic("xp4/window/glyph-minimize-inactive-hot", Look::WinXp)),
    ("glyph-minimize-inactive-pressed", crate::art::pic("xp4/window/glyph-minimize-inactive-pressed", Look::WinXp)),
    ("glyph-minimize-inactive-disabled", crate::art::pic("xp4/window/glyph-minimize-inactive-disabled", Look::WinXp)),
    ("glyph-maximize-normal", crate::art::pic("xp4/window/glyph-maximize-normal", Look::WinXp)),
    ("glyph-maximize-hot", crate::art::pic("xp4/window/glyph-maximize-hot", Look::WinXp)),
    ("glyph-maximize-pressed", crate::art::pic("xp4/window/glyph-maximize-pressed", Look::WinXp)),
    ("glyph-maximize-disabled", crate::art::pic("xp4/window/glyph-maximize-disabled", Look::WinXp)),
    ("glyph-maximize-inactive-normal", crate::art::pic("xp4/window/glyph-maximize-inactive-normal", Look::WinXp)),
    ("glyph-maximize-inactive-hot", crate::art::pic("xp4/window/glyph-maximize-inactive-hot", Look::WinXp)),
    ("glyph-maximize-inactive-pressed", crate::art::pic("xp4/window/glyph-maximize-inactive-pressed", Look::WinXp)),
    ("glyph-maximize-inactive-disabled", crate::art::pic("xp4/window/glyph-maximize-inactive-disabled", Look::WinXp)),
    ("glyph-restore-normal", crate::art::pic("xp4/window/glyph-restore-normal", Look::WinXp)),
    ("glyph-restore-hot", crate::art::pic("xp4/window/glyph-restore-hot", Look::WinXp)),
    ("glyph-restore-pressed", crate::art::pic("xp4/window/glyph-restore-pressed", Look::WinXp)),
    ("glyph-restore-disabled", crate::art::pic("xp4/window/glyph-restore-disabled", Look::WinXp)),
    ("glyph-restore-inactive-normal", crate::art::pic("xp4/window/glyph-restore-inactive-normal", Look::WinXp)),
    ("glyph-restore-inactive-hot", crate::art::pic("xp4/window/glyph-restore-inactive-hot", Look::WinXp)),
    ("glyph-restore-inactive-pressed", crate::art::pic("xp4/window/glyph-restore-inactive-pressed", Look::WinXp)),
    ("glyph-restore-inactive-disabled", crate::art::pic("xp4/window/glyph-restore-inactive-disabled", Look::WinXp)),
    ("glyph-close-normal", crate::art::pic("xp4/window/glyph-close-normal", Look::WinXp)),
    ("glyph-close-hot", crate::art::pic("xp4/window/glyph-close-hot", Look::WinXp)),
    ("glyph-close-pressed", crate::art::pic("xp4/window/glyph-close-pressed", Look::WinXp)),
    ("glyph-close-disabled", crate::art::pic("xp4/window/glyph-close-disabled", Look::WinXp)),
    ("glyph-close-inactive-normal", crate::art::pic("xp4/window/glyph-close-inactive-normal", Look::WinXp)),
    ("glyph-close-inactive-hot", crate::art::pic("xp4/window/glyph-close-inactive-hot", Look::WinXp)),
    ("glyph-close-inactive-pressed", crate::art::pic("xp4/window/glyph-close-inactive-pressed", Look::WinXp)),
    ("glyph-close-inactive-disabled", crate::art::pic("xp4/window/glyph-close-inactive-disabled", Look::WinXp)),
    ("glyph-help-normal", crate::art::pic("xp4/window/glyph-help-normal", Look::WinXp)),
    ("glyph-help-hot", crate::art::pic("xp4/window/glyph-help-hot", Look::WinXp)),
    ("glyph-help-pressed", crate::art::pic("xp4/window/glyph-help-pressed", Look::WinXp)),
    ("glyph-help-disabled", crate::art::pic("xp4/window/glyph-help-disabled", Look::WinXp)),
    ("glyph-help-inactive-normal", crate::art::pic("xp4/window/glyph-help-inactive-normal", Look::WinXp)),
    ("glyph-help-inactive-hot", crate::art::pic("xp4/window/glyph-help-inactive-hot", Look::WinXp)),
    ("glyph-help-inactive-pressed", crate::art::pic("xp4/window/glyph-help-inactive-pressed", Look::WinXp)),
    ("glyph-help-inactive-disabled", crate::art::pic("xp4/window/glyph-help-inactive-disabled", Look::WinXp)),
];

/// The folder window's masters (XP's rebar, toolbar, address bar, scroll bars, tabs, Details
/// header, task pane): only the folder program asks for them.
#[rustfmt::skip]
const FOLDER_MASTERS: &[(&str, Pic)] = &[
    ("rebar-background", crate::art::pic("xp4/window/rebar-background", Look::WinXp)),
    ("toolbar-button-hot", crate::art::pic("xp4/window/toolbar-button-hot", Look::WinXp)),
    ("toolbar-button-pressed", crate::art::pic("xp4/window/toolbar-button-pressed", Look::WinXp)),
    ("toolbar-button-checked", crate::art::pic("xp4/window/toolbar-button-checked", Look::WinXp)),
    ("toolbar-button-hot-checked", crate::art::pic("xp4/window/toolbar-button-hot-checked", Look::WinXp)),
    ("toolbar-split-button-hot", crate::art::pic("xp4/window/toolbar-split-button-hot", Look::WinXp)),
    ("toolbar-split-button-pressed", crate::art::pic("xp4/window/toolbar-split-button-pressed", Look::WinXp)),
    ("toolbar-split-button-checked", crate::art::pic("xp4/window/toolbar-split-button-checked", Look::WinXp)),
    ("toolbar-split-button-hot-checked", crate::art::pic("xp4/window/toolbar-split-button-hot-checked", Look::WinXp)),
    ("toolbar-split-dropdown-hot", crate::art::pic("xp4/window/toolbar-split-dropdown-hot", Look::WinXp)),
    ("toolbar-split-dropdown-pressed", crate::art::pic("xp4/window/toolbar-split-dropdown-pressed", Look::WinXp)),
    ("toolbar-split-dropdown-checked", crate::art::pic("xp4/window/toolbar-split-dropdown-checked", Look::WinXp)),
    ("toolbar-split-dropdown-hot-checked", crate::art::pic("xp4/window/toolbar-split-dropdown-hot-checked", Look::WinXp)),
    ("toolbar-split-arrow-normal", crate::art::pic("xp4/window/toolbar-split-arrow-normal", Look::WinXp)),
    ("toolbar-split-arrow-hot", crate::art::pic("xp4/window/toolbar-split-arrow-hot", Look::WinXp)),
    ("toolbar-split-arrow-pressed", crate::art::pic("xp4/window/toolbar-split-arrow-pressed", Look::WinXp)),
    ("toolbar-split-arrow-disabled", crate::art::pic("xp4/window/toolbar-split-arrow-disabled", Look::WinXp)),
    ("toolbar-split-arrow-checked", crate::art::pic("xp4/window/toolbar-split-arrow-checked", Look::WinXp)),
    ("toolbar-split-arrow-hot-checked", crate::art::pic("xp4/window/toolbar-split-arrow-hot-checked", Look::WinXp)),
    ("toolbar-picture-back-normal", crate::art::pic("xp4/window/toolbar-picture-back-normal", Look::WinXp)),
    ("toolbar-picture-back-hot", crate::art::pic("xp4/window/toolbar-picture-back-hot", Look::WinXp)),
    ("toolbar-picture-folders-normal", crate::art::pic("xp4/window/toolbar-picture-folders-normal", Look::WinXp)),
    ("toolbar-picture-folders-hot", crate::art::pic("xp4/window/toolbar-picture-folders-hot", Look::WinXp)),
    ("go-arrow-normal", crate::art::pic("xp4/window/go-arrow-normal", Look::WinXp)),
    ("go-arrow-hot", crate::art::pic("xp4/window/go-arrow-hot", Look::WinXp)),
    ("throbber", crate::art::pic("xp4/window/throbber", Look::WinXp)),
    ("combo-button-normal", crate::art::pic("xp4/window/combo-button-normal", Look::WinXp)),
    ("combo-button-hot", crate::art::pic("xp4/window/combo-button-hot", Look::WinXp)),
    ("combo-button-pressed", crate::art::pic("xp4/window/combo-button-pressed", Look::WinXp)),
    ("combo-button-disabled", crate::art::pic("xp4/window/combo-button-disabled", Look::WinXp)),
    ("combo-arrow-normal", crate::art::pic("xp4/window/combo-arrow-normal", Look::WinXp)),
    ("combo-arrow-hot", crate::art::pic("xp4/window/combo-arrow-hot", Look::WinXp)),
    ("combo-arrow-pressed", crate::art::pic("xp4/window/combo-arrow-pressed", Look::WinXp)),
    ("combo-arrow-disabled", crate::art::pic("xp4/window/combo-arrow-disabled", Look::WinXp)),
    ("scroll-arrow-up-normal", crate::art::pic("xp4/window/scroll-arrow-up-normal", Look::WinXp)),
    ("scroll-arrow-up-hot", crate::art::pic("xp4/window/scroll-arrow-up-hot", Look::WinXp)),
    ("scroll-arrow-up-pressed", crate::art::pic("xp4/window/scroll-arrow-up-pressed", Look::WinXp)),
    ("scroll-arrow-up-disabled", crate::art::pic("xp4/window/scroll-arrow-up-disabled", Look::WinXp)),
    ("scroll-arrow-down-normal", crate::art::pic("xp4/window/scroll-arrow-down-normal", Look::WinXp)),
    ("scroll-arrow-down-hot", crate::art::pic("xp4/window/scroll-arrow-down-hot", Look::WinXp)),
    ("scroll-arrow-down-pressed", crate::art::pic("xp4/window/scroll-arrow-down-pressed", Look::WinXp)),
    ("scroll-arrow-down-disabled", crate::art::pic("xp4/window/scroll-arrow-down-disabled", Look::WinXp)),
    ("scroll-arrow-left-normal", crate::art::pic("xp4/window/scroll-arrow-left-normal", Look::WinXp)),
    ("scroll-arrow-left-hot", crate::art::pic("xp4/window/scroll-arrow-left-hot", Look::WinXp)),
    ("scroll-arrow-left-pressed", crate::art::pic("xp4/window/scroll-arrow-left-pressed", Look::WinXp)),
    ("scroll-arrow-left-disabled", crate::art::pic("xp4/window/scroll-arrow-left-disabled", Look::WinXp)),
    ("scroll-arrow-right-normal", crate::art::pic("xp4/window/scroll-arrow-right-normal", Look::WinXp)),
    ("scroll-arrow-right-hot", crate::art::pic("xp4/window/scroll-arrow-right-hot", Look::WinXp)),
    ("scroll-arrow-right-pressed", crate::art::pic("xp4/window/scroll-arrow-right-pressed", Look::WinXp)),
    ("scroll-arrow-right-disabled", crate::art::pic("xp4/window/scroll-arrow-right-disabled", Look::WinXp)),
    ("scroll-glyph-up-normal", crate::art::pic("xp4/window/scroll-glyph-up-normal", Look::WinXp)),
    ("scroll-glyph-up-hot", crate::art::pic("xp4/window/scroll-glyph-up-hot", Look::WinXp)),
    ("scroll-glyph-up-pressed", crate::art::pic("xp4/window/scroll-glyph-up-pressed", Look::WinXp)),
    ("scroll-glyph-up-disabled", crate::art::pic("xp4/window/scroll-glyph-up-disabled", Look::WinXp)),
    ("scroll-glyph-down-normal", crate::art::pic("xp4/window/scroll-glyph-down-normal", Look::WinXp)),
    ("scroll-glyph-down-hot", crate::art::pic("xp4/window/scroll-glyph-down-hot", Look::WinXp)),
    ("scroll-glyph-down-pressed", crate::art::pic("xp4/window/scroll-glyph-down-pressed", Look::WinXp)),
    ("scroll-glyph-down-disabled", crate::art::pic("xp4/window/scroll-glyph-down-disabled", Look::WinXp)),
    ("scroll-glyph-left-normal", crate::art::pic("xp4/window/scroll-glyph-left-normal", Look::WinXp)),
    ("scroll-glyph-left-hot", crate::art::pic("xp4/window/scroll-glyph-left-hot", Look::WinXp)),
    ("scroll-glyph-left-pressed", crate::art::pic("xp4/window/scroll-glyph-left-pressed", Look::WinXp)),
    ("scroll-glyph-left-disabled", crate::art::pic("xp4/window/scroll-glyph-left-disabled", Look::WinXp)),
    ("scroll-glyph-right-normal", crate::art::pic("xp4/window/scroll-glyph-right-normal", Look::WinXp)),
    ("scroll-glyph-right-hot", crate::art::pic("xp4/window/scroll-glyph-right-hot", Look::WinXp)),
    ("scroll-glyph-right-pressed", crate::art::pic("xp4/window/scroll-glyph-right-pressed", Look::WinXp)),
    ("scroll-glyph-right-disabled", crate::art::pic("xp4/window/scroll-glyph-right-disabled", Look::WinXp)),
    ("scroll-thumb-vertical-normal", crate::art::pic("xp4/window/scroll-thumb-vertical-normal", Look::WinXp)),
    ("scroll-thumb-vertical-hot", crate::art::pic("xp4/window/scroll-thumb-vertical-hot", Look::WinXp)),
    ("scroll-thumb-vertical-pressed", crate::art::pic("xp4/window/scroll-thumb-vertical-pressed", Look::WinXp)),
    ("scroll-thumb-vertical-disabled", crate::art::pic("xp4/window/scroll-thumb-vertical-disabled", Look::WinXp)),
    ("scroll-thumb-horizontal-normal", crate::art::pic("xp4/window/scroll-thumb-horizontal-normal", Look::WinXp)),
    ("scroll-thumb-horizontal-hot", crate::art::pic("xp4/window/scroll-thumb-horizontal-hot", Look::WinXp)),
    ("scroll-thumb-horizontal-pressed", crate::art::pic("xp4/window/scroll-thumb-horizontal-pressed", Look::WinXp)),
    ("scroll-thumb-horizontal-disabled", crate::art::pic("xp4/window/scroll-thumb-horizontal-disabled", Look::WinXp)),
    ("scroll-gripper-vertical-normal", crate::art::pic("xp4/window/scroll-gripper-vertical-normal", Look::WinXp)),
    ("scroll-gripper-vertical-hot", crate::art::pic("xp4/window/scroll-gripper-vertical-hot", Look::WinXp)),
    ("scroll-gripper-vertical-pressed", crate::art::pic("xp4/window/scroll-gripper-vertical-pressed", Look::WinXp)),
    ("scroll-gripper-vertical-disabled", crate::art::pic("xp4/window/scroll-gripper-vertical-disabled", Look::WinXp)),
    ("scroll-gripper-horizontal-normal", crate::art::pic("xp4/window/scroll-gripper-horizontal-normal", Look::WinXp)),
    ("scroll-gripper-horizontal-hot", crate::art::pic("xp4/window/scroll-gripper-horizontal-hot", Look::WinXp)),
    ("scroll-gripper-horizontal-pressed", crate::art::pic("xp4/window/scroll-gripper-horizontal-pressed", Look::WinXp)),
    ("scroll-gripper-horizontal-disabled", crate::art::pic("xp4/window/scroll-gripper-horizontal-disabled", Look::WinXp)),
    ("scroll-track-vertical-normal", crate::art::pic("xp4/window/scroll-track-vertical-normal", Look::WinXp)),
    ("scroll-track-vertical-hot", crate::art::pic("xp4/window/scroll-track-vertical-hot", Look::WinXp)),
    ("scroll-track-vertical-pressed", crate::art::pic("xp4/window/scroll-track-vertical-pressed", Look::WinXp)),
    ("scroll-track-vertical-disabled", crate::art::pic("xp4/window/scroll-track-vertical-disabled", Look::WinXp)),
    ("scroll-track-horizontal-normal", crate::art::pic("xp4/window/scroll-track-horizontal-normal", Look::WinXp)),
    ("scroll-track-horizontal-hot", crate::art::pic("xp4/window/scroll-track-horizontal-hot", Look::WinXp)),
    ("scroll-track-horizontal-pressed", crate::art::pic("xp4/window/scroll-track-horizontal-pressed", Look::WinXp)),
    ("scroll-track-horizontal-disabled", crate::art::pic("xp4/window/scroll-track-horizontal-disabled", Look::WinXp)),
    ("header-background", crate::art::pic("xp4/window/header-background", Look::WinXp)),
    ("header-item-normal", crate::art::pic("xp4/window/header-item-normal", Look::WinXp)),
    ("header-item-hot", crate::art::pic("xp4/window/header-item-hot", Look::WinXp)),
    ("header-item-pressed", crate::art::pic("xp4/window/header-item-pressed", Look::WinXp)),
    ("tab-top-normal", crate::art::pic("xp4/window/tab-top-normal", Look::WinXp)),
    ("tab-top-hot", crate::art::pic("xp4/window/tab-top-hot", Look::WinXp)),
    ("tab-top-selected", crate::art::pic("xp4/window/tab-top-selected", Look::WinXp)),
    ("tab-top-disabled", crate::art::pic("xp4/window/tab-top-disabled", Look::WinXp)),
    ("tab-top-focused", crate::art::pic("xp4/window/tab-top-focused", Look::WinXp)),
    ("taskpane-header-normal", crate::art::pic("xp4/window/taskpane-header-normal", Look::WinXp)),
    ("taskpane-button-normal-collapse", crate::art::pic("xp4/window/taskpane-button-normal-collapse", Look::WinXp)),
    ("taskpane-button-normal-collapse-hot", crate::art::pic("xp4/window/taskpane-button-normal-collapse-hot", Look::WinXp)),
    ("taskpane-button-normal-expand", crate::art::pic("xp4/window/taskpane-button-normal-expand", Look::WinXp)),
    ("taskpane-button-normal-expand-hot", crate::art::pic("xp4/window/taskpane-button-normal-expand-hot", Look::WinXp)),
];

/// The master's name for `part` in `state` (`None`: the part has no master in that state).
pub fn name(part: Part, state: i32) -> Option<String> {
    use crate::folder::xp_bar::Part as F;
    const FOUR: [&str; 4] = ["normal", "hot", "pressed", "disabled"];
    const TOOLBAR: [Option<&str>; 6] = [None, Some("hot"), Some("pressed"), None, Some("checked"), Some("hot-checked")];
    const WAYS: [&str; 4] = ["up", "down", "left", "right"];
    let s = state.max(0) as usize;
    let active = |s: usize| if s == 0 { "active" } else { "inactive" };
    let eight = |s: usize| if s >= 4 { format!("inactive-{}", FOUR[s % 4]) } else { FOUR[s % 4].to_string() };
    let four = |s: usize| FOUR.get(s).copied();
    let way = |s: usize| WAYS.get(s / 4).map(|w| format!("{w}-{}", FOUR[s % 4]));
    let dir = |v: bool| if v { "vertical" } else { "horizontal" };
    Some(match part {
        Part::Caption => format!("caption-{}", active(s.min(1))),
        Part::Maximized => format!("caption-maximized-{}", active(s.min(1))),
        Part::Left => format!("frame-left-{}", active(s.min(1))),
        Part::Right => format!("frame-right-{}", active(s.min(1))),
        Part::Bottom => format!("frame-bottom-{}", active(s.min(1))),
        Part::Button => format!("caption-button-{}", eight(s.min(7))),
        Part::Close => format!("close-button-{}", eight(s.min(7))),
        Part::Glyph(b, restore) => {
            let g = match (b, restore) {
                (TitleButton::Minimize, _) => "minimize",
                (TitleButton::Maximize, false) => "maximize",
                (TitleButton::Maximize, true) => "restore",
                (TitleButton::Close, _) => "close",
                (TitleButton::Help, _) => "help",
            };
            format!("glyph-{g}-{}", eight(s.min(7)))
        }
        Part::Folder(F::Rebar) => "rebar-background".into(),
        Part::Folder(F::Button) => format!("toolbar-button-{}", (*TOOLBAR.get(s)?)?),
        Part::Folder(F::Split) => format!("toolbar-split-button-{}", (*TOOLBAR.get(s)?)?),
        Part::Folder(F::Dropdown) => format!("toolbar-split-dropdown-{}", (*TOOLBAR.get(s)?)?),
        Part::Folder(F::Glyph) => format!(
            "toolbar-split-arrow-{}",
            ["normal", "hot", "pressed", "disabled", "checked", "hot-checked"].get(s)?
        ),
        // The 24-pixel pictures: only Back (cells 0, 6) and Folders (4, 10) have a master.
        Part::Folder(F::Tools) => match s {
            0 => "toolbar-picture-back-normal".into(),
            6 => "toolbar-picture-back-hot".into(),
            4 => "toolbar-picture-folders-normal".into(),
            10 => "toolbar-picture-folders-hot".into(),
            _ => return None,
        },
        Part::Folder(F::Go) => format!("go-arrow-{}", ["normal", "hot"].get(s)?),
        Part::Folder(F::Throbber) => "throbber".into(),
        Part::Folder(F::Combo) => format!("combo-button-{}", four(s)?),
        Part::Folder(F::ComboGlyph) => format!("combo-arrow-{}", four(s)?),
        Part::ScrollArrow => format!("scroll-arrow-{}", way(s)?),
        Part::ScrollGlyph => format!("scroll-glyph-{}", way(s)?),
        Part::ScrollThumb(v) => format!("scroll-thumb-{}-{}", dir(v), four(s)?),
        Part::ScrollGripper(v) => format!("scroll-gripper-{}-{}", dir(v), four(s)?),
        Part::ScrollTrack(v) => format!("scroll-track-{}-{}", dir(v), four(s)?),
        Part::HeaderBack => "header-background".into(),
        Part::HeaderItem => format!("header-item-{}", ["normal", "hot", "pressed"].get(s)?),
        Part::Tab => format!("tab-top-{}", ["normal", "hot", "selected", "disabled", "focused"].get(s)?),
        Part::TaskHeader => "taskpane-header-normal".into(),
        Part::TaskButton => {
            format!("taskpane-button-normal-{}", ["collapse", "collapse-hot", "expand", "expand-hot"].get(s)?)
        }
        // The kit's Luna skin (`luna_controls`): no masters yet (private/todo.md's masters table).
        Part::Control(_) => return None,
    })
}

/// Whether the toolbar's pictures (Back, Folders) are laid from their masters: the kit's "honest
/// attempt" (group 7). Off: they stay XP's 1x pictures enlarged (see decisions.md).
pub const TOOL_PICTURES: bool = false;

/// The folder window's masters, once the folder program has asked for them (`use_folder_masters`):
/// so that only folders.exe carries them.
static FOLDER: std::sync::OnceLock<&'static [(&'static str, Pic)]> = std::sync::OnceLock::new();

/// Called by the folder program at its start: its window's parts have masters too.
pub fn use_folder_masters() {
    let _ = FOLDER.set(FOLDER_MASTERS);
    // And the caption's small XP picture laid smooth above size 1 (only the folder program's
    // captions show XP's own pictures: the others keep their programs' and their files' size).
    let _ = crate::luna::CAPTION_BIGGER.set(crate::xp_icons::bigger);
}

/// Recording a part needs only the table entry. Decode its pixels on a cache miss in `shrunk`.
fn master_source(part: Part, state: i32) -> Option<Pic> {
    if matches!(part, Part::Folder(crate::folder::xp_bar::Part::Tools)) && !TOOL_PICTURES {
        return None;
    }
    let name = name(part, state)?;
    let folder: &[(&str, Pic)] = FOLDER.get().copied().unwrap_or(&[]);
    MASTERS.iter().chain(folder).find(|(n, _)| *n == name).map(|&(_, pic)| pic)
}

/// A part's 4x master in `state` (straight alpha), `None` without one.
pub fn master(part: Part, state: i32) -> Option<Icon> {
    Some(crate::luna::icon_of(master_source(part, state)?, 4 * one_x_width(part)))
}

/// A part drawn above size 1 from XP's OWN larger pictures of the same drawing rather than from a
/// 4x master (the Start menu icons' rule, `xp4::from_natives`): only the toolbar's Search picture
/// so far (`xp_bar::tool_native`). The picture at `n` square and where it sits against the 1x box
/// (1x pixels), made once and kept.
fn native(part: Part, state: i32, n: i32) -> Option<Placed> {
    if !matches!(part, Part::Folder(crate::folder::xp_bar::Part::Tools)) {
        return None;
    }
    let key = (part, state, n);
    if let Some(p) = NATIVE.with(|s| s.borrow().get(&key).cloned()) {
        return Some(p);
    }
    let p = crate::folder::xp_bar::tool_native(state, n)?;
    NATIVE.with(|s| {
        let mut s = s.borrow_mut();
        if s.len() > 64 {
            s.clear();
        }
        s.insert(key, p.clone());
    });
    Some(p)
}

/// Whether `part` in `state` is drawn from XP's own larger pictures above size 1 (`native`).
fn has_native(part: Part, state: i32) -> bool {
    matches!(part, Part::Folder(crate::folder::xp_bar::Part::Tools)) && crate::folder::xp_bar::has_tool_native(state)
}

/// The 1x width of a part's picture (the masters are 4 times it).
pub fn one_x_width(part: Part) -> i32 {
    use crate::folder::xp_bar::Part as F;
    match part {
        Part::Caption | Part::Maximized => 66,
        Part::Left | Part::Right => 5,
        Part::Bottom => 49,
        Part::Button | Part::Close => 21,
        Part::Glyph(..) => 13,
        Part::Folder(F::Rebar) => 320,
        Part::Folder(F::Button) => 20,
        Part::Folder(F::Split) => 24,
        Part::Folder(F::Dropdown) => 11,
        Part::Folder(F::Glyph) => 5,
        Part::Folder(F::Tools) => 24,
        Part::Folder(F::Go) => 20,
        Part::Folder(F::Throbber) => 22,
        Part::Folder(F::Combo) => 15,
        Part::Folder(F::ComboGlyph) => 10,
        Part::ScrollArrow | Part::ScrollTrack(_) => 17,
        Part::ScrollGlyph => 9,
        Part::ScrollThumb(true) => 15,
        Part::ScrollThumb(false) => 22,
        Part::ScrollGripper(_) => 8,
        Part::HeaderBack => 1,
        Part::HeaderItem | Part::Tab => 18,
        Part::TaskHeader => 186,
        Part::TaskButton => 21,
        Part::Control(name) => crate::luna_controls::TABLE.iter().find(|r| r.name == name).map_or(1, |r| r.width),
    }
}

/// The master for `part`/`state` shrunk by area to `w` x `h`, made once and kept (the caption's
/// see-through made all or nothing, so that its corners are the window's shape, `corner_insets`).
fn shrunk(part: Part, state: i32, w: i32, h: i32) -> Option<Icon> {
    let key = (part, state, w, h);
    if let Some(p) = SHRUNK.with(|s| s.borrow().get(&key).cloned()) {
        return Some(p);
    }
    let mut p = crate::xp4::resample(&master(part, state)?, w, h);
    if part == Part::Caption {
        for px in &mut p.pixels {
            *px = if *px >> 24 >= 128 { *px | 0xFF00_0000 } else { 0 };
        }
    }
    SHRUNK.with(|s| {
        let mut s = s.borrow_mut();
        if s.len() > 512 {
            s.clear();
        }
        s.insert(key, p.clone());
    });
    Some(p)
}

/// The caption's top corners at `scale` in the upscaled way, as screen pixels cut on each row from
/// the window's top (left, right): from the caption's master (a smooth arc, radius 7.5 at 1x), so
/// that the window's shape fits what is drawn. At size 1, in the exact way and for a size the
/// masters are not used at: XP's own cut (`CORNER`) in blocks of the size.
pub fn corner_insets(scale: Scale) -> Vec<(i32, i32)> {
    let blocks = || {
        let mut rows = Vec::new();
        for (y, &inset) in crate::luna::CORNER.iter().enumerate() {
            for _ in scale.at(y as i32)..scale.at(y as i32 + 1) {
                rows.push((scale.at(inset), scale.at(inset)));
            }
        }
        rows
    };
    if scale.quarters() <= 4 || !crate::luna::upscaled() {
        return blocks();
    }
    let (w, h) = (scale.at(66), scale.at(29));
    let Some(m) = shrunk(Part::Caption, 0, w, h) else { return blocks() };
    let (left_m, right_m, top_m) = (scale.at(28), scale.at(35), scale.at(9));
    let mut rows = Vec::new();
    for y in 0..top_m.min(h) {
        let opaque = |x: i32| m.pixels[(y * w + x) as usize] >> 24 != 0;
        let l = (0..left_m).find(|&x| opaque(x)).unwrap_or(left_m);
        let r = (0..right_m).find(|&k| opaque(w - 1 - k)).unwrap_or(right_m);
        if l == 0 && r == 0 {
            break;
        }
        rows.push((l, r));
    }
    rows
}

/// Each covered 1x row can have separate runs, e.g. the left and right frame edges.
/// Merging overlapping runs before painting keeps one original for every covered pixel.
struct Run {
    y: i32,
    left: i32,
    right: i32,
    offset: usize,
}

impl Run {
    fn screen(&self, scale: Scale, big: &Framebuffer) -> Rect {
        let r = scale.rect(Rect::new(self.left, self.y, self.right - self.left, 1));
        meet(r, Rect::new(0, 0, big.width, big.height))
    }
}

struct Coverage {
    runs: Vec<Run>,
    known: Vec<Option<u32>>,
    exact: Vec<u32>,
}

impl Coverage {
    fn capture(big: &Framebuffer, scale: Scale, areas: impl Iterator<Item = Rect>) -> Self {
        let mut runs = Vec::new();
        for r in areas.filter(|r| r.w > 0) {
            runs.extend((r.y..r.bottom()).map(|y| Run { y, left: r.x, right: r.right(), offset: 0 }));
        }
        runs.sort_unstable_by_key(|r| (r.y, r.left));
        runs.dedup_by(|next, prev| {
            if next.y != prev.y || next.left > prev.right {
                return false;
            }
            prev.right = prev.right.max(next.right);
            true
        });

        // Pack each of the two pictures into a single allocation. Scale the absolute
        // endpoints of each run to preserve fractional rounding at both ends.
        let (mut logical, mut screen) = (0, 0);
        for run in &mut runs {
            run.offset = logical;
            logical += (run.right - run.left) as usize;
            let r = run.screen(scale, big);
            screen += (r.w * r.h) as usize;
        }
        let mut exact = Vec::with_capacity(screen);
        for run in &runs {
            let r = run.screen(scale, big);
            if r.w > 0 {
                for y in r.y..r.bottom() {
                    let start = (y * big.width + r.x) as usize;
                    exact.extend_from_slice(&big.pixels[start..start + r.w as usize]);
                }
            }
        }
        Self { runs, known: vec![None; logical], exact }
    }

    /// A clipped operation's row is wholly within a single merged run.
    fn row(&mut self, area: Rect, y: i32) -> &mut [Option<u32>] {
        let i = self.runs.partition_point(|r| (r.y, r.right) <= (y, area.x));
        let run = &self.runs[i];
        debug_assert!(run.y == y && run.left <= area.x && run.right >= area.right());
        let start = run.offset + (area.x - run.left) as usize;
        &mut self.known[start..start + area.w as usize]
    }

    /// Restore text and other pixels painted over the parts, exactly as enlarged.
    fn restore(&self, big: &mut Framebuffer, full: &Framebuffer, scale: Scale) {
        let mut offset = 0;
        for run in &self.runs {
            let r = run.screen(scale, big);
            for x in run.left..run.right {
                if let Some(k) = self.known[run.offset + (x - run.left) as usize]
                    && k != full.get(x, run.y)
                {
                    let start = scale.at(x).max(r.x);
                    let end = scale.at(x + 1).min(r.right());
                    for y in r.y..r.bottom() {
                        for xx in start..end {
                            big.set(xx, y, self.exact[offset + ((y - r.y) * r.w + xx - r.x) as usize]);
                        }
                    }
                }
            }
            offset += (r.w * r.h) as usize;
        }
    }
}

/// Above size 1 in the "upscaled" way: every part noted at 1x (`ops`, in the order laid; their
/// places in `full`, the window's whole 1x picture) laid again over `big` (`full` enlarged) from
/// its master at the size. Parts without a master stay as enlarged; every 1x pixel the parts do not
/// explain stays as the EXACT way enlarged it.
pub fn lay_masters(big: &mut Framebuffer, full: &Framebuffer, ops: &[Op], scale: Scale) {
    if scale.quarters() <= 4 || !crate::luna::upscaled() || ops.is_empty() {
        return;
    }
    let whole = Rect::new(0, 0, full.width, full.height);
    let areas = ops.iter().map(|op| meet(meet(op.rect, op.clip), whole));
    let mut coverage = Coverage::capture(big, scale, areas);
    paint_masters(big, full, ops, scale, &mut coverage);
    coverage.restore(big, full, scale);
}

fn paint_masters(big: &mut Framebuffer, full: &Framebuffer, ops: &[Op], scale: Scale, coverage: &mut Coverage) {
    let whole = Rect::new(0, 0, full.width, full.height);
    for op in ops {
        let area = meet(meet(op.rect, op.clip), whole);
        if area.w <= 0 || area.h <= 0 {
            continue;
        }
        let sh = op.pic.height / op.states.max(1);
        let (mw, mh) = (scale.at(op.pic.width), scale.at(sh));
        let from_native = if mw == mh { native(op.part, op.state, mw) } else { None };
        let (m, nudge) = match from_native {
            Some(found) => found,
            None => match shrunk(op.part, op.state, mw, mh) {
                Some(m) => (m, (0, 0)),
                None => continue,
            },
        };
        // The part at 1x over what was under it.
        let mut one = op.under.clone();
        if let Some(k) = op.dropped {
            one = without_rows(&op.pic, op.states, op.state, op.margins, op.rect.w, op.rect.h, op.rect.h + 1, k..k + 1);
        } else if op.icon {
            one.draw_icon(&one_state(&op.pic, op.states, op.state), 0, 0);
        } else {
            crate::xp::paint_part(
                &mut one,
                &op.pic,
                op.states,
                op.state,
                op.margins,
                Rect::new(0, 0, op.rect.w, op.rect.h),
                false,
            );
        }
        // What lies under it, where the parts laid before do not already show it.
        for y in area.y..area.bottom() {
            for (x, known) in (area.x..area.right()).zip(coverage.row(area, y)) {
                let u = op.under.get(x - op.rect.x, y - op.rect.y);
                if *known != Some(u) {
                    big.fill(scale.rect(Rect::new(x, y, 1, 1)), u | 0xFF00_0000);
                }
                *known = Some(one.get(x - op.rect.x, y - op.rect.y));
            }
        }
        if nudge != (0, 0) {
            // XP's own larger picture, its drawing placed as the 1x one (`native`): laid over what
            // is there now (the box's 1x background, and below or beside it the window), where the
            // part may show.
            let moved = Rect::new(op.rect.x + nudge.0, op.rect.y + nudge.1, op.rect.w, op.rect.h);
            let r = scale.rect(moved);
            let c = scale.rect(meet(meet(moved, op.clip), whole));
            let mut patch = Framebuffer::new(r.w, r.h, 0);
            patch.blit_part(big, r, 0, 0);
            crate::xp::paint_part(&mut patch, &m, 1, 0, (0, 0, 0, 0), Rect::new(0, 0, r.w, r.h), false);
            for y in c.y.max(0)..c.bottom().min(big.height) {
                for x in c.x.max(0)..c.right().min(big.width) {
                    big.set(x, y, patch.get(x - r.x, y - r.y));
                }
            }
            continue;
        }
        // The master at the size, by the theme rule with the margins times the size.
        let r = scale.rect(op.rect);
        let c = scale.rect(area);
        let mut patch = Framebuffer::new(r.w, r.h, 0);
        patch.blit_part(big, r, 0, 0);
        let k = |v: i32| scale.at(v);
        let (ml, mr, mt, mb) = op.margins;
        if let Some(d) = op.dropped {
            let tall = scale.at(op.rect.y + op.rect.h + 1) - r.y;
            let cut = scale.at(op.rect.y + d) - r.y..scale.at(op.rect.y + d + 1) - r.y;
            patch = without_rows(&m, 1, 0, (k(ml), k(mr), k(mt), k(mb)), r.w, r.h, tall, cut);
        } else {
            crate::xp::paint_part(&mut patch, &m, 1, 0, (k(ml), k(mr), k(mt), k(mb)), Rect::new(0, 0, r.w, r.h), false);
        }
        if op.part == Part::Caption {
            // The cut corners: nothing there (the window's shape leaves them out).
            for (y, (l, rt)) in corner_insets(scale).into_iter().enumerate() {
                for x in (0..l).chain(r.w - rt..r.w) {
                    patch.set(x, y as i32, 0);
                }
            }
        }
        for y in c.y.max(0)..c.bottom().min(big.height) {
            for x in c.x.max(0)..c.right().min(big.width) {
                big.set(x, y, patch.get(x - r.x, y - r.y));
            }
        }
        if op.part == Part::Caption {
            // XP's own cut corners at 1x are the window's shape, not something over the caption.
            for (y, &inset) in crate::luna::CORNER.iter().enumerate() {
                for x in (0..inset).chain(op.rect.w - inset..op.rect.w) {
                    let (px, py) = (op.rect.x + x, op.rect.y + y as i32);
                    if area.contains(px, py) {
                        coverage.row(area, py)[(px - area.x) as usize] = Some(full.get(px, py));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder::xp_bar::Part as F;

    /// Every part and state the windows lay, with its 1x picture's states.
    pub(crate) fn every_part() -> Vec<(Part, i32)> {
        let mut all = vec![
            (Part::Caption, 2),
            (Part::Maximized, 2),
            (Part::Left, 2),
            (Part::Right, 2),
            (Part::Bottom, 2),
            (Part::Button, 8),
            (Part::Close, 8),
        ];
        for b in [TitleButton::Minimize, TitleButton::Maximize, TitleButton::Close, TitleButton::Help] {
            all.push((Part::Glyph(b, false), 8));
        }
        all.push((Part::Glyph(TitleButton::Maximize, true), 8));
        for (p, n) in [
            (F::Rebar, 1),
            (F::Button, 6),
            (F::Split, 6),
            (F::Dropdown, 6),
            (F::Glyph, 6),
            (F::Go, 2),
            (F::Throbber, 1),
            (F::Combo, 4),
            (F::ComboGlyph, 4),
        ] {
            all.push((Part::Folder(p), n));
        }
        all.extend([
            (Part::ScrollArrow, 16),
            (Part::ScrollGlyph, 16),
            (Part::HeaderBack, 1),
            (Part::HeaderItem, 3),
            (Part::Tab, 5),
            (Part::TaskHeader, 1),
            (Part::TaskButton, 4),
        ]);
        for v in [true, false] {
            all.extend([(Part::ScrollThumb(v), 4), (Part::ScrollGripper(v), 4), (Part::ScrollTrack(v), 4)]);
        }
        all
    }

    /// The 1x picture each part is laid from (its height over its states is the 1x part's height).
    fn one_x(part: Part) -> Icon {
        match part {
            Part::Folder(p) => crate::folder::xp_bar::picture(p),
            Part::ScrollArrow
            | Part::ScrollGlyph
            | Part::ScrollThumb(_)
            | Part::ScrollGripper(_)
            | Part::ScrollTrack(_) => crate::luna_scroll::picture(part),
            Part::HeaderBack | Part::HeaderItem => crate::folder::xp_files::picture(part),
            Part::Tab => crate::folder::tabs::xp_tab_picture(),
            Part::TaskHeader | Part::TaskButton => crate::folder::xp_tasks::picture(part),
            _ => crate::luna::picture(part),
        }
    }

    /// Every master the code asks for exists and is exactly 4 times its part (the kit's promise).
    #[test]
    fn every_master_is_four_times_its_part() {
        let mut found = 0;
        for (part, states) in every_part() {
            let pic = one_x(part);
            assert_eq!(pic.width, one_x_width(part), "{part:?}'s 1x width");
            let sh = pic.height / states;
            for state in 0..states {
                let Some(name) = name(part, state) else { continue };
                let Some((_, bytes)) = MASTERS.iter().chain(FOLDER_MASTERS).find(|(n, _)| *n == name) else {
                    panic!("no master {name}")
                };
                assert_eq!(bytes.len() as i32, 16 * pic.width * sh * 4, "{name} is not 4 times {}x{sh}", pic.width);
                found += 1;
            }
        }
        // Back and Folders' pictures are in art but not laid (`TOOL_PICTURES`).
        assert_eq!(found + 4, MASTERS.len() + FOLDER_MASTERS.len(), "every master is asked for");
    }

    #[test]
    fn presence_checks_match_the_pictures() {
        for (part, states) in every_part() {
            for state in 0..states {
                assert_eq!(master_source(part, state).is_some(), master(part, state).is_some());
            }
        }
        let tools = Part::Folder(F::Tools);
        for state in -1..=24 {
            assert_eq!(has_native(tools, state), native(tools, state, 48).is_some());
        }
    }

    #[test]
    fn coverage_of_a_frame_leaves_the_client_area_alone() {
        let big = Framebuffer::new(3840, 2160, 0);
        let areas = [
            Rect::new(0, 0, 1920, 30),
            Rect::new(1893, 6, 21, 21), // a button already inside the caption
            Rect::new(0, 30, 4, 1046),
            Rect::new(1916, 30, 4, 1046),
            Rect::new(0, 1076, 1920, 4),
        ];
        let coverage = Coverage::capture(&big, Scale::whole(2), areas.into_iter());
        let covered = 1920 * 34 + 8 * 1046;
        assert_eq!(coverage.known.len(), covered);
        assert_eq!(coverage.exact.len(), covered * 4);
        assert_eq!(coverage.runs.len(), 34 + 2 * 1046);
    }

    #[test]
    fn sparse_replay_matches_whole_window_coverage() {
        use crate::luna::{Kind, Record};
        use crate::scale::Way;
        use crate::window::ButtonLook;

        let mut full = Framebuffer::new(141, 87, 0xffaf_bfaa);
        let rec = Record {
            kind: Kind::Fixed,
            title: "Test".into(),
            icon: None,
            active: true,
            buttons: vec![ButtonLook { button: TitleButton::Close, rect: Rect::default(), pressed: false, enabled: true }],
            size: (141, 80),
            menu_bar: None,
        };
        let font = crate::text::stored("Tahoma", 11, false).unwrap();
        let mut ops = crate::luna::paint(&mut full, &rec, Some(TitleButton::Close), &font);
        let tools = Part::Folder(F::Tools);
        let (_, clipped) = parts(true, || {
            within((0, 0), Some(Rect::new(11, 39, 54, 16)), || {
                lay_icon_part(&mut full, tools, &one_x(tools), 12, 3, 8, 33);
                lay_part(&mut full, Part::Button, &one_x(Part::Button), 8, 2, (5, 5, 5, 5), Rect::new(27, 37, 21, 21));
            });
        });
        assert_eq!(clipped.len(), 2);
        ops.extend(clipped);
        full.hline(1, 45, 104, 0xff00_0000);
        full.vline(32, 1, 86, 0xff33_2211);

        for q in [5, 6, 7, 8, 11, 16] {
            for way in [Way::Nearest, Way::Even, Way::EvenLight, Way::Smooth] {
                let scale = Scale::from_quarters(q).with_way(way);
                let exact = scale.enlarge(&full);
                let mut result = exact.clone();
                lay_masters(&mut result, &full, &ops, scale);

                // Reference path: one continuous row across the entire window, and a
                // complete copy of the enlarged picture indexed by screen coordinates.
                let mut expected = exact.clone();
                let whole = Rect::new(0, 0, full.width, full.height);
                let mut dense = Coverage::capture(&exact, scale, std::iter::once(whole));
                paint_masters(&mut expected, &full, &ops, scale, &mut dense);
                for y in 0..full.height {
                    for x in 0..full.width {
                        if let Some(color) = dense.known[(y * full.width + x) as usize]
                            && color != full.get(x, y)
                        {
                            let r = scale.rect(Rect::new(x, y, 1, 1));
                            expected.blit_part(&exact, r, r.x, r.y);
                        }
                    }
                }
                assert!(result.pixels == expected.pixels, "{q} quarters, {way:?}");
            }
        }
    }

    /// The masters' corner fits XP's at 1x in spirit: a smooth arc of radius about 7.5 at 2 (15
    /// screen pixels), never the 1x stair in blocks.
    #[test]
    fn the_corner_is_a_smooth_arc_above_size_1() {
        crate::luna::set_upscaled(true);
        let one = corner_insets(Scale::whole(1));
        assert_eq!(one.iter().map(|r| r.0).collect::<Vec<_>>(), vec![5, 3, 2, 1, 1]);
        let two = corner_insets(Scale::whole(2));
        let left: Vec<i32> = two.iter().map(|r| r.0).collect();
        assert!(left.len() >= 8 && left.len() <= 12, "{left:?}");
        assert!(left.windows(2).all(|w| w[0] >= w[1]), "{left:?}");
        assert!(left[0] >= 8 && left[0] <= 11, "{left:?}");
        // Not the stair of 2x2 blocks: some row steps by one.
        assert!(left.windows(2).any(|w| w[0] - w[1] == 1), "{left:?}");
    }
}

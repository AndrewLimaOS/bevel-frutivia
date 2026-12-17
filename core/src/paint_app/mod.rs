//! Paint, as Windows 98's MSPAINT.EXE 5.00.1740.1 (decisions.md, "Paint"; every number measured on
//! the owner's Windows 98 Reference PC: `private/probes/paint/notes.md`). The window and its parts
//! are a kit `Form`: the frame, title bar and menu bar (`core::window`), the tool box with its 16
//! tools and the options box under them, the workspace (Windows' sunken client edge, the grey of
//! COLOR_APPWORKSPACE) with the canvas, its handles and scroll bars, the color box and the status
//! bar. `paint_app`, not `paint`: `core::paint` is Bevel95's shared painting of bars and menus.
//!
//! Coordinates: the form is the whole window (as Solitaire's); the client area starts under the
//! menu bar (`Layout::client`), and the tool box, color box and status bar are laid out in it as
//! MFC's dock bars were.

pub mod art;
pub mod bmp;
pub mod dialogs;
pub mod file;
pub mod menus;
pub mod picture;
pub mod question;
pub mod select;
pub mod settings;
pub mod text_tool;
pub mod tools;
pub mod undo;

use crate::fb::{Framebuffer, Icon, Rect};
use crate::kit::{self, Button, Effect, Form, Key, Mods, Pointer, Press};
use crate::paint::Menu;
use crate::text::Fonts;
use crate::theme::{Era, Theme};
use crate::window::{self, TitleButton, TitleLook};
pub use menus::Command;
use picture::Picture;

/// The window of a first start, at the screen's top-left corner (98's, measured).
pub const FIRST_WINDOW: (i32, i32) = (275, 400);
/// A new picture before any was made (98, 2000 and XP; 95 used the screen's size).
pub const PICTURE_SIZE: (i32, i32) = (400, 300);

/// 95's status bar pictures (`art/src/paint.rs`).
const POSITION_95: &crate::art::Rows = crate::art::rows("paint/status-position-95", crate::art::ANY);
const SIZE_95: &crate::art::Rows = crate::art::rows("paint/status-size-95", crate::art::ANY);

/// The dark edge of Paint's own drawn parts (its tool buttons and color box): black in
/// 2000 as in 98 (MFC draws them so: `win2000-truecolor-paint-first-start`), not 2000's 404040 dark
/// shadow, which Windows' own scroll bars, frame and the workspace's client edge keep; black under XP
/// too, not XP's 716F64 (the color wells of `winxp-truecolor-paint-first-start`).
fn mfc_dark(c: &crate::theme::Colors, era: Era) -> u32 {
    if era == Era::Win2000 { 0xFF00_0000 } else { c.dark_shadow }
}

/// The first window in `edition` (the classic picture's size): 275 x 400; XP's whole window is 275 x 410
/// (`winxp-truecolor-paint-first-start`), so 402 under the 8 rows XP's caption adds.
pub fn first_window(edition: crate::notepad::Edition) -> (i32, i32) {
    if edition == crate::notepad::Edition::WinXp { (275, 402) } else { FIRST_WINDOW }
}
/// The smallest the window can be made (Windows' minimum tracking size).
pub const MIN_SIZE: (i32, i32) = (112, 27);

const TOOL_BOX_W: i32 = 57;
const COLOR_BOX_H: i32 = 49;
const STATUS_H: i32 = 23;
/// The workspace's margin around the canvas (the handles stand in it).
const MARGIN: i32 = 3;
const BAR: i32 = 16;
/// XP's themed scroll bars (`winxp-truecolor-paint-first-start`: the corner 17 x 17).
const XP_BAR: i32 = 17;
/// The status bar's position and size panes.
const PANE_W: i32 = 117;
const DEFAULT_HELP: &str = "For Help, click Help Topics on the Help Menu.";
/// The text toolbar's size (Bevel95's layout of 98's "Fonts" toolbar's controls).
const TEXT_BAR: (i32, i32) = (245, 46);

/// The 28 colors of the color box: the top row, then the bottom row (98's, measured).
pub const PALETTE: [u32; 28] = [
    0x000000, 0x808080, 0x800000, 0x808000, 0x008000, 0x008080, 0x000080, 0x800080, 0x808040, 0x004040, 0x0080FF, 0x004080,
    0x4000FF, 0x804000, 0xFFFFFF, 0xC0C0C0, 0xFF0000, 0xFFFF00, 0x00FF00, 0x00FFFF, 0x0000FF, 0xFF00FF, 0xFFFF80, 0x00FF80,
    0x80FFFF, 0x8080FF, 0xFF0080, 0xFF8040,
];

/// The color box's 28 colors in `edition`: XP's thirteenth is 8000FF where the others have 4000FF
/// (`winxp-truecolor-paint-first-start`).
pub fn palette(edition: crate::notepad::Edition) -> [u32; 28] {
    let mut p = PALETTE;
    if edition == crate::notepad::Edition::WinXp {
        p[12] = 0x8000FF;
    }
    p
}

/// The tools, in the tool box's order (row by row, left then right), which is the tool strip's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    FreeSelect,
    Select,
    Eraser,
    Fill,
    Pick,
    Magnifier,
    Pencil,
    Brush,
    Airbrush,
    Text,
    Line,
    Curve,
    Rectangle,
    Polygon,
    Ellipse,
    RoundRect,
}

impl Tool {
    pub const ALL: [Tool; 16] = [
        Tool::FreeSelect,
        Tool::Select,
        Tool::Eraser,
        Tool::Fill,
        Tool::Pick,
        Tool::Magnifier,
        Tool::Pencil,
        Tool::Brush,
        Tool::Airbrush,
        Tool::Text,
        Tool::Line,
        Tool::Curve,
        Tool::Rectangle,
        Tool::Polygon,
        Tool::Ellipse,
        Tool::RoundRect,
    ];

    pub fn index(self) -> usize {
        Tool::ALL.iter().position(|&t| t == self).unwrap_or(0)
    }

    /// The status bar's text while the pointer is on its button (98's strings 620 to 644).
    pub fn help(self) -> &'static str {
        match self {
            Tool::FreeSelect => "Selects a free-form part of the picture to move, copy, or edit.",
            Tool::Select => "Selects a rectangular part of the picture to move, copy, or edit.",
            Tool::Eraser => "Erases a portion of the picture, using the selected eraser shape.",
            Tool::Fill => "Fills an area with the current drawing color.",
            Tool::Pick => "Picks up a color from the picture for drawing.",
            Tool::Magnifier => "Changes the magnification.",
            Tool::Pencil => "Draws a free-form line one pixel wide.",
            Tool::Brush => "Draws using a brush with the selected shape and size.",
            Tool::Airbrush => "Draws using an airbrush of the selected size.",
            Tool::Text => "Inserts text into the picture.",
            Tool::Line => "Draws a straight line with the selected line width.",
            Tool::Curve => "Draws a curved line with the selected line width.",
            Tool::Rectangle => "Draws a rectangle with the selected fill style.",
            Tool::Polygon => "Draws a polygon with the selected fill style.",
            Tool::Ellipse => "Draws an ellipse with the selected fill style.",
            Tool::RoundRect => "Draws a rounded rectangle with the selected fill style.",
        }
    }

    /// What its options box offers.
    pub fn options(self) -> OptionKind {
        match self {
            Tool::FreeSelect | Tool::Select | Tool::Text => OptionKind::Opaque,
            Tool::Eraser => OptionKind::Eraser,
            Tool::Magnifier => OptionKind::Zoom,
            Tool::Brush => OptionKind::Brush,
            Tool::Airbrush => OptionKind::Airbrush,
            Tool::Line | Tool::Curve => OptionKind::Width,
            Tool::Rectangle | Tool::Polygon | Tool::Ellipse | Tool::RoundRect => OptionKind::Fill,
            Tool::Fill | Tool::Pick | Tool::Pencil => OptionKind::Nothing,
        }
    }
}

/// The kinds of options box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionKind {
    Nothing,
    Opaque,
    Eraser,
    Zoom,
    Brush,
    Airbrush,
    Width,
    Fill,
}

/// The choices of the options boxes (98's defaults).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// 0..4: 4, 6, 8, 10 pixels.
    pub eraser: usize,
    /// 0..12: round 7, 4, 1; square 8, 5, 2; '/' 8, 5, 2; '\' 8, 5, 2.
    pub brush: usize,
    /// 0..3: small, medium, large.
    pub airbrush: usize,
    /// 0..5: lines 1 to 5 wide (also the shapes' outline).
    pub width: usize,
    /// 0..3: outline, outline and fill, fill.
    pub fill: usize,
    pub opaque: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options { eraser: 2, brush: 1, airbrush: 0, width: 0, fill: 0, opaque: true }
    }
}

/// The zoom levels the Magnifier's box offers.
pub const ZOOMS: [i32; 4] = [1, 2, 6, 8];

/// Which way a scroll bar goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    H,
    V,
}

/// The parts of a scroll bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollPart {
    Back,
    Forward,
    PageBack,
    PageForward,
    Thumb,
}

/// The canvas's handles, of which the right, the bottom and the corner resize it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    Right,
    Bottom,
    Corner,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Icon,
    Minimize,
    Maximize,
    Close,
    Menu(usize),
    TitleMenu,
    KeyMenu,
    Ask(Command),
    Tool(usize),
    Option(usize),
    Color(usize),
    Canvas,
    Handle(Handle),
    Scroll(Axis, ScrollPart),
    /// The text toolbar: 0 the size box, 1 Bold, 2 Italic, 3 Underline, 4.. the size list's rows.
    TextBar(usize),
}

/// Where the window's parts are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    pub client: Rect,
    pub tool_box: Option<Rect>,
    pub color_box: Option<Rect>,
    pub status: Option<Rect>,
    /// The workspace's sunken box.
    pub work: Rect,
    /// What of the picture's area shows (inside the box, beside the scroll bars).
    pub view: Rect,
    pub hbar: Option<Rect>,
    pub vbar: Option<Rect>,
    /// XP's Paint (`winxp-truecolor-paint-first-start`): the tool box one pixel narrower, its buttons
    /// one left and five lower, the options box seven lower, the scroll bars 17 wide.
    pub xp: bool,
}

impl Layout {
    /// Lays out a window of `size` showing a content (the picture at its zoom and the margins) of
    /// `content` (`xp`: XP's Paint).
    pub fn new(size: (i32, i32), maximized: bool, shown: (bool, bool, bool), content: (i32, i32), xp: bool) -> Layout {
        let bar = if xp { XP_BAR } else { BAR };
        let tool_box_w = TOOL_BOX_W - i32::from(xp);
        let f = window::sizable_border(maximized);
        let top = f + window::CLIENT_Y_WITH_MENU - window::FRAME;
        let client = Rect::new(f, top, (size.0 - 2 * f).max(0), (size.1 - f - top).max(0));
        let (tools, colors, status) = shown;
        let mut bottom = client.bottom();
        let status = status.then(|| {
            bottom -= STATUS_H;
            Rect::new(client.x, bottom, client.w, STATUS_H)
        });
        let color_box = colors.then(|| {
            bottom -= COLOR_BOX_H;
            Rect::new(client.x, bottom, client.w, COLOR_BOX_H)
        });
        let left = client.x + if tools { tool_box_w } else { 0 };
        let tool_box = tools.then(|| Rect::new(client.x, client.y, tool_box_w, (bottom - client.y).max(0)));
        let work = Rect::new(left, client.y, (client.right() - left).max(0), (bottom - client.y).max(0));
        let inner = work.inset(2, 2, 2, 2);
        let (mut need_h, mut need_v) = (content.0 > inner.w, content.1 > inner.h);
        if need_h && !need_v {
            need_v = content.1 > inner.h - bar;
        }
        if need_v && !need_h {
            need_h = content.0 > inner.w - bar;
        }
        let vw = (inner.w - if need_v { bar } else { 0 }).max(0);
        let vh = (inner.h - if need_h { bar } else { 0 }).max(0);
        let view = Rect::new(inner.x, inner.y, vw, vh);
        Layout {
            client,
            tool_box,
            color_box,
            status,
            work,
            view,
            hbar: need_h.then(|| Rect::new(inner.x, inner.y + vh, vw, bar)),
            vbar: need_v.then(|| Rect::new(inner.x + vw, inner.y, bar, vh)),
            xp,
        }
    }

    /// The scroll bars' width (XP's 17, the classic 16).
    pub fn bar(&self) -> i32 {
        if self.xp { XP_BAR } else { BAR }
    }

    /// Tool button `i`'s place (25 x 25, two columns; XP's one left and five lower).
    pub fn tool(&self, i: usize) -> Option<Rect> {
        let b = self.tool_box?;
        let (dx, dy) = if self.xp { (3, 5) } else { (4, 0) };
        Some(Rect::new(b.x + dx + 25 * (i as i32 % 2), b.y + dy + 25 * (i as i32 / 2), 25, 25))
    }

    /// The options box under the tools (its choices' area: XP's sunken edge reaches one further
    /// left, `paint_options`).
    pub fn options(&self) -> Option<Rect> {
        let y = if self.xp { 210 } else { 203 };
        self.tool_box.map(|b| Rect::new(b.x + 8, b.y + y, 41, 66))
    }

    /// Color cell `i` of the 28.
    pub fn color(&self, i: usize) -> Option<Rect> {
        let b = self.color_box?;
        Some(Rect::new(b.x + 31 + 16 * (i as i32 % 14), b.y + 7 + 16 * (i as i32 / 14), 16, 16))
    }

    /// The status bar's panes (help text, the pointer's position, a size), each cut at the
    /// window's edge; the first is a quarter of the screen wide at least (MFC's rule).
    pub fn panes(&self, screen_w: i32) -> Vec<Rect> {
        let Some(s) = self.status else { return Vec::new() };
        let first = (s.w - 2 * (PANE_W + 2)).max(screen_w / 4 + 6);
        let mut x = s.x;
        let mut out = Vec::new();
        for w in [first, PANE_W, PANE_W] {
            if x < s.right() {
                out.push(Rect::new(x, s.y + 2, w.min(s.right() - x), s.h - 2));
            }
            x += w + 2;
        }
        out
    }
}

/// A scroll bar's thumb (Windows' rule: as long as its track times the share shown, rounded; at
/// least 8) for a content `total` long of which `page` shows from `pos`.
fn thumb(track: Rect, axis: Axis, total: i32, page: i32, pos: i32) -> Rect {
    let len_track = if axis == Axis::H { track.w } else { track.h };
    let len = ((len_track * page + total / 2) / total.max(1)).max(8).min(len_track);
    let range = (total - page).max(1);
    let at = ((len_track - len) * pos + range / 2) / range;
    match axis {
        Axis::H => Rect::new(track.x + at, track.y, len, track.h),
        Axis::V => Rect::new(track.x, track.y + at, track.w, len),
    }
}

/// The menu bar's titles: which is chosen or under the pointer, and the keyboard's part.
#[derive(Clone, Debug, Default)]
struct Titles {
    rects: Vec<Rect>,
    hot: Option<usize>,
    chosen: Option<usize>,
    open: bool,
    keyboard: bool,
    keys: bool,
}

/// What a drag on the window is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drag {
    /// A canvas handle: the picture's new size shown as an outline until the release.
    Resize(Handle, (i32, i32)),
    /// A scroll bar's thumb, grabbed at `grab` with the scroll position `from`.
    Thumb(Axis, i32, i32),
}

/// What a drag with a drawing tool draws.
#[derive(Clone, Debug)]
enum Draw {
    /// A pen along the mouse's path (Pencil, Brush, Eraser).
    Pen(tools::Pen),
    /// The Color Eraser: only the foreground color's pixels become the background color.
    ColorErase(tools::Pen),
    /// A line this wide from the start to the pointer, drawn afresh at every move.
    Line(i32),
    /// A shape whose box runs from the start to the pointer, drawn afresh at every move.
    Shape(tools::Shape),
    /// The Airbrush: random dots in a disc of this diameter, these many at each sample or tick,
    /// these many more the first time (the click's burst), the random sequence's state.
    Spray(i32, u32, u32, u32),
}

/// What a drag of a Select tool does.
#[derive(Clone, Debug)]
enum SelDrag {
    /// A rectangle dragged out from its first corner to the pointer (picture pixels).
    Make((i32, i32), (i32, i32)),
    /// A free-form loop being drawn.
    Free(Vec<(i32, i32)>),
    /// The selection moved: grabbed at this picture point with its corner there; Ctrl held at the
    /// press (a copy); lifted yet.
    Move((i32, i32), (i32, i32), bool),
    /// One of its handles dragged.
    Stretch((i32, i32)),
}

/// What a drag of the Text tool does.
#[derive(Clone, Copy, Debug)]
enum TextDrag {
    /// A new box dragged out from its first corner to the pointer.
    Make((i32, i32), (i32, i32)),
    /// The box moved by its edge: grabbed at this picture point with its corner there.
    Move((i32, i32), (i32, i32)),
    /// One of its handles dragged.
    Resize((i32, i32)),
}

/// A Polygon or a Curve, built over several clicks (notes §4.9, §4.12).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MultiKind {
    Polygon,
    Curve,
}

/// A Polygon's corners so far, or a Curve's start, end and bends: the picture before it, its
/// colors and line width, and whether the button is down on its newest point.
#[derive(Clone, Debug)]
struct Multi {
    kind: MultiKind,
    points: Vec<(i32, i32)>,
    before: Picture,
    color: u32,
    inside: u32,
    width: i32,
    shown: Rect,
    held: bool,
}

/// A drag of a drawing tool: what it draws, its colors (the line's and the inside's), which
/// button, where it started and is now, the picture before it (for Undo and for drawing a line
/// or shape afresh), what it changed, and the line's or shape's last place.
#[derive(Clone, Debug)]
struct Stroke {
    draw: Draw,
    color: u32,
    inside: u32,
    right: bool,
    start: (i32, i32),
    last: (i32, i32),
    before: Picture,
    changed: Rect,
    shown: Rect,
}

pub struct PaintWindow {
    pub era: Era,
    /// Which Windows' Paint this is (the look; XP's under the XP style: `set_look`).
    pub edition: crate::notepad::Edition,
    pub picture: Picture,
    /// The file's name as the title shows it ("untitled" until saved).
    pub name: String,
    pub tool: Tool,
    pub options: Options,
    pub fg: u32,
    pub bg: u32,
    pub zoom: i32,
    pub grid: bool,
    pub scroll: (i32, i32),
    pub tool_box: bool,
    pub color_box: bool,
    pub status_bar: bool,
    /// The screen's width at 1x (the status bar's first pane is a quarter of it at least).
    pub screen_w: i32,
    /// The text the status bar shows for the highlighted menu entry.
    pub menu_help: Option<&'static str>,
    pub recent: Vec<String>,
    /// Undo and Repeat (many steps: `undo`).
    pub history: undo::History,
    /// The picture's file, once opened or saved (its full path).
    pub path: Option<String>,
    /// `history.changes()` when the picture was last new, opened or saved.
    saved_changes: u64,
    /// Save may write into `path` (a 24-bit bitmap, or a file Paint saved itself).
    writable: bool,
    /// The print size Save writes into the bitmap's header (pixels per meter): a picture opened
    /// from a bitmap keeps that file's own (`files.rs` sets it after `opened`); a new picture, or
    /// one opened from another kind of file, gets 96 dpi (an outside audit of 2026-12-03: Save
    /// always wrote 96 dpi and so changed a bitmap's print size).
    pub resolution: bmp::Resolution,
    size: (i32, i32),
    maximized: bool,
    active: bool,
    pressed: Option<Part>,
    titles: Titles,
    layout: Layout,
    /// The tool button under the pointer (its help shows in the status bar).
    hover_tool: Option<usize>,
    /// The pointer's place on the picture, while it is over it.
    pointer_at: Option<(i32, i32)>,
    drag: Option<Drag>,
    /// The Pencil's or the Brush's stroke while a button is held.
    stroke: Option<Stroke>,
    /// A Polygon or Curve being built.
    multi: Option<Multi>,
    /// The Airbrush's random sequence goes on from stroke to stroke.
    spray_seed: u32,
    /// The Magnifier's box under the pointer (picture pixels): what a click would show at 4x.
    magnify: Option<Rect>,
    /// The Select tools' selection, standing or floating.
    pub selection: Option<select::Selection>,
    /// What Cut or Copy took last (Paint's own; the Windows side also puts it on the clipboard).
    pub clip: Option<Picture>,
    /// A drag of a Select tool.
    sel_drag: Option<SelDrag>,
    /// Ctrl as it was at the last press (a Ctrl drag of a selection copies it).
    ctrl: bool,
    /// The Text tool's box while it is being typed in.
    pub text: Option<text_tool::TextBox>,
    /// The text's size, Bold and Underline (the text toolbar).
    pub text_style: text_tool::Style,
    /// View > Text Toolbar: the toolbar shows while a text box is open.
    pub text_toolbar: bool,
    /// A drag of the Text tool: a new box, the box moved or resized.
    text_drag: Option<TextDrag>,
    /// The toolbar's size list is open.
    size_list: bool,
    /// Whether the clipboard holds a picture (set by the Windows side before a menu opens): Edit's
    /// Paste is grey without one, as every Paint showed it.
    pub clipboard_has_picture: bool,
    /// The only parts the last event changed, when it knows them (Form::take_dirty).
    dirty: Option<Vec<Rect>>,
    icon: Icon,
    title: String,
}

impl PaintWindow {
    pub fn new(era: Era, picture_size: (i32, i32)) -> PaintWindow {
        let mut w = PaintWindow {
            era,
            edition: crate::notepad::Edition::of(era, false),
            picture: Picture::new(picture_size.0, picture_size.1, 0xFFFFFF),
            name: "untitled".into(),
            tool: Tool::Pencil,
            options: Options::default(),
            fg: 0x000000,
            bg: 0xFFFFFF,
            zoom: 1,
            grid: false,
            scroll: (0, 0),
            tool_box: true,
            color_box: true,
            status_bar: true,
            screen_w: 800,
            menu_help: None,
            recent: Vec::new(),
            history: undo::History::default(),
            path: None,
            saved_changes: 0,
            writable: false,
            resolution: bmp::Resolution::DEFAULT,
            size: FIRST_WINDOW,
            maximized: false,
            active: true,
            pressed: None,
            titles: Titles::default(),
            layout: Layout::default(),
            hover_tool: None,
            pointer_at: None,
            drag: None,
            stroke: None,
            multi: None,
            spray_seed: 0x2545_F491,
            magnify: None,
            selection: None,
            clip: None,
            sel_drag: None,
            ctrl: false,
            text: None,
            text_style: text_tool::Style::default(),
            text_toolbar: true,
            text_drag: None,
            size_list: false,
            clipboard_has_picture: true,
            dirty: None,
            icon: art::window_icon_in(era, 16),
            title: String::new(),
        };
        w.relayout();
        w
    }

    pub fn set_size(&mut self, size: (i32, i32), maximized: bool) {
        self.size = size;
        self.maximized = maximized;
        self.relayout();
    }

    pub fn set_era(&mut self, era: Era) {
        self.set_look(era, false);
    }

    /// The look `era`, `xp` under XP's style: which Windows' Paint shows (its menus, keys, pictures).
    pub fn set_look(&mut self, era: Era, xp: bool) {
        self.era = era;
        let edition = crate::notepad::Edition::of(era, xp);
        if edition != self.edition {
            self.edition = edition;
            self.icon = art::window_icon_in(era, 16);
            self.leave_menus();
            self.relayout();
        }
    }

    /// The menu bar's titles (each Windows' own).
    pub fn titles(&self) -> &'static [&'static str] {
        menus::titles(self.edition)
    }

    /// Whether the picture changed since it was new, opened or saved (Exit, New and Open ask then).
    /// Unfinished work counts too (the review of 2026-12-01, finding 3): a Polygon or Curve being
    /// built, a stroke still held, a floating selection, an open text box.
    pub fn modified(&self) -> bool {
        self.history.changes() != self.saved_changes
            || self.selection.as_ref().is_some_and(|s| s.lifted())
            || self.text.is_some()
            || self.multi.is_some()
            || self.stroke.is_some()
    }

    /// Everything unfinished is ended where it stands before the picture is saved: a stroke, a
    /// Polygon or Curve (closed as a double click would), a floating selection, a text box.
    pub fn finish_all(&mut self) {
        if self.stroke.is_some() {
            self.end_stroke();
        }
        self.finish_multi();
        self.drop_selection();
    }

    /// Whether File > Save may write the picture back into `path`: only a 24-bit bitmap that
    /// Paint's own writer gives back without loss (the review of 2026-12-01, finding 1). A JPEG,
    /// PNG, GIF or a bitmap of another kind keeps its name in the title, and Save goes to Save As.
    pub fn save_in_place(&self) -> bool {
        self.path.is_some() && self.writable
    }

    /// The name Save As proposes: the file's own name with ".bmp" for a picture that may not be
    /// written back (`holiday.jpg` -> `holiday.bmp`), else the file's name.
    pub fn save_as_name(&self) -> String {
        match self.path.as_deref() {
            None => String::new(),
            Some(p) if self.writable => p.rsplit(['\\', '/']).next().unwrap_or(p).to_string(),
            Some(p) => format!("{}.bmp", file::title_name(p)),
        }
    }

    /// Lays a new picture in: what was drawn, dragged or undone before goes, and so does Undo.
    fn take_picture(&mut self, picture: Picture, path: Option<String>) {
        self.drag = None;
        self.stroke = None;
        self.multi = None;
        self.selection = None;
        self.sel_drag = None;
        self.text = None;
        self.text_drag = None;
        self.size_list = false;
        self.picture = picture;
        self.resolution = bmp::Resolution::DEFAULT;
        self.history.clear();
        self.saved_changes = self.history.changes();
        self.name = path.as_deref().map_or_else(|| file::UNTITLED.to_string(), file::title_name);
        self.path = path;
        self.scroll = (0, 0);
        self.dirty = None;
        self.relayout();
    }

    /// File > New: a white picture of the last picture's size, untitled.
    pub fn new_picture(&mut self) {
        let (w, h) = (self.picture.w, self.picture.h);
        self.take_picture(Picture::new(w, h, 0xFFFFFF), None);
    }

    /// A picture opened from the file at `path` (first in the recent files); `writable`: a 24-bit
    /// bitmap Save may write back into (`save_in_place`).
    pub fn opened(&mut self, picture: Picture, path: &str, writable: bool) {
        self.take_picture(picture, Some(path.to_string()));
        self.writable = writable;
        self.recent = file::recent_with(&self.recent, path);
    }

    /// The picture was saved as `path`: the title names it, it is unchanged from now on, and it
    /// comes first in the recent files.
    pub fn saved_as(&mut self, path: &str) {
        self.saved_changes = self.history.changes();
        self.path = Some(path.to_string());
        self.writable = true;
        self.name = file::title_name(path);
        self.recent = file::recent_with(&self.recent, path);
        self.dirty = None;
        self.relayout();
    }

    /// The question asked before this picture is left.
    pub fn save_question(&self) -> String {
        file::save_question(self.path.as_deref())
    }

    pub fn layout_now(&self) -> &Layout {
        &self.layout
    }

    /// The content the workspace scrolls over: the picture at its zoom and the margins.
    fn content(&self) -> (i32, i32) {
        (self.picture.w * self.zoom + 2 * MARGIN, self.picture.h * self.zoom + 2 * MARGIN)
    }

    /// Lays the window out again and keeps the scroll position inside what can be scrolled.
    pub fn relayout(&mut self) {
        let shown = (self.tool_box, self.color_box, self.status_bar);
        self.layout = Layout::new(self.size, self.maximized, shown, self.content(), self.edition == crate::notepad::Edition::WinXp);
        let (cw, ch) = self.content();
        let v = self.layout.view;
        self.scroll = ((self.scroll.0).min(cw - v.w).max(0), (self.scroll.1).min(ch - v.h).max(0));
        self.title = format!("{} - Paint", self.name);
    }

    /// Where the picture's top-left pixel is in the window.
    pub fn canvas_origin(&self) -> (i32, i32) {
        let v = self.layout.view;
        (v.x + MARGIN - self.scroll.0, v.y + MARGIN - self.scroll.1)
    }

    /// The picture's pixel under a point of the window (any point: outside the picture too).
    pub fn picture_point(&self, x: i32, y: i32) -> (i32, i32) {
        let (ox, oy) = self.canvas_origin();
        ((x - ox).div_euclid(self.zoom), (y - oy).div_euclid(self.zoom))
    }

    fn handle_rect(&self, which: (i32, i32)) -> Rect {
        let (ox, oy) = self.canvas_origin();
        let (w, h) = (self.picture.w * self.zoom, self.picture.h * self.zoom);
        let x = [ox - 3, ox + w / 2 - 1, ox + w][which.0 as usize];
        let y = [oy - 3, oy + h / 2 - 1, oy + h][which.1 as usize];
        Rect::new(x, y, 3, 3)
    }

    fn handle_at(&self, x: i32, y: i32) -> Option<Handle> {
        if !self.layout.view.contains(x, y) {
            return None;
        }
        [(Handle::Right, (2, 1)), (Handle::Bottom, (1, 2)), (Handle::Corner, (2, 2))]
            .into_iter()
            .find(|&(_, at)| self.handle_rect(at).contains(x, y))
            .map(|(h, _)| h)
    }

    fn canvas_rect(&self) -> Rect {
        let (ox, oy) = self.canvas_origin();
        Rect::new(ox, oy, self.picture.w * self.zoom, self.picture.h * self.zoom)
    }

    /// Scrolls to `pos` on `axis` (kept inside what can be scrolled).
    pub fn scroll_to(&mut self, axis: Axis, pos: i32) -> bool {
        let (cw, ch) = self.content();
        let v = self.layout.view;
        let before = self.scroll;
        match axis {
            Axis::H => self.scroll.0 = pos.min(cw - v.w).max(0),
            Axis::V => self.scroll.1 = pos.min(ch - v.h).max(0),
        }
        self.scroll != before
    }

    fn bar_parts(&self, axis: Axis) -> Option<[(ScrollPart, Rect); 5]> {
        let bar = match axis {
            Axis::H => self.layout.hbar?,
            Axis::V => self.layout.vbar?,
        };
        let (cw, ch) = self.content();
        let v = self.layout.view;
        let (total, page, pos) = match axis {
            Axis::H => (cw, v.w, self.scroll.0),
            Axis::V => (ch, v.h, self.scroll.1),
        };
        let b = self.layout.bar();
        let (back, fwd, track) = match axis {
            Axis::H => (Rect::new(bar.x, bar.y, b, b), Rect::new(bar.right() - b, bar.y, b, b), bar.inset(b, 0, b, 0)),
            Axis::V => (Rect::new(bar.x, bar.y, b, b), Rect::new(bar.x, bar.bottom() - b, b, b), bar.inset(0, b, 0, b)),
        };
        let t = thumb(track, axis, total, page, pos);
        let (pb, pf) = match axis {
            Axis::H => (Rect::new(track.x, track.y, t.x - track.x, b), Rect::new(t.right(), track.y, track.right() - t.right(), b)),
            Axis::V => (Rect::new(track.x, track.y, b, t.y - track.y), Rect::new(track.x, t.bottom(), b, track.bottom() - t.bottom())),
        };
        Some([
            (ScrollPart::Back, back),
            (ScrollPart::Forward, fwd),
            (ScrollPart::Thumb, t),
            (ScrollPart::PageBack, pb),
            (ScrollPart::PageForward, pf),
        ])
    }

    /// The options box's choices: each one's place in the box (relative to its top-left corner).
    fn option_rects(&self) -> Vec<Rect> {
        match self.tool.options() {
            OptionKind::Nothing => Vec::new(),
            OptionKind::Opaque => (0..2).map(|i| Rect::new(1, 2 + 32 * i, 39, 29)).collect(),
            OptionKind::Eraser | OptionKind::Zoom | OptionKind::Width => (0..if self.tool.options() == OptionKind::Width { 5 } else { 4 })
                .map(|i| match self.tool.options() {
                    OptionKind::Width => Rect::new(1, 2 + 12 * i, 39, 12),
                    _ => Rect::new(1, 1 + 16 * i, 39, 16),
                })
                .collect(),
            OptionKind::Brush => (0..12).map(|i| Rect::new(1 + 13 * (i % 3), 1 + 16 * (i / 3), 13, 16)).collect(),
            OptionKind::Airbrush => vec![Rect::new(1, 5, 17, 24), Rect::new(20, 5, 19, 24), Rect::new(9, 37, 24, 24)],
            OptionKind::Fill => (0..3).map(|i| Rect::new(3, 4 + 20 * i, 35, 18)).collect(),
        }
    }

    fn option_chosen(&self) -> Option<usize> {
        Some(match self.tool.options() {
            OptionKind::Nothing => return None,
            OptionKind::Opaque => usize::from(!self.options.opaque),
            OptionKind::Eraser => self.options.eraser,
            OptionKind::Zoom => ZOOMS.iter().position(|&z| z == self.zoom)?,
            OptionKind::Brush => self.options.brush,
            OptionKind::Airbrush => self.options.airbrush,
            OptionKind::Width => self.options.width,
            OptionKind::Fill => self.options.fill,
        })
    }

    /// Chooses option `i` of the current tool's box.
    pub fn choose_option(&mut self, i: usize) {
        match self.tool.options() {
            OptionKind::Nothing => {}
            OptionKind::Opaque => self.options.opaque = i == 0,
            OptionKind::Eraser => self.options.eraser = i.min(3),
            OptionKind::Zoom => self.set_zoom(ZOOMS[i.min(3)]),
            OptionKind::Brush => self.options.brush = i.min(11),
            OptionKind::Airbrush => self.options.airbrush = i.min(2),
            OptionKind::Width => self.options.width = i.min(4),
            OptionKind::Fill => self.options.fill = i.min(2),
        }
    }

    pub fn set_zoom(&mut self, zoom: i32) {
        self.zoom = zoom.clamp(1, 8);
        self.magnify = None;
        self.relayout();
    }

    /// Whether a command can be used now (the menu grays the others).
    pub fn enabled(&self, c: Command) -> bool {
        use Command::*;
        match c {
            ToolBox | ColorBox | StatusBar | NormalSize | LargeSize | Exit | About => true,
            New | Open | Save | SaveAs => true,
            Recent(i) => i < self.recent.len(),
            // XP's From Scanner or Camera... is grey without a device, "Recent File" with no recent file.
            Scanner | NoRecent => false,
            PrintPreview | PageSetup | Print | Send | StretchSkew | EditColors | GetColors | SaveColors | HelpTopics => true,
            // Grey at the normal size (`win98-truecolor-paint-menu-view-zoom`, XP's the same).
            ShowThumbnail => self.zoom > 1,
            ShowGrid => self.zoom >= 4,
            Cut | Copy | ClearSelection | CopyTo => self.selection.is_some(),
            // Paste: grey while the clipboard holds no picture (`winxp-truecolor-paint-menu-e`; 98 the same)
            // and Paint has copied nothing itself.
            Paste => self.clipboard_has_picture || self.clip.is_some(),
            SelectAll | PasteFrom | DrawOpaque => true,
            TextToolbar => self.text.is_some(),
            FlipRotate | InvertColors | Attributes | ClearImage | CustomZoom => true,
            // View Bitmap (Ctrl+F) lit (the owner, 2026-12-01: "Sure ungray it"; the golden picture
            // `win98-paint-brush`, View's menu open, drawn again at that word).
            ViewBitmap => true,
            // 98 grays Set As Wallpaper until the picture has a file (notes §6).
            WallpaperTiled | WallpaperCentered => self.path.is_some(),
            Undo => self.history.can_undo() || self.selection.as_ref().is_some_and(|s| s.lifted()),
            Repeat => self.history.can_redo(),
        }
    }

    pub fn checked(&self, c: Command) -> bool {
        match c {
            Command::ToolBox => self.tool_box,
            Command::ColorBox => self.color_box,
            Command::StatusBar => self.status_bar,
            Command::ShowGrid => self.grid,
            Command::DrawOpaque => self.options.opaque,
            // Ticked only while a text box is open (98's grayed entry shows no tick: `menu-view-at-start`);
            // XP's grayed entry keeps its grey tick (`winxp-truecolor-paint-menu-v`).
            Command::TextToolbar => self.text_toolbar && (self.text.is_some() || self.edition == crate::notepad::Edition::WinXp),
            _ => false,
        }
    }

    /// Carries out a command that changes only the window; true if it was one.
    pub fn command(&mut self, c: Command) -> bool {
        use Command::*;
        match c {
            // Undo while a text box is open takes the box away (PROVISIONAL: 98's not tried).
            Undo if self.text.is_some() => {
                self.cancel_text();
                return true;
            }
            TextToolbar => {
                self.text_toolbar = !self.text_toolbar;
                self.size_list = false;
                self.dirty = None;
                return true;
            }
            ToolBox | ColorBox | StatusBar | NormalSize | LargeSize | ShowGrid | CustomZoom => {}
            _ => self.commit_text(),
        }
        if self.selection_command(c) {
            self.relayout();
            return true;
        }
        if c == Command::Undo && self.selection.is_some() {
            self.sel_drag = None;
            match self.selection.take() {
                // Undo while it floats puts everything back as before the lift
                // (`sel-3-undo-while-floating`): no step of its own.
                Some(s) if s.lifted() => {
                    self.picture = s.before;
                    self.dirty = None;
                    self.relayout();
                    return true;
                }
                _ => {}
            }
        }
        if matches!(c, Command::Repeat) {
            self.drop_selection();
        }
        match c {
            // On the selection when there is one, else on the picture (98's menu text).
            InvertColors => {
                if let Some(s) = self.selection.as_mut() {
                    s.invert(&mut self.picture, self.bg);
                } else {
                    let after = self.picture.inverted();
                    self.history.record(&self.picture, &after, Rect::new(0, 0, after.w, after.h));
                    self.picture = after;
                }
                self.dirty = None;
                return true;
            }
            ClearImage if self.selection.is_some() => return self.selection_command(ClearSelection),
            ClearImage => {
                let after = Picture::new(self.picture.w, self.picture.h, self.bg);
                self.history.record(&self.picture, &after, Rect::new(0, 0, after.w, after.h));
                self.picture = after;
                self.dirty = None;
                return true;
            }
            _ => {}
        }
        match c {
            Command::ToolBox => self.tool_box = !self.tool_box,
            Command::ColorBox => self.color_box = !self.color_box,
            Command::StatusBar => self.status_bar = !self.status_bar,
            Command::NormalSize => self.set_zoom(1),
            Command::LargeSize => self.set_zoom(4),
            Command::ShowGrid if self.zoom >= 4 => self.grid = !self.grid,
            Command::Undo => {
                self.history.undo(&mut self.picture);
            }
            Command::Repeat => {
                self.history.redo(&mut self.picture);
            }
            _ => return false,
        }
        self.relayout();
        true
    }

    /// What OK in Flip and Rotate, Custom Zoom or Attributes asked for: a flip or turn of the
    /// selection when there is one, else of the picture (one Undo step); a zoom; a new size (the
    /// picture cut or grown with the background color, from its top-left corner, as a canvas
    /// handle does).
    pub fn apply(&mut self, a: dialogs::Answer) {
        use dialogs::Answer;
        let turn = match a {
            Answer::Zoom(z) => return self.set_zoom(z),
            Answer::Size(w, h) => {
                self.drop_selection();
                if (w, h) != (self.picture.w, self.picture.h) {
                    let after = self.picture.resized(w, h, self.bg);
                    self.history.record(&self.picture, &after, Rect::new(0, 0, w, h));
                    self.picture = after;
                }
                self.dirty = None;
                return self.relayout();
            }
            Answer::FlipHorizontal => picture::Turn::FlipHorizontal,
            Answer::FlipVertical => picture::Turn::FlipVertical,
            Answer::Rotate(d) => picture::Turn::Rotate(d),
        };
        self.commit_text();
        if let Some(s) = self.selection.as_mut() {
            s.turn(&mut self.picture, self.bg, turn);
        } else {
            let after = self.picture.turned(turn);
            self.history.record(&self.picture, &after, Rect::new(0, 0, after.w, after.h));
            self.picture = after;
        }
        self.dirty = None;
        self.relayout();
    }

    /// The rows of menu `title`.
    pub fn menu_rows(&self, title: usize) -> Vec<menus::Row> {
        menus::rows_in(self.edition, title, self.recent.len())
    }

    /// Menu `title` as the painter draws it.
    pub fn menu(&self, title: usize) -> Menu {
        self.rows_menu(&self.menu_rows(title))
    }

    pub fn rows_menu(&self, rows: &[menus::Row]) -> Menu {
        let recent: Vec<String> = self.recent.iter().map(|p| short_name(p)).collect();
        let state = menus::State { enabled: &|c| self.enabled(c), checked: &|c| self.checked(c), recent: &recent };
        let mut m = menus::menu_in(self.edition, rows, &state);
        m.show_keys = true;
        if self.titles.keyboard {
            // Windows chooses the first entry, grey or not (every Paint's `menu-*`: 98's too,
            // `win98-truecolor-paint-menu-edit-at-start`, where the first version chose the first black one).
            m.hover = (0..m.entries.len()).find(|&i| m.entries[i].kind != crate::paint::EntryKind::Separator);
        }
        m
    }

    pub fn title_rect(&self, i: usize) -> Option<Rect> {
        self.titles.rects.get(i).copied()
    }

    pub fn show_menu(&mut self, title: Option<usize>) {
        match title {
            Some(i) => {
                self.titles.chosen = Some(i);
                self.titles.open = true;
            }
            None => self.leave_menus(),
        }
        self.menu_help = None;
    }

    pub fn back_to_bar(&mut self, i: usize) {
        self.titles.chosen = Some(i);
        self.titles.open = false;
        self.titles.keyboard = true;
        self.titles.keys = true;
        self.menu_help = None;
    }

    pub fn reached_by_keyboard(&mut self, keyboard: bool) {
        self.titles.keyboard = keyboard;
        self.titles.keys |= keyboard;
    }

    fn leave_menus(&mut self) {
        self.titles.chosen = None;
        self.titles.open = false;
        self.titles.keyboard = false;
        self.titles.keys = false;
    }

    fn title_looks(&self) -> Vec<TitleLook> {
        (0..self.titles().len())
            .map(|i| match (self.titles.chosen, self.titles.hot) {
                (Some(c), _) if c == i => TitleLook::Chosen,
                (None, Some(h)) if h == i => TitleLook::Hot,
                _ => TitleLook::Plain,
            })
            .collect()
    }

    fn open_by_key(&mut self, i: usize) -> Vec<Effect<Part>> {
        self.reached_by_keyboard(true);
        vec![Effect::Activate(Part::Menu(i))]
    }

    /// The status bar's first pane: the highlighted menu entry's help, the tool under the pointer's,
    /// or 98's idle text.
    pub fn help_text(&self) -> &'static str {
        if let Some(h) = self.menu_help {
            return h;
        }
        match self.hover_tool {
            Some(i) => Tool::ALL[i].help(),
            None => DEFAULT_HELP,
        }
    }

    /// The status bar's second pane: the pointer's place on the picture.
    pub fn position_text(&self) -> String {
        self.pointer_at.map(|(x, y)| format!("{x},{y}")).unwrap_or_default()
    }

    /// The third pane: the size a handle drag would give.
    pub fn size_text(&self) -> String {
        match self.drag {
            Some(Drag::Resize(_, (w, h))) => format!("{w}x{h}"),
            _ if matches!(self.stroke.as_ref().map(|s| &s.draw), Some(Draw::Shape(_))) => {
                let s = self.stroke.as_ref().unwrap();
                format!("{}x{}", (s.last.0 - s.start.0).abs(), (s.last.1 - s.start.1).abs())
            }
            _ if matches!(self.sel_drag, Some(SelDrag::Make(..))) => {
                let Some(SelDrag::Make(a, b)) = self.sel_drag else { unreachable!() };
                let r = select::between(a, b);
                format!("{}x{}", r.w, r.h)
            }
            _ if self.selection.is_some() => {
                let r = self.selection.as_ref().unwrap().rect;
                format!("{}x{}", r.w, r.h)
            }
            _ => String::new(),
        }
    }

    fn resize_size(&self, handle: Handle, x: i32, y: i32) -> (i32, i32) {
        let (px, py) = self.picture_point(x + self.zoom / 2, y + self.zoom / 2);
        let w = if handle == Handle::Bottom { self.picture.w } else { px.clamp(1, settings::MAX_SIDE) };
        let h = if handle == Handle::Right { self.picture.h } else { py.clamp(1, settings::MAX_SIDE) };
        (w, h)
    }

    // -----------------------------------------------------------------------------------------
    // Strokes.

    /// The window rectangle a rectangle of the picture shows in (at the zoom), cut to the view.
    fn on_window(&self, r: Rect) -> Rect {
        let (ox, oy) = self.canvas_origin();
        let z = self.zoom;
        Rect::new(ox + r.x * z, oy + r.y * z, r.w * z, r.h * z).intersect(self.layout.view)
    }

    /// The Magnifier's box for the pointer at window point (x, y): at 1x over the picture, the
    /// part a click would show at 4x (a quarter of the view each way), its middle at the pointer,
    /// kept inside the picture (98's `magnifier-hover`: 184 x 114 around the hot spot; keeping
    /// it inside the picture is PROVISIONAL).
    pub fn magnifier_box(&self, x: i32, y: i32) -> Option<Rect> {
        if self.tool != Tool::Magnifier || self.zoom != 1 || !(self.layout.view.contains(x, y) && self.canvas_rect().contains(x, y)) {
            return None;
        }
        let v = self.layout.view;
        let (w, h) = ((v.w / 4).clamp(1, self.picture.w), (v.h / 4).clamp(1, self.picture.h));
        let (px, py) = self.picture_point(x, y);
        Some(Rect::new((px - w / 2).clamp(0, self.picture.w - w), (py - h / 2).clamp(0, self.picture.h - h), w, h))
    }

    /// The pointer a tool shows over the picture (98's own cursors; the Eraser its square).
    fn tool_pointer(&self) -> Pointer {
        match self.tool {
            Tool::Pencil => Pointer::Drawn(&art::CURSOR_PENCIL),
            Tool::Brush => Pointer::Drawn(&art::CURSOR_BRUSH),
            Tool::Airbrush => Pointer::Drawn(&art::CURSOR_AIRBRUSH),
            Tool::Fill => Pointer::Drawn(&art::CURSOR_FILL),
            Tool::Pick => Pointer::Drawn(&art::CURSOR_PICK),
            Tool::Magnifier => Pointer::Drawn(&art::CURSOR_MAGNIFIER),
            Tool::Eraser => Pointer::Square((4 + 2 * self.options.eraser as i32) * self.zoom),
            _ => Pointer::Drawn(&art::CURSOR_CROSS),
        }
    }

    /// The status bar's position pane, if it shows.
    fn position_pane(&self) -> Option<Rect> {
        self.layout.panes(self.screen_w).get(1).copied()
    }

    /// The status bar's size pane, if it shows.
    fn size_pane(&self) -> Option<Rect> {
        self.layout.panes(self.screen_w).get(2).copied()
    }

    /// The window parts a change of `r` (picture pixels) shows in, with the panes that follow it.
    fn parts_for(&self, r: Rect) -> Vec<Rect> {
        [Some(self.on_window(r)), self.position_pane(), self.size_pane()].into_iter().flatten().filter(|p| p.w > 0 && p.h > 0).collect()
    }

    /// The tools that act at a click (Fill With Color, Pick Color) or start a drag (the others
    /// that draw) at window point (x, y), with the right button or the left. True if one did.
    fn start_stroke(&mut self, x: i32, y: i32, right: bool) -> bool {
        let at = self.picture_point(x, y);
        let (color, other) = if right { (self.bg, self.fg) } else { (self.fg, self.bg) };
        let width = self.options.width as i32 + 1;
        let draw = match self.tool {
            Tool::Pencil => Draw::Pen(tools::Pen::pixel()),
            Tool::Brush => Draw::Pen(tools::Pen::brush(self.options.brush)),
            Tool::Eraser if right => Draw::ColorErase(tools::Pen::square(4 + 2 * self.options.eraser as i32)),
            Tool::Eraser => Draw::Pen(tools::Pen::square(4 + 2 * self.options.eraser as i32)),
            Tool::Line => Draw::Line(width),
            Tool::Rectangle => Draw::Shape(tools::Shape::Rectangle),
            Tool::Ellipse => Draw::Shape(tools::Shape::Ellipse),
            Tool::RoundRect => Draw::Shape(tools::Shape::RoundRect),
            Tool::Airbrush => {
                let i = self.options.airbrush.min(2);
                // The click's own burst first; each sample or tick after it adds fewer dots.
                Draw::Spray(tools::SPRAY_SIZES[i], tools::SPRAY_EACH[i], tools::SPRAY_CLICK[i] - tools::SPRAY_EACH[i], self.spray_seed)
            }
            Tool::Fill => {
                let before = self.picture.clone();
                let changed = tools::flood_fill(&mut self.picture, at, color);
                self.history.record(&before, &self.picture, changed);
                self.dirty = Some(self.parts_for(changed));
                return true;
            }
            Tool::Magnifier => {
                // A click zooms to 4x on what the box showed (Large Size), or back to 1x (notes
                // §4.6).
                let shown = self.magnifier_box(x, y);
                self.magnify = None;
                if self.zoom == 1 {
                    self.set_zoom(4);
                    let b = shown.unwrap_or(Rect::new(at.0, at.1, 0, 0));
                    self.scroll_to(Axis::H, b.x * 4 + MARGIN);
                    self.scroll_to(Axis::V, b.y * 4 + MARGIN);
                } else {
                    let v = self.layout.view;
                    self.set_zoom(1);
                    self.scroll_to(Axis::H, at.0 + MARGIN - v.w / 2);
                    self.scroll_to(Axis::V, at.1 + MARGIN - v.h / 2);
                }
                return true;
            }
            Tool::Pick => {
                // PROVISIONAL: the tool stays Pick Color (whether 98 went back to the tool before
                // is not settled: notes §4.5).
                if let Some(c) = self.picture.get(at.0, at.1) {
                    if right { self.bg = c & 0xFFFFFF } else { self.fg = c & 0xFFFFFF }
                }
                return true;
            }
            _ => return false,
        };
        // The Eraser erases with the background color (its left button), whichever button.
        let color = if self.tool == Tool::Eraser { self.bg } else { color };
        let before = self.picture.clone();
        let mut s = Stroke { draw, color, inside: other, right, start: at, last: at, before, changed: Rect::new(at.0, at.1, 0, 0), shown: Rect::new(0, 0, 0, 0) };
        let first = Self::draw_segment(&mut self.picture, &mut s, at, self.options.fill, width);
        self.stroke = Some(s);
        self.pointer_at = Some(at);
        self.dirty = Some(self.parts_for(first));
        true
    }

    /// Draws the stroke on to `at`: a pen's segment, or the line or shape afresh (its last place
    /// put back from the picture before the drag). Returns the picture's rectangle that changed.
    fn draw_segment(p: &mut Picture, s: &mut Stroke, at: (i32, i32), style: usize, width: i32) -> Rect {
        let seg = match &mut s.draw {
            Draw::Spray(d, each, extra, seed) => {
                let r = tools::spray(p, at, *d, *each + *extra, s.color, seed);
                *extra = 0;
                r
            }
            Draw::Pen(pen) => pen.stroke(p, s.last, at, s.color),
            Draw::ColorErase(pen) => pen.replace(p, s.last, at, s.inside, s.color),
            Draw::Line(_) | Draw::Shape(_) => {
                let old = s.shown;
                restore(p, &s.before, old);
                let new = match s.draw {
                    Draw::Line(w) => {
                        let pts = tools::wide_line_points(s.start, at, w);
                        for &(x, y) in &pts {
                            p.set(x, y, s.color);
                        }
                        bounds(&pts)
                    }
                    Draw::Shape(shape) => {
                        // Fill style 3 is the inside alone, in the line's color (notes §4.11).
                        tools::draw_shape(p, shape, s.start, at, width, style, s.color, s.inside)
                    }
                    _ => unreachable!(),
                };
                s.shown = new;
                tools::union(old, new)
            }
        };
        s.changed = tools::union(s.changed, seg);
        s.last = at;
        seg
    }

    /// The stroke goes on to window point (x, y): only what changed is painted again.
    fn continue_stroke(&mut self, x: i32, y: i32) -> bool {
        let at = self.picture_point(x, y);
        let (style, width) = (self.options.fill, self.options.width as i32 + 1);
        let Some(mut s) = self.stroke.take() else { return false };
        if at == s.last {
            self.stroke = Some(s);
            return false;
        }
        let seg = Self::draw_segment(&mut self.picture, &mut s, at, style, width);
        self.stroke = Some(s);
        self.pointer_at = (self.canvas_rect().contains(x, y) && self.layout.view.contains(x, y)).then_some(at);
        self.dirty = Some(self.parts_for(seg));
        true
    }

    /// The button came up: the stroke is one step for Undo.
    fn end_stroke(&mut self) {
        if let Some(s) = self.stroke.take() {
            if let Draw::Spray(_, _, _, seed) = s.draw {
                self.spray_seed = seed;
            }
            self.history.record(&s.before, &self.picture, s.changed);
        }
    }

    /// Whether the Airbrush is held down now (its timer runs only then).
    pub fn spraying(&self) -> bool {
        self.stroke.as_ref().is_some_and(|s| matches!(s.draw, Draw::Spray(..)))
    }

    /// The Airbrush's timer: it keeps spraying where the pointer stands. True if it drew.
    pub fn spray_tick(&mut self) -> bool {
        let Some(mut s) = self.stroke.take() else { return false };
        if !matches!(s.draw, Draw::Spray(..)) {
            self.stroke = Some(s);
            return false;
        }
        let at = s.last;
        let seg = Self::draw_segment(&mut self.picture, &mut s, at, 0, 1);
        self.stroke = Some(s);
        self.dirty = Some(self.parts_for(seg));
        true
    }

    /// The Polygon's or Curve's lines as they stand (the picture before it put back first).
    /// Returns the rectangle that changed.
    fn draw_multi(&mut self, closed: bool) -> Rect {
        let Some(m) = self.multi.as_mut() else { return Rect::new(0, 0, 0, 0) };
        let old = m.shown;
        restore(&mut self.picture, &m.before, old);
        let pts = &m.points;
        let mut line: Vec<(i32, i32)> = Vec::new();
        let (style, w) = (self.options.fill, m.width);
        let new = match m.kind {
            MultiKind::Polygon => {
                let mut inside = Vec::new();
                if closed && pts.len() > 2 && style > 0 {
                    inside = tools::polygon_inside(pts);
                    let c = if style == 2 { m.color } else { m.inside };
                    for &(x, y) in &inside {
                        self.picture.set(x, y, c);
                    }
                }
                if !(closed && style == 2) {
                    let n = pts.len();
                    let sides = if closed { n } else { n - 1 };
                    for i in 0..sides {
                        line.extend(tools::wide_line_points(pts[i], pts[(i + 1) % n], w));
                    }
                }
                tools::union(bounds(&line), bounds(&inside))
            }
            MultiKind::Curve => {
                let (a, b) = (pts[0], pts[1]);
                let (c1, c2) = match pts.len() {
                    2 => (a, b),
                    3 => (pts[2], pts[2]),
                    _ => (pts[2], pts[3]),
                };
                let flat = tools::bezier_points(a, c1, c2, b);
                for pair in flat.windows(2) {
                    line.extend(tools::wide_line_points(pair[0], pair[1], w));
                }
                if flat.len() == 1 {
                    line.extend(tools::wide_line_points(flat[0], flat[0], w));
                }
                bounds(&line)
            }
        };
        for &(x, y) in &line {
            self.picture.set(x, y, m.color);
        }
        m.shown = new;
        tools::union(old, new)
    }

    /// A press on the canvas with the Polygon or the Curve: the first side's start, a new corner,
    /// or the Curve's next bend. True if it took the press.
    fn multi_press(&mut self, x: i32, y: i32, right: bool) -> bool {
        let kind = match self.tool {
            Tool::Polygon => MultiKind::Polygon,
            Tool::Curve => MultiKind::Curve,
            _ => return false,
        };
        let at = self.picture_point(x, y);
        match self.multi.as_mut() {
            Some(m) if m.kind == kind => {
                m.points.push(at);
                m.held = true;
            }
            _ => {
                let (color, inside) = if right { (self.bg, self.fg) } else { (self.fg, self.bg) };
                // The polygon's and the curve's lines alike: the chosen width and one.
                let width = self.options.width as i32 + 1;
                self.multi = Some(Multi { kind, points: vec![at, at], before: self.picture.clone(), color, inside, width, shown: Rect::new(0, 0, 0, 0), held: true });
            }
        }
        let r = self.draw_multi(false);
        self.pointer_at = Some(at);
        self.dirty = Some(self.parts_for(r));
        true
    }

    /// The button held on the newest point moves it.
    fn multi_drag(&mut self, x: i32, y: i32) -> bool {
        let at = self.picture_point(x, y);
        let Some(m) = self.multi.as_mut().filter(|m| m.held) else { return false };
        if m.points.last() == Some(&at) {
            return false;
        }
        *m.points.last_mut().unwrap() = at;
        let r = self.draw_multi(false);
        self.pointer_at = Some(at);
        self.dirty = Some(self.parts_for(r));
        true
    }

    /// The button came up: a Curve's second bend ends it; a Polygon waits for its next corner.
    fn multi_drop(&mut self, x: i32, y: i32) {
        self.multi_drag(x, y);
        let Some(m) = self.multi.as_mut() else { return };
        m.held = false;
        if m.kind == MultiKind::Curve && m.points.len() >= 4 {
            self.finish_multi();
        }
    }

    /// The Polygon closes (a double click, another tool) or the Curve ends as it stands: one
    /// step for Undo.
    fn finish_multi(&mut self) {
        if self.multi.is_none() {
            return;
        }
        let r = self.draw_multi(true);
        if let Some(m) = self.multi.take() {
            self.history.record(&m.before, &self.picture, tools::union(r, m.shown));
            self.dirty = Some(self.parts_for(tools::union(r, m.shown)));
        }
    }

    /// Esc: the Polygon or Curve goes. True if there was one.
    fn cancel_multi(&mut self) -> bool {
        let Some(m) = self.multi.take() else { return false };
        restore(&mut self.picture, &m.before, m.shown);
        self.dirty = Some(self.parts_for(m.shown));
        true
    }

    /// Esc, or the other button, during a line or a shape: it goes, as on 98 (notes §4.15). A
    /// pen's stroke stays (PROVISIONAL: not tried on 98). True if something was cancelled.
    fn cancel_stroke(&mut self) -> bool {
        match self.stroke.take() {
            Some(s) if matches!(s.draw, Draw::Line(_) | Draw::Shape(_)) => {
                restore(&mut self.picture, &s.before, s.shown);
                self.dirty = Some(self.parts_for(s.shown));
                true
            }
            Some(s) => {
                self.stroke = Some(s);
                self.end_stroke();
                false
            }
            None => false,
        }
    }
    // -----------------------------------------------------------------------------------------
    // The selection (`select`).

    /// The window rectangle one pixel outside picture rectangle `r` (the dashed outline's place).
    fn sel_outline(&self, r: Rect) -> Rect {
        let (ox, oy) = self.canvas_origin();
        let z = self.zoom;
        Rect::new(ox + r.x * z - 1, oy + r.y * z - 1, r.w * z + 2, r.h * z + 2)
    }

    /// What a selection at `r` covers on the window: its pixels, outline and handles.
    fn sel_area(&self, r: Rect) -> Rect {
        self.sel_outline(r).inset(-1, -1, -1, -1).intersect(self.layout.view)
    }

    /// Handle `h`'s 3 x 3 place on the outline of `r`, its middle on the dashed line.
    fn sel_handle_rect(&self, r: Rect, h: (i32, i32)) -> Rect {
        let o = self.sel_outline(r);
        let x = o.x + [0, o.w / 2, o.w - 1][h.0 as usize];
        let y = o.y + [0, o.h / 2, o.h - 1][h.1 as usize];
        Rect::new(x - 1, y - 1, 3, 3)
    }

    fn sel_handle_at(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        let s = self.selection.as_ref()?;
        select::HANDLES.into_iter().find(|&h| self.sel_handle_rect(s.rect, h).contains(x, y))
    }

    fn sel_inside(&self, x: i32, y: i32) -> bool {
        self.selection.as_ref().is_some_and(|s| {
            let (ox, oy) = self.canvas_origin();
            let z = self.zoom;
            Rect::new(ox + s.rect.x * z, oy + s.rect.y * z, s.rect.w * z, s.rect.h * z).contains(x, y)
        })
    }

    fn selecting(&self) -> bool {
        matches!(self.tool, Tool::Select | Tool::FreeSelect)
    }

    /// The selection is dropped where it stands: a floating one is stamped into the picture, and
    /// everything from its lift to here is one Undo step. Called before anything else changes the
    /// picture, saves it or takes another tool.
    pub fn drop_selection(&mut self) {
        // An open text box is committed too (another tool, a command, a save).
        self.commit_text();
        self.sel_drag = None;
        let Some(mut s) = self.selection.take() else { return };
        if s.lifted() {
            s.stamp(&mut self.picture, self.options.opaque, self.bg);
            self.history.record(&s.before, &self.picture, s.changed);
        }
        self.dirty = None;
    }

    /// A press of a Select tool at window point (x, y): a handle, the inside (a move; Ctrl: a
    /// copy), or a new selection. True if it took the press.
    fn sel_press(&mut self, x: i32, y: i32) -> bool {
        if !self.selecting() {
            return false;
        }
        let at = self.picture_point(x, y);
        if let Some(h) = self.sel_handle_at(x, y) {
            if let Some(s) = self.selection.as_mut() {
                s.lift(&mut self.picture, self.bg, false);
            }
            self.sel_drag = Some(SelDrag::Stretch(h));
        } else if self.sel_inside(x, y) {
            let s = self.selection.as_mut().unwrap();
            // A Ctrl drag of a floating selection leaves a copy where it stands.
            if self.ctrl && s.lifted() {
                s.stamp(&mut self.picture, self.options.opaque, self.bg);
            }
            self.sel_drag = Some(SelDrag::Move(at, (s.rect.x, s.rect.y), self.ctrl));
        } else {
            self.drop_selection();
            self.sel_drag = Some(if self.tool == Tool::Select { SelDrag::Make(at, at) } else { SelDrag::Free(vec![at]) });
        }
        self.pointer_at = Some(at);
        self.dirty = None;
        true
    }

    /// The drag goes on to window point (x, y).
    fn sel_drag_to(&mut self, x: i32, y: i32) -> bool {
        let at = self.picture_point(x, y);
        let Some(drag) = self.sel_drag.as_mut() else { return false };
        let old = self.selection.as_ref().map(|s| s.rect);
        let mut parts: Vec<Rect> = Vec::new();
        match drag {
            SelDrag::Make(start, end) => {
                if *end == at {
                    return false;
                }
                let before = select::between(*start, *end);
                *end = at;
                let after = select::between(*start, at);
                parts.push(self.sel_area(before));
                parts.push(self.sel_area(after));
            }
            SelDrag::Free(path) => {
                if path.last() == Some(&at) {
                    return false;
                }
                let last = *path.last().unwrap();
                path.push(at);
                parts.push(self.on_window(bounds(&[last, at])));
            }
            SelDrag::Move(grab, corner, copy) => {
                let (grab, corner, copy) = (*grab, *corner, *copy);
                let Some(s) = self.selection.as_mut() else { return false };
                let to = (corner.0 + at.0 - grab.0, corner.1 + at.1 - grab.1);
                if (s.rect.x, s.rect.y) == to {
                    return false;
                }
                // Lifted at the first move (notes §4.13): the hole, or the original left (Ctrl).
                s.lift(&mut self.picture, self.bg, copy);
                s.rect.x = to.0;
                s.rect.y = to.1;
            }
            SelDrag::Stretch(h) => {
                let h = *h;
                let (ox, oy) = self.canvas_origin();
                let z = self.zoom;
                // The handle goes to the pixel edge nearest the pointer.
                let edge = ((x - ox + z / 2).div_euclid(z), (y - oy + z / 2).div_euclid(z));
                let Some(s) = self.selection.as_mut() else { return false };
                let r = select::stretched(s.rect, h, edge.0, edge.1);
                if r == s.rect {
                    return false;
                }
                s.rect = r;
            }
        }
        if let (Some(o), Some(n)) = (old, self.selection.as_ref().map(|s| s.rect)) {
            parts.push(self.sel_area(o));
            parts.push(self.sel_area(n));
        }
        parts.extend(self.position_pane());
        parts.extend(self.size_pane());
        self.pointer_at = Some(at);
        self.dirty = Some(parts.into_iter().filter(|r| r.w > 0 && r.h > 0).collect());
        true
    }

    /// The button came up: a dragged rectangle or loop becomes the selection.
    fn sel_release(&mut self, x: i32, y: i32) {
        self.sel_drag_to(x, y);
        match self.sel_drag.take() {
            Some(SelDrag::Make(a, b)) => self.selection = select::Selection::new(select::between(a, b), None, &self.picture),
            Some(SelDrag::Free(path)) if path.len() > 2 => {
                self.selection = select::free_form(&path).and_then(|(r, m)| select::Selection::new(r, Some(m), &self.picture));
            }
            _ => {}
        }
        self.dirty = None;
    }

    /// A picture pasted (Edit > Paste, Paste From...): it arrives floating at the top-left of the
    /// visible picture, the Select tool chosen; a picture larger than this one grows it (with the
    /// background color; PROVISIONAL: 98's question "...Would you like the bitmap enlarged?" is in
    /// its resources but was not captured, so it grows without asking). False if it is larger
    /// than Paint takes (4096 x 4096).
    pub fn paste_picture(&mut self, pic: Picture) -> bool {
        if pic.w > settings::MAX_SIDE || pic.h > settings::MAX_SIDE {
            return false;
        }
        self.drop_selection();
        self.finish_multi();
        let before = self.picture.clone();
        if pic.w > self.picture.w || pic.h > self.picture.h {
            self.picture = self.picture.resized(self.picture.w.max(pic.w), self.picture.h.max(pic.h), self.bg);
            self.relayout();
        }
        let v = self.layout.view;
        let (vx, vy) = self.picture_point(v.x, v.y);
        let at = (vx.clamp(0, (self.picture.w - pic.w).max(0)), vy.clamp(0, (self.picture.h - pic.h).max(0)));
        self.selection = Some(select::Selection::floating(pic, at, before));
        self.tool = Tool::Select;
        self.dirty = None;
        true
    }

    /// The selection's pixels as Copy takes them, if there is one.
    pub fn selection_content(&self) -> Option<Picture> {
        self.selection.as_ref().map(|s| s.content(&self.picture, self.bg))
    }

    /// The selection's commands (Edit's Cut, Copy, Paste, Clear Selection, Select All; Image's
    /// Draw Opaque). True if `c` was one.
    fn selection_command(&mut self, c: Command) -> bool {
        match c {
            Command::Copy | Command::Cut => {
                let Some(pic) = self.selection_content() else { return true };
                self.clip = Some(pic);
                if c == Command::Cut {
                    self.selection_command(Command::ClearSelection);
                }
            }
            Command::ClearSelection => {
                if let Some(s) = self.selection.take() {
                    let (before, changed) = s.clear(&mut self.picture, self.bg);
                    self.history.record(&before, &self.picture, changed);
                }
                self.sel_drag = None;
            }
            Command::Paste => {
                if let Some(pic) = self.clip.clone() {
                    self.paste_picture(pic);
                }
            }
            Command::SelectAll => {
                self.drop_selection();
                self.finish_multi();
                self.tool = Tool::Select;
                self.selection = select::Selection::new(Rect::new(0, 0, self.picture.w, self.picture.h), None, &self.picture);
            }
            Command::DrawOpaque => self.options.opaque = !self.options.opaque,
            _ => return false,
        }
        self.dirty = None;
        true
    }

    /// The selection and what is being dragged out, drawn over the picture inside `clip`.
    fn paint_selection(&self, fb: &mut Framebuffer, clip: Rect, canvas: Rect) {
        let (ox, oy) = self.canvas_origin();
        let z = self.zoom;
        let pix = |x: i32, y: i32| ((x - ox).div_euclid(z), (y - oy).div_euclid(z));
        if let Some(s) = self.selection.as_ref().filter(|s| s.lifted()) {
            let r = Rect::new(ox + s.rect.x * z, oy + s.rect.y * z, s.rect.w * z, s.rect.h * z).intersect(canvas);
            for y in r.y..r.bottom() {
                for x in r.x..r.right() {
                    let (px, py) = pix(x, y);
                    if let Some(c) = s.pixel_at(px, py, self.options.opaque, self.bg) {
                        fb.set(x, y, c | 0xFF00_0000);
                    }
                }
            }
        }
        if let Some(SelDrag::Free(path)) = &self.sel_drag {
            // The loop as it is drawn (PROVISIONAL: 98's line while dragging not captured): black.
            for pair in path.windows(2) {
                for (px, py) in tools::line_points(pair[0], pair[1]) {
                    let r = Rect::new(ox + px * z, oy + py * z, z, z).intersect(clip);
                    fb.fill(r, 0xFF00_0000);
                }
            }
        }
    }

    /// The dashed outline (navy, 4 on and 4 off, 1 pixel outside; notes §4.13) and, for a
    /// selection, its 8 handles (3 x 3 navy).
    fn paint_selection_frame(&self, fb: &mut Framebuffer, clip: Rect) {
        const NAVY: u32 = 0xFF00_0080;
        let (r, handles) = match (&self.sel_drag, &self.selection, self.text_drag, &self.text) {
            (Some(SelDrag::Make(a, b)), ..) => (select::between(*a, *b), false),
            (Some(SelDrag::Free(_)), ..) => return,
            (_, Some(s), ..) => (s.rect, true),
            (_, _, Some(TextDrag::Make(a, b)), _) => (select::between(a, b), false),
            (.., Some(t)) => (t.rect, true),
            _ => return,
        };
        let o = self.sel_outline(r);
        let mut dot = |x: i32, y: i32, on: bool| {
            if clip.contains(x, y) {
                fb.set(x, y, if on { NAVY } else { 0xFFFF_FFFF });
            }
        };
        for x in o.x..o.right() {
            let on = (x - o.x) / 4 % 2 == 0;
            dot(x, o.y, on);
            dot(x, o.bottom() - 1, on);
        }
        for y in o.y..o.bottom() {
            let on = (y - o.y) / 4 % 2 == 0;
            dot(o.x, y, on);
            dot(o.right() - 1, y, on);
        }
        if handles {
            for h in select::HANDLES {
                fb.fill(self.sel_handle_rect(r, h).intersect(clip), NAVY);
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // The Text tool (`text_tool`).

    fn text_font(&self) -> crate::text::Font {
        text_tool::font(self.era, self.text_style.bold)
    }

    /// The box's text drawn into the picture afresh (its last place put back first), in the
    /// foreground color, on the background color when opaque.
    fn redraw_text(&mut self) {
        let font = self.text_font();
        let (style, fg, bg) = (self.text_style, self.fg, self.options.opaque.then_some(self.bg));
        let Some(b) = self.text.as_mut() else { return };
        restore(&mut self.picture, &b.before, b.shown);
        // The box grows downward to hold its lines (Bevel95's choice, for a child typing on: a box
        // too small for its text otherwise hides what is typed; 98's growing not measured).
        let lines = text_tool::lines(&font, style.size, &b.text, b.rect.w).len() as i32;
        b.rect.h = b.rect.h.max(lines * font.height * style.size);
        b.shown = text_tool::render(&mut self.picture, b, &font, style, fg, bg);
        self.dirty = None;
    }

    /// The box is committed (a click outside it, another tool, a command): one Undo step; an empty
    /// box leaves nothing.
    pub fn commit_text(&mut self) {
        self.text_drag = None;
        self.size_list = false;
        let Some(b) = self.text.take() else { return };
        if b.text.is_empty() {
            restore(&mut self.picture, &b.before, b.shown);
        } else {
            self.history.record(&b.before, &self.picture, b.shown);
        }
        self.dirty = None;
    }

    /// Esc: the box and its text go.
    fn cancel_text(&mut self) {
        self.text_drag = None;
        self.size_list = false;
        if let Some(b) = self.text.take() {
            restore(&mut self.picture, &b.before, b.shown);
        }
        self.dirty = None;
    }

    /// Where the window point (x, y) is on the open box: a handle, its edge (it moves the box), or
    /// inside it.
    fn text_at(&self, x: i32, y: i32) -> Option<Result<(i32, i32), bool>> {
        let b = self.text.as_ref()?;
        if let Some(h) = select::HANDLES.into_iter().find(|&h| self.sel_handle_rect(b.rect, h).contains(x, y)) {
            return Some(Ok(h));
        }
        let (ox, oy) = self.canvas_origin();
        let z = self.zoom;
        let inner = Rect::new(ox + b.rect.x * z, oy + b.rect.y * z, b.rect.w * z, b.rect.h * z);
        if inner.contains(x, y) {
            return Some(Err(false));
        }
        self.sel_outline(b.rect).inset(-2, -2, -2, -2).contains(x, y).then_some(Err(true))
    }

    /// A press of the Text tool: on the open box (a handle resizes it, its edge moves it, inside
    /// places the caret), or a new box after the open one is committed.
    fn text_press(&mut self, x: i32, y: i32) -> bool {
        if self.tool != Tool::Text {
            return false;
        }
        let at = self.picture_point(x, y);
        match self.text_at(x, y) {
            Some(Ok(h)) => self.text_drag = Some(TextDrag::Resize(h)),
            Some(Err(true)) => {
                let r = self.text.as_ref().unwrap().rect;
                self.text_drag = Some(TextDrag::Move(at, (r.x, r.y)));
            }
            Some(Err(false)) => {
                let font = self.text_font();
                let size = self.text_style.size;
                let b = self.text.as_mut().unwrap();
                b.caret = text_tool::index_at(&font, size, b, at.0, at.1);
            }
            // A click outside an open box commits it (and starts nothing); else a new box.
            None if self.text.is_some() => self.commit_text(),
            None => self.text_drag = Some(TextDrag::Make(at, at)),
        }
        self.size_list = false;
        self.dirty = None;
        true
    }

    fn text_drag_to(&mut self, x: i32, y: i32) -> bool {
        let at = self.picture_point(x, y);
        let Some(drag) = self.text_drag.as_mut() else { return false };
        match drag {
            TextDrag::Make(_, end) => {
                if *end == at {
                    return false;
                }
                *end = at;
                self.dirty = None;
                return true;
            }
            TextDrag::Move(grab, corner) => {
                let to = (corner.0 + at.0 - grab.0, corner.1 + at.1 - grab.1);
                let Some(b) = self.text.as_mut() else { return false };
                if (b.rect.x, b.rect.y) == to {
                    return false;
                }
                b.rect.x = to.0;
                b.rect.y = to.1;
            }
            TextDrag::Resize(h) => {
                let h = *h;
                let (ox, oy) = self.canvas_origin();
                let z = self.zoom;
                let edge = ((x - ox + z / 2).div_euclid(z), (y - oy + z / 2).div_euclid(z));
                let Some(b) = self.text.as_mut() else { return false };
                let r = select::stretched(b.rect, h, edge.0, edge.1);
                if r == b.rect {
                    return false;
                }
                b.rect = r;
            }
        }
        self.redraw_text();
        true
    }

    /// The button came up: a dragged-out box opens (at least one letter high and a few wide:
    /// PROVISIONAL, 98's smallest box not measured).
    fn text_release(&mut self, x: i32, y: i32) {
        self.text_drag_to(x, y);
        if let Some(TextDrag::Make(a, b)) = self.text_drag.take() {
            let font = self.text_font();
            let n = self.text_style.size;
            let mut r = select::between(a, b);
            r.w = r.w.max(4 * n);
            r.h = r.h.max(font.height * n);
            self.text = Some(text_tool::TextBox { rect: r, text: Vec::new(), caret: 0, before: self.picture.clone(), shown: Rect::new(0, 0, 0, 0) });
            self.redraw_text();
        }
        self.dirty = None;
    }

    /// A key while the box is open: typing keys are the box's (the kit's edit rules: Backspace,
    /// Delete, Enter for a new line, the arrows, Home, End). True if it took the key.
    fn text_key(&mut self, key: Key, mods: Mods) -> bool {
        if self.text.is_none() || mods.ctrl {
            return false;
        }
        let font = self.text_font();
        let size = self.text_style.size;
        let b = self.text.as_mut().unwrap();
        match key {
            Key::Enter => {
                b.text.insert(b.caret, '\n');
                b.caret += 1;
            }
            Key::Other(0x08) => {
                if b.caret > 0 {
                    b.caret -= 1;
                    b.text.remove(b.caret);
                }
            }
            Key::Delete => {
                if b.caret < b.text.len() {
                    b.text.remove(b.caret);
                }
            }
            Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End => {
                b.caret = text_tool::moved(&font, size, b, key);
                self.dirty = None;
                return true;
            }
            Key::Escape => {
                self.cancel_text();
                return true;
            }
            _ => return false,
        }
        self.redraw_text();
        true
    }

    /// A typed character goes into the box (one the stored letters have).
    fn text_typed(&mut self, ch: char) -> bool {
        if self.text.is_none() || ch < ' ' {
            return false;
        }
        let font = self.text_font();
        if text_tool::has(&font, ch) {
            let b = self.text.as_mut().unwrap();
            b.text.insert(b.caret, ch);
            b.caret += 1;
            self.redraw_text();
        }
        true
    }

    /// The text toolbar's place (Bevel95's: at the view's top right, over the picture, so that it
    /// does not lie over where a drawing starts; 98's was a small window of its own the person
    /// could move), when it shows.
    pub fn text_bar(&self) -> Option<Rect> {
        (self.text_toolbar && self.text.is_some()).then(|| {
            let v = self.layout.view;
            Rect::new((v.right() - 4 - TEXT_BAR.0).max(v.x), v.y + 4, TEXT_BAR.0, TEXT_BAR.1)
        })
    }

    /// The toolbar's parts: the size box, Bold, Italic, Underline, then the open list's rows.
    fn text_bar_parts(&self) -> Vec<Rect> {
        let Some(t) = self.text_bar() else { return Vec::new() };
        let (x, y) = (t.x + 4, t.y + 19);
        let mut v = vec![Rect::new(x + 116, y, 44, 21)];
        v.extend((0..3).map(|i| Rect::new(x + 166 + 24 * i, y, 23, 22)));
        if self.size_list {
            v.extend((0..text_tool::SIZES.len() as i32).map(|i| Rect::new(x + 117, y + 21 + 13 * i, 42, 13)));
        }
        v
    }

    fn text_bar_press(&mut self, i: usize) {
        match i {
            0 => {
                self.size_list = !self.size_list;
                self.dirty = None;
                return;
            }
            1 => self.text_style.bold = !self.text_style.bold,
            2 => {}
            3 => self.text_style.underline = !self.text_style.underline,
            _ => self.text_style.size = (i as i32 - 3).clamp(1, 8),
        }
        self.size_list = false;
        self.redraw_text();
    }

    /// The text toolbar, 98's "Fonts" toolbar as far as it applies: its caption, the look's font
    /// (one entry: it cannot be changed), the size list (8 to 64: whole-number enlargements), Bold,
    /// Italic (grayed: no stored italic) and Underline.
    fn paint_text_bar(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let Some(t) = self.text_bar() else { return };
        let c = &theme.colors;
        fb.fill(t, c.face);
        fb.frame(t, c.light, mfc_dark(c, self.era));
        fb.frame(t.inset(1, 1, 1, 1), c.highlight, c.shadow);
        let cap = Rect::new(t.x + 3, t.y + 3, t.w - 6, 13);
        fb.fill(cap, 0xFF80_8080);
        fonts.bold.draw(fb, cap.x + 2, cap.y, "Fonts", c.face);
        let parts = self.text_bar_parts();
        let field = |fb: &mut Framebuffer, r: Rect| {
            fb.fill(r, 0xFFFF_FFFF);
            fb.frame(r, c.shadow, c.highlight);
            fb.frame(r.inset(1, 1, 1, 1), mfc_dark(c, self.era), c.light);
        };
        let face = Rect::new(t.x + 4, parts[0].y, 110, 21);
        field(fb, face);
        fonts.regular.draw(fb, face.x + 4, face.y + 4, text_tool::face(self.era), c.text);
        let size = parts[0];
        field(fb, size);
        fonts.regular.draw(fb, size.x + 4, size.y + 4, &text_tool::SIZES[(self.text_style.size - 1) as usize].to_string(), c.text);
        let arrow = Rect::new(size.right() - 18, size.y + 2, 16, 17);
        fb.fill(arrow, c.face);
        fb.frame(arrow, c.light, mfc_dark(c, self.era));
        fb.frame(arrow.inset(1, 1, 1, 1), c.highlight, c.shadow);
        for k in 0..4 {
            fb.hline(arrow.x + 4 + k, arrow.y + 7 + k, 7 - 2 * k, c.text);
        }
        for (i, on) in [(0, self.text_style.bold), (1, false), (2, self.text_style.underline)] {
            let r = parts[1 + i];
            if on {
                fb.checker(r.inset(1, 1, 1, 1), (r.x, r.y), c.face, c.highlight);
                fb.frame(r, c.shadow, c.highlight);
            } else {
                fb.frame(r, c.highlight, c.shadow);
            }
            let d = i32::from(on);
            art::fonts_button(fb, i, r.x + 4 + d, r.y + 3 + d, i == 1);
        }
        if self.size_list {
            let rows = &parts[4..];
            let list = Rect::new(rows[0].x - 1, rows[0].y - 1, rows[0].w + 2, 13 * rows.len() as i32 + 2);
            fb.fill(list, 0xFFFF_FFFF);
            fb.frame(list, 0xFF00_0000, 0xFF00_0000);
            for (k, r) in rows.iter().enumerate() {
                let chosen = k as i32 + 1 == self.text_style.size;
                if chosen {
                    fb.fill(*r, c.menu_highlight);
                }
                fonts.regular.draw(fb, r.x + 2, r.y, &text_tool::SIZES[k].to_string(), if chosen { c.menu_highlight_text } else { c.text });
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Painting.

    fn paint_tool_box(&self, fb: &mut Framebuffer, theme: &Theme, b: Rect) {
        let c = &theme.colors;
        fb.fill(b, c.face);
        let xp = self.layout.xp;
        for (i, tool) in Tool::ALL.iter().enumerate() {
            let Some(r) = self.layout.tool(i) else { continue };
            let down = *tool == self.tool || self.pressed == Some(Part::Tool(i));
            if xp {
                // XP's flat toolbar buttons (`winxp-truecolor-paint-first-start`): nothing drawn but the
                // picture, the chosen tool in Luna's checked frame (white inside), the one under the
                // pointer in its hot frame, a held one pressed (the rebar's button, `xp_bar`).
                let pressed = self.pressed == Some(Part::Tool(i));
                let hot = self.hover_tool == Some(i);
                let state = match (pressed, *tool == self.tool, hot) {
                    (true, _, _) => Some(2),
                    (false, true, true) => Some(5),
                    (false, true, false) => Some(4),
                    (false, false, true) => Some(1),
                    _ => None,
                };
                if let Some(st) = state {
                    use crate::folder::xp_bar::{Part as Bar, picture};
                    crate::luna::lay_part(fb, crate::luna::Part::Folder(Bar::Button), &picture(Bar::Button), 6, st, (4, 4, 4, 4), r);
                }
                let s = i32::from(down);
                art::tool(fb, i, r.x + 4 + s, r.y + 4 + s);
                continue;
            }
            let (x1, y1) = (r.right() - 1, r.bottom() - 1);
            if down {
                // Each button's checkerboard is counted from its own corner (98's tool buttons).
                fb.checker(Rect::new(r.x + 2, r.y + 2, r.w - 4, r.h - 4), (r.x, r.y), c.highlight, c.face);
                fb.hline(r.x, r.y, r.w - 1, mfc_dark(c, self.era));
                fb.vline(r.x, r.y, r.h - 1, mfc_dark(c, self.era));
                fb.hline(r.x + 1, r.y + 1, r.w - 3, c.shadow);
                fb.vline(r.x + 1, r.y + 1, r.h - 3, c.shadow);
                fb.hline(r.x, y1, r.w, c.highlight);
                fb.vline(x1, r.y, r.h, c.highlight);
            } else {
                fb.hline(r.x, r.y, r.w - 1, c.highlight);
                fb.vline(r.x, r.y, r.h - 1, c.highlight);
                fb.hline(r.x + 1, y1 - 1, r.w - 2, c.shadow);
                fb.vline(x1 - 1, r.y + 1, r.h - 2, c.shadow);
                fb.hline(r.x, y1, r.w, mfc_dark(c, self.era));
                fb.vline(x1, r.y, r.h, mfc_dark(c, self.era));
            }
            let s = i32::from(down);
            art::tool(fb, i, r.x + 4 + s, r.y + 4 + s);
        }
        // The etched lines along its top and bottom.
        fb.hline(b.x, b.y, b.w, c.shadow);
        fb.hline(b.x, b.y + 1, b.w, c.highlight);
        fb.hline(b.x, b.bottom() - 2, b.w, c.shadow);
        fb.hline(b.x, b.bottom() - 1, b.w, c.highlight);
        if let Some(o) = self.layout.options() {
            self.paint_options(fb, theme, o);
        }
    }

    fn paint_options(&self, fb: &mut Framebuffer, theme: &Theme, o: Rect) {
        let c = &theme.colors;
        const NAVY: u32 = 0xFF00_0080;
        // XP's sunken edge starts one pixel further left (`winxp-truecolor-paint-first-start`; the
        // choices stay where they were, PROVISIONAL: no tool's options were captured under XP).
        let edge = if self.layout.xp { Rect::new(o.x - 1, o.y, o.w + 1, o.h) } else { o };
        fb.fill(edge, c.face);
        fb.hline(edge.x, edge.y, edge.w - 1, c.shadow);
        fb.vline(edge.x, edge.y, edge.h - 1, c.shadow);
        fb.hline(edge.x + 1, edge.bottom() - 1, edge.w - 1, c.highlight);
        fb.vline(edge.right() - 1, edge.y + 1, edge.h - 1, c.highlight);
        let chosen = self.option_chosen();
        let rects = self.option_rects();
        let at = |r: Rect| Rect::new(o.x + r.x, o.y + r.y, r.w, r.h);
        let black = 0xFF00_0000;
        match self.tool.options() {
            OptionKind::Nothing => {}
            OptionKind::Opaque => {
                for (i, &r) in rects.iter().enumerate().take(2) {
                    if chosen == Some(i) {
                        fb.fill(at(r), NAVY);
                    }
                    art::opaque(fb, i, o.x + 2 - i as i32, o.y + 5 + 32 * i as i32);
                }
            }
            OptionKind::Eraser => {
                for i in 0..4 {
                    let n = 4 + 2 * i as i32;
                    let (cy, x0) = (9 + 16 * i as i32, 21 - n / 2);
                    let sq = Rect::new(o.x + x0, o.y + cy - n / 2, n, n);
                    if chosen == Some(i) {
                        fb.fill(sq.inset(-3, -3, -3, -3), NAVY);
                        fb.fill(sq, c.highlight);
                    } else {
                        fb.fill(sq, black);
                    }
                }
            }
            OptionKind::Zoom => {
                for i in 0..4 {
                    let on = chosen == Some(i);
                    if on {
                        fb.fill(Rect::new(o.x + 1, o.y + 3 + 16 * i as i32, 39, 13), NAVY);
                    }
                    art::zoom(fb, i, o.x + 9, o.y + 5 + 16 * i as i32, on);
                }
            }
            OptionKind::Brush => {
                for (i, &(x0, y0, n)) in BRUSH_PLACES.iter().enumerate().take(12) {
                    let on = chosen == Some(i);
                    if on {
                        // PROVISIONAL beyond the default: the band behind round 4 as measured.
                        fb.fill(Rect::new(o.x + x0, o.y + y0 + n / 2 - 6, n + 1, 12), NAVY);
                    }
                    let ink = if on { c.highlight } else { black };
                    for (dx, dy) in brush_mask(i) {
                        fb.set(o.x + x0 + dx, o.y + y0 + dy, ink);
                    }
                }
            }
            OptionKind::Airbrush => {
                for (i, cell) in [(-1, 5), (18, 5), (8, 37)].into_iter().enumerate() {
                    let on = chosen == Some(i);
                    if on {
                        fb.fill(at(rects[i]), NAVY);
                    }
                    art::airbrush(fb, i, o.x + cell.0, o.y + cell.1, on);
                }
                // The small spray's picture reaches past the box's left edge: the edge stays.
                fb.vline(edge.x, edge.y, edge.h - 1, c.shadow);
            }
            OptionKind::Width => {
                for i in 0..5 {
                    let w = i as i32 + 1;
                    let y0 = [8, 20, 31, 43, 54][i];
                    let on = chosen == Some(i);
                    if on {
                        // PROVISIONAL beyond width 1: the band reaches 4 above and 5 below.
                        fb.fill(Rect::new(o.x + 3, o.y + y0 - 4, 35, w + 9), NAVY);
                    }
                    fb.fill(Rect::new(o.x + 7, o.y + y0, 27, w), if on { c.highlight } else { black });
                }
            }
            OptionKind::Fill => {
                for (i, &place) in rects.iter().enumerate().take(3) {
                    let on = chosen == Some(i);
                    if on {
                        fb.fill(at(place), NAVY);
                    }
                    let r = Rect::new(o.x + 7, o.y + 8 + 20 * i as i32, 27, 10);
                    let line = if on { c.highlight } else { black };
                    match i {
                        0 => fb.frame(r, line, line),
                        1 => {
                            fb.fill(r, 0xFF80_8080);
                            fb.frame(r, line, line);
                        }
                        _ => fb.fill(r, 0xFF80_8080),
                    }
                }
            }
        }
    }

    fn paint_color_box(&self, fb: &mut Framebuffer, theme: &Theme, b: Rect) {
        let c = &theme.colors;
        fb.fill(b, c.face);
        let cur = Rect::new(b.x, b.y + 7, 31, 32);
        sunken2(fb, cur, c.shadow, c.highlight, mfc_dark(c, self.era), c.face);
        let client = self.layout.client;
        fb.checker(cur.inset(2, 2, 2, 2), (client.x + 1, client.y), c.face, c.highlight);
        for (dx, dy, color) in [(11, 19, self.bg), (4, 12, self.fg)] {
            let r = Rect::new(b.x + dx, b.y + dy, 15, 15);
            fb.fill(r.inset(1, 1, 1, 1), c.face);
            fb.hline(r.x, r.y, r.w, c.highlight);
            fb.vline(r.x, r.y, r.h, c.highlight);
            fb.hline(r.x + 1, r.bottom() - 1, r.w - 1, c.shadow);
            fb.vline(r.right() - 1, r.y + 1, r.h - 1, c.shadow);
            fb.fill(r.inset(2, 2, 2, 2), 0xFF00_0000 | color);
        }
        for (i, &color) in palette(self.edition).iter().enumerate() {
            let Some(r) = self.layout.color(i) else { continue };
            sunken2(fb, r, c.shadow, c.highlight, mfc_dark(c, self.era), c.face);
            fb.fill(r.inset(2, 2, 2, 2), 0xFF00_0000 | color);
        }
        // 95 draws a grey line right of and under the 28 wells (`win95-truecolor-paint-first-start`).
        if self.edition == crate::notepad::Edition::Win95
            && let (Some(first), Some(last)) = (self.layout.color(0), self.layout.color(27))
        {
            fb.vline(last.right(), first.y, last.bottom() - first.y + 1, c.shadow);
            fb.hline(first.x + 1, last.bottom(), last.right() - first.x, c.shadow);
        }
        fb.hline(b.x, b.bottom() - 2, b.w, c.shadow);
        fb.hline(b.x, b.bottom() - 1, b.w, c.highlight);
    }

    /// The status bar's panes: 98's (`Layout::panes`); 95's first pane 4 further in, the others 2 further
    /// right with no gap before the third, all cut before the size grip's room (`win95-truecolor-paint-first-start`).
    fn status_panes(&self) -> Vec<Rect> {
        let mut panes = self.layout.panes(self.screen_w);
        if self.edition == crate::notepad::Edition::Win95
            && let Some(s) = self.layout.status
        {
            let end = s.right() - if self.maximized { 0 } else { 18 };
            for (k, r) in panes.iter_mut().enumerate() {
                match k {
                    0 => *r = Rect::new(r.x + 4, r.y, r.w - 2, r.h),
                    1 => r.x += 2,
                    _ => {}
                }
                r.w = r.w.min(end - r.x);
            }
            panes.retain(|r| r.w > 0);
        }
        panes
    }

    fn paint_status(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, s: Rect) {
        let c = &theme.colors;
        let texts = [self.help_text().to_string(), self.position_text(), self.size_text()];
        if self.layout.xp {
            self.paint_status_xp(fb, fonts, s, &texts);
            return;
        }
        fb.fill(s, c.face);
        let e95 = self.edition == crate::notepad::Edition::Win95;
        for (k, (pane, text)) in self.status_panes().into_iter().zip(texts).enumerate() {
            fb.hline(pane.x, pane.y, pane.w - 1, c.shadow);
            fb.vline(pane.x, pane.y, pane.h - 1, c.shadow);
            fb.hline(pane.x, pane.bottom() - 1, pane.w, c.highlight);
            fb.vline(pane.right() - 1, pane.y, pane.h, c.highlight);
            let inner = pane.inset(1, 1, 1, 1);
            if !text.is_empty() && inner.w > 0 {
                let mut t = Framebuffer::new(inner.w, inner.h, c.face);
                // 2000's Tahoma stands a pixel left and up of 98's MS Sans Serif (`win2000-truecolor-paint-first-start`);
                // 95's words 3 rows lower, and after the pane's picture (PROVISIONAL: 95's status bar letters differ).
                let (tx, ty) = match (self.era, k) {
                    (Era::Win2000, _) => (1, 2),
                    (Era::Win95, 0) => (2, 6),
                    (Era::Win95, _) => (18, 6),
                    _ => (2, 3),
                };
                fonts.regular.draw(&mut t, tx, ty, &text, c.text);
                fb.blit(&t, inner.x, inner.y);
            }
            // 95's pictures before the pointer's place and the size (bitmaps 3551, 3550).
            if e95 && k > 0 {
                let art = if k == 1 { POSITION_95 } else { SIZE_95 };
                for (y, row) in art.rows.iter().enumerate() {
                    for (x, b) in row.bytes().enumerate() {
                        let (px, py) = (pane.x + 1 + x as i32, pane.y + 1 + y as i32);
                        if b == b'#' && pane.contains(px, py) {
                            fb.set(px, py, c.text);
                        }
                    }
                }
            }
        }
        if !self.maximized {
            crate::folder::paint_grip(fb, theme, self.size.0, self.size.1, window::sizable_border(false));
        }
    }

    /// XP's status bar (`winxp-truecolor-paint-first-start`): Luna's background and grip, a divider at
    /// the right end of each pane that ends inside the bar (3 pixels before 98's pane edge), each
    /// pane's words cut at its divider, Tahoma 6 rows down, the first 2 from the bar's left (PROVISIONAL:
    /// the other panes' words 4 after their divider, as XP's Notepad; not captured with words in them).
    fn paint_status_xp(&self, fb: &mut Framebuffer, fonts: &Fonts, s: Rect, texts: &[String; 3]) {
        use crate::folder::xp_files;
        xp_files::paint_status_back(fb, s, self.maximized);
        let end = s.right() - if self.maximized { 0 } else { 13 };
        let mut pen = s.x + 2;
        // Each pane's whole right end (`Layout::panes` cuts them at the bar's end): a divider there
        // when it lies inside the bar, the last one too (maximized: at the bar's very end).
        let first = (s.w - 2 * (PANE_W + 2)).max(self.screen_w / 4 + 6);
        let ends = [s.x + first, s.x + first + 2 + PANE_W, s.x + first + 4 + 2 * PANE_W];
        for (k, text) in texts.iter().enumerate() {
            let divider = (ends[k] <= s.right()).then(|| ends[k] - 3);
            if let Some(d) = divider {
                xp_files::paint_status_divider(fb, d, s);
            }
            // The words run over the divider's first two columns (`first-start`: "Men" cut at x 208).
            let stop = divider.map_or(end, |d| d + 2).min(end);
            if stop > pen && !text.is_empty() {
                let r = Rect::new(pen, s.y, stop - pen, s.h);
                let mut t = Framebuffer::new(r.w, r.h, 0);
                t.blit_part(fb, r, 0, 0);
                fonts.regular.draw(&mut t, 0, 6, text, 0xFF00_0000);
                fb.blit(&t, r.x, r.y);
            }
            if let Some(d) = divider {
                pen = d + 3 + 4;
            } else {
                break;
            }
        }
    }

    fn paint_work(&self, fb: &mut Framebuffer, theme: &Theme) {
        let c = &theme.colors;
        let w = self.layout.work;
        sunken2(fb, w, c.shadow, c.highlight, c.dark_shadow, c.light);
        let v = self.layout.view;
        fb.fill(v, 0xFF80_8080);
        self.paint_canvas(fb, v);
        if let Some(r) = self.handle_rect_resize() {
            dotted(fb, r.intersect(v));
        }
        let xp = self.layout.xp;
        for axis in [Axis::H, Axis::V] {
            if let Some(parts) = self.bar_parts(axis) {
                if xp {
                    self.paint_luna_bar(fb, axis, &parts);
                } else {
                    paint_bar(fb, theme, axis, &parts, self.pressed);
                }
            }
        }
        if let (Some(h), Some(vb)) = (self.layout.hbar, self.layout.vbar) {
            let b = self.layout.bar();
            let corner = Rect::new(vb.x, h.y, b, b);
            if xp {
                crate::luna_scroll::corner(fb, corner);
            } else {
                fb.fill(corner, c.face);
            }
        }
    }

    /// One of XP's themed scroll bars (`luna_scroll`, as XP's Notepad): hot under the pointer, an
    /// arrow or the track pressed while held.
    fn paint_luna_bar(&self, fb: &mut Framebuffer, axis: Axis, parts: &[(ScrollPart, Rect); 5]) {
        use crate::luna_scroll::{self, Arrow, State};
        let vertical = axis == Axis::V;
        let state = |p: ScrollPart, r: Rect| {
            if self.pressed == Some(Part::Scroll(axis, p)) {
                State::Pressed
            } else if crate::luna_controls::is_hot(r) {
                State::Hot
            } else {
                State::Normal
            }
        };
        let bar = if vertical { self.layout.vbar } else { self.layout.hbar };
        let Some(bar) = bar else { return };
        let b = self.layout.bar();
        let track = if vertical { bar.inset(0, b, 0, b) } else { bar.inset(b, 0, b, 0) };
        luna_scroll::track(fb, track, vertical, State::Normal);
        for &(p, r) in parts {
            if r.w <= 0 || r.h <= 0 {
                continue;
            }
            match p {
                ScrollPart::Back => luna_scroll::arrow(fb, r, if vertical { Arrow::Up } else { Arrow::Left }, state(p, r)),
                ScrollPart::Forward => luna_scroll::arrow(fb, r, if vertical { Arrow::Down } else { Arrow::Right }, state(p, r)),
                ScrollPart::Thumb => luna_scroll::thumb(fb, r, vertical, state(p, r)),
                ScrollPart::PageBack | ScrollPart::PageForward if self.pressed == Some(Part::Scroll(axis, p)) => {
                    luna_scroll::track(fb, r, vertical, State::Pressed);
                }
                _ => {}
            }
        }
    }

    /// The outline a handle drag shows: the picture's new size.
    fn handle_rect_resize(&self) -> Option<Rect> {
        let Some(Drag::Resize(_, (w, h))) = self.drag else { return None };
        let (ox, oy) = self.canvas_origin();
        Some(Rect::new(ox, oy, w * self.zoom, h * self.zoom))
    }

    /// The picture (at its zoom) and its handles, inside `clip` only.
    pub fn paint_canvas(&self, fb: &mut Framebuffer, clip: Rect) {
        let clip = clip.intersect(self.layout.view).intersect(Rect::new(0, 0, fb.width, fb.height));
        if clip.w <= 0 || clip.h <= 0 {
            return;
        }
        let canvas = self.canvas_rect().intersect(clip);
        let (ox, oy) = self.canvas_origin();
        let z = self.zoom;
        for y in canvas.y..canvas.bottom() {
            let py = (y - oy) / z;
            let src = (py * self.picture.w) as usize;
            let row = (y * fb.width) as usize;
            for x in canvas.x..canvas.right() {
                fb.pixels[row + x as usize] = self.picture.px[src + ((x - ox) / z) as usize];
            }
        }
        self.paint_selection(fb, canvas, canvas);
        if self.grid && z >= 4 {
            for y in canvas.y..canvas.bottom() {
                for x in canvas.x..canvas.right() {
                    if (x - ox) % z == 0 || (y - oy) % z == 0 {
                        fb.set(x, y, if (x + y) % 2 == 0 { 0xFF80_8080 } else { 0xFFC0_C0C0 });
                    }
                }
            }
        }
        // The Magnifier's box: a black line one pixel wide (98's, over light and dark alike).
        if let Some(b) = self.magnify {
            let r = Rect::new(ox + b.x * z, oy + b.y * z, b.w * z, b.h * z);
            for y in r.y.max(canvas.y)..r.bottom().min(canvas.bottom()) {
                for x in r.x.max(canvas.x)..r.right().min(canvas.right()) {
                    if x == r.x || y == r.y || x == r.right() - 1 || y == r.bottom() - 1 {
                        fb.set(x, y, 0xFF00_0000);
                    }
                }
            }
        }
        for at in [(0, 0), (1, 0), (2, 0), (0, 1), (2, 1), (0, 2), (1, 2), (2, 2)] {
            let r = self.handle_rect(at);
            let active = matches!(at, (2, 1) | (1, 2) | (2, 2));
            // The handles in the system's selection colour: 95's and 98's navy, 2000's 0A246A
            // (`win2000-truecolor-paint-first-start`), XP's 316AC5.
            let handle = match self.edition {
                crate::notepad::Edition::Win2000 => 0xFF0A_246A,
                crate::notepad::Edition::WinXp => 0xFF31_6AC5,
                _ => 0xFF00_0080,
            };
            let mut hb = Framebuffer::new(3, 3, handle);
            if !active {
                hb.fill(Rect::new(1, 1, 2, 2), 0xFFFF_FFFF);
            }
            let part = r.intersect(clip);
            if part.w > 0 && part.h > 0 {
                fb.blit_part(&hb, Rect::new(part.x - r.x, part.y - r.y, part.w, part.h), part.x, part.y);
            }
        }
        self.paint_selection_frame(fb, clip);
        // The text box's caret: one pixel wide, a line high (PROVISIONAL: it does not blink).
        if let Some(b) = &self.text {
            let font = self.text_font();
            let n = self.text_style.size;
            let (k, x) = text_tool::caret_place(&font, n, b);
            let lh = font.height * n;
            if (k as i32 + 1) * lh <= b.rect.h && x <= b.rect.w {
                let r = Rect::new(ox + (b.rect.x + x) * z, oy + (b.rect.y + k as i32 * lh) * z, 1, lh * z).intersect(clip);
                fb.fill(r, 0xFF00_0000);
            }
        }
    }
}

/// The brush shapes' sizes (round 7, 4, 1; square 8, 5, 2; '/' 8, 5, 2; '\' 8, 5, 2).
pub const BRUSH_SIZES: [i32; 12] = [7, 4, 1, 8, 5, 2, 8, 5, 2, 8, 5, 2];

/// Puts the rectangle `r` of `before` back into `p` (same size).
fn restore(p: &mut Picture, before: &Picture, r: Rect) {
    for y in r.y.max(0)..r.bottom().min(p.h) {
        for x in r.x.max(0)..r.right().min(p.w) {
            let i = (y * p.w + x) as usize;
            p.px[i] = before.px[i];
        }
    }
}

/// The rectangle a set of points covers.
fn bounds(pts: &[(i32, i32)]) -> Rect {
    let x0 = pts.iter().map(|p| p.0).min().unwrap_or(0);
    let y0 = pts.iter().map(|p| p.1).min().unwrap_or(0);
    let x1 = pts.iter().map(|p| p.0).max().unwrap_or(-1);
    let y1 = pts.iter().map(|p| p.1).max().unwrap_or(-1);
    Rect::new(x0, y0, x1 - x0 + 1, y1 - y0 + 1)
}

/// Where each brush shape stands in its options box (left, top, size).
const BRUSH_PLACES: [(i32, i32, i32); 12] =
    [(4, 5, 7), (18, 7, 4), (33, 8, 1), (3, 21, 8), (18, 22, 5), (32, 24, 2), (3, 37, 8), (18, 38, 5), (32, 40, 2), (3, 53, 8), (18, 54, 5), (32, 56, 2)];

/// The pixels of brush shape `i` (0..12) in its n x n box (98's masks, measured).
pub fn brush_mask(i: usize) -> Vec<(i32, i32)> {
    let n = BRUSH_PLACES[i].2;
    let all = (0..n).flat_map(|y| (0..n).map(move |x| (x, y)));
    match i {
        0 => all.filter(|&(x, y)| !matches!((x.min(6 - x), y.min(6 - y)), (0, 0) | (0, 1) | (1, 0))).collect(),
        1 => all.filter(|&(x, y)| !matches!((x.min(3 - x), y.min(3 - y)), (0, 0))).collect(),
        2..=5 => all.collect(),
        6..=8 => (0..n).map(|k| (k, n - 1 - k)).collect(),
        _ => (0..n).map(|k| (k, k)).collect(),
    }
}

/// The short name the File menu shows for a recent file.
fn short_name(path: &str) -> String {
    file::recent_label(path).replace('&', "&&")
}

/// A sunken edge two pixels deep: outer `so`/`ho`, inner `si`/`hi` (Windows' client edge and
/// the color box's wells).
fn sunken2(fb: &mut Framebuffer, r: Rect, so: u32, ho: u32, si: u32, hi: u32) {
    fb.hline(r.x, r.y, r.w - 1, so);
    fb.vline(r.x, r.y, r.h - 1, so);
    fb.hline(r.x, r.bottom() - 1, r.w, ho);
    fb.vline(r.right() - 1, r.y, r.h, ho);
    let i = r.inset(1, 1, 1, 1);
    fb.hline(i.x, i.y, i.w - 1, si);
    fb.vline(i.x, i.y, i.h - 1, si);
    fb.hline(i.x, i.bottom() - 1, i.w, hi);
    fb.vline(i.right() - 1, i.y, i.h, hi);
}

/// A dotted outline (PROVISIONAL: the handle drag's outline was not captured).
fn dotted(fb: &mut Framebuffer, r: Rect) {
    if r.w <= 0 || r.h <= 0 {
        return;
    }
    for x in r.x..r.right() {
        for y in [r.y, r.bottom() - 1] {
            if (x + y) % 2 == 0 {
                fb.set(x, y, 0xFF00_0000);
            }
        }
    }
    for y in r.y..r.bottom() {
        for x in [r.x, r.right() - 1] {
            if (x + y) % 2 == 0 {
                fb.set(x, y, 0xFF00_0000);
            }
        }
    }
}

/// A scroll bar: its arrows, the dotted track and the thumb.
fn paint_bar(fb: &mut Framebuffer, theme: &Theme, axis: Axis, parts: &[(ScrollPart, Rect); 5], pressed: Option<Part>) {
    let c = &theme.colors;
    let held = |p: ScrollPart| pressed == Some(Part::Scroll(axis, p));
    for &(p, r) in parts {
        match p {
            ScrollPart::PageBack | ScrollPart::PageForward => {
                let color = |x: i32, y: i32| if (x + y) % 2 == 0 { c.highlight } else { c.face };
                for y in r.y..r.bottom() {
                    for x in r.x..r.right() {
                        fb.set(x, y, if held(p) { c.dark_shadow } else { color(x, y) });
                    }
                }
            }
            ScrollPart::Thumb => {
                fb.fill(r, c.face);
                fb.frame(r, c.light, c.dark_shadow);
                fb.frame(r.inset(1, 1, 1, 1), c.highlight, c.shadow);
            }
            ScrollPart::Back | ScrollPart::Forward => {
                fb.fill(r, c.face);
                let down = held(p);
                if down {
                    fb.frame(r, c.shadow, c.shadow);
                } else {
                    fb.frame(r, c.light, c.dark_shadow);
                    fb.frame(r.inset(1, 1, 1, 1), c.highlight, c.shadow);
                }
                let s = i32::from(down);
                let back = p == ScrollPart::Back;
                for k in 0..4 {
                    let len = if back { 2 * k + 1 } else { 7 - 2 * k };
                    match axis {
                        Axis::V => fb.hline(r.x + 7 - len / 2 + s, r.y + 6 + k + s, len, c.text),
                        Axis::H => fb.vline(r.x + 5 + i32::from(!back) + k + s, r.y + 7 - len / 2 + s, len, c.text),
                    }
                }
            }
        }
    }
}

fn button_for(part: Part) -> Option<TitleButton> {
    match part {
        Part::Minimize => Some(TitleButton::Minimize),
        Part::Maximize => Some(TitleButton::Maximize),
        Part::Close => Some(TitleButton::Close),
        _ => None,
    }
}

/// The shortcut keys (98's ACCELERATOR table) of the commands the first version has; 95's swap
/// Ctrl+A and Ctrl+L (Select All Ctrl+L, Color Box Ctrl+A), 2000's and XP's Repeat is Ctrl+Y; the
/// three add Ctrl+P (Print) and Ctrl+W (Stretch/Skew), shown in their menus.
fn shortcut(edition: crate::notepad::Edition, key: Key, mods: Mods) -> Option<Command> {
    use crate::notepad::Edition;
    let Key::Other(vk) = key else { return None };
    let letter = |c: u8| vk == u16::from(c);
    if mods.ctrl && !mods.shift && edition != Edition::Win98 {
        match vk {
            v if v == u16::from(b'P') => return Some(Command::Print),
            v if v == u16::from(b'W') => return Some(Command::StretchSkew),
            v if v == u16::from(b'A') && edition == Edition::Win95 => return Some(Command::ColorBox),
            v if v == u16::from(b'L') && edition == Edition::Win95 => return Some(Command::SelectAll),
            v if v == u16::from(b'Y') && edition.lucida() => return Some(Command::Repeat),
            _ => {}
        }
    }
    if edition.lucida() && !mods.ctrl && vk == 0x73 {
        return None;
    }
    Some(match (mods.ctrl, mods.shift) {
        (true, false) if letter(b'N') => Command::New,
        (true, false) if letter(b'O') => Command::Open,
        (true, false) if letter(b'S') => Command::Save,
        (true, false) if letter(b'Z') => Command::Undo,
        (true, false) if letter(b'X') => Command::Cut,
        (true, false) if letter(b'C') => Command::Copy,
        (true, false) if letter(b'V') => Command::Paste,
        (true, false) if letter(b'A') => Command::SelectAll,
        (true, false) if letter(b'T') => Command::ToolBox,
        (true, false) if letter(b'L') => Command::ColorBox,
        (true, false) if letter(b'G') => Command::ShowGrid,
        (true, false) if letter(b'F') => Command::ViewBitmap,
        (true, false) if letter(b'R') => Command::FlipRotate,
        (true, false) if letter(b'I') => Command::InvertColors,
        (true, false) if letter(b'E') => Command::Attributes,
        (true, true) if letter(b'N') => Command::ClearImage,
        (true, false) if vk == 0x21 => Command::NormalSize,
        (true, false) if vk == 0x22 => Command::LargeSize,
        (false, false) if vk == 0x73 => Command::Repeat,
        _ => return None,
    })
}

impl Form for PaintWindow {
    type Part = Part;

    fn title(&self) -> &str {
        &self.title
    }
    fn size(&self) -> (i32, i32) {
        self.size
    }

    fn layout(&mut self, fonts: &Fonts) {
        let d = window::sizable_border(self.maximized) - window::FRAME;
        self.titles.rects = window::menu_bar_layout(fonts, self.titles()).into_iter().map(|r| Rect::new(r.x + d, r.y + d, r.w, r.h)).collect();
        self.relayout();
    }

    fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
        let pressed = self.pressed.and_then(button_for);
        window::paint_sizable_frame(fb, theme, fonts, self.era, &self.title, &self.icon, self.active, pressed, self.maximized);
        let keys = self.era != Era::Win2000 || self.titles.keys;
        window::paint_menu_bar(fb, theme, fonts, self.era, self.titles(), &self.titles.rects, &self.title_looks(), keys, self.active);
        if let Some(b) = self.layout.tool_box {
            self.paint_tool_box(fb, theme, b);
        }
        self.paint_work(fb, theme);
        self.paint_text_bar(fb, theme, fonts);
        if let Some(b) = self.layout.color_box {
            self.paint_color_box(fb, theme, b);
        }
        if let Some(s) = self.layout.status {
            self.paint_status(fb, theme, fonts, s);
        }
    }

    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        if let Some(i) = self.titles.rects.iter().position(|r| r.contains(x, y)) {
            return Some(Part::Menu(i));
        }
        for p in [Part::Minimize, Part::Maximize, Part::Close] {
            if self.rect(p).is_some_and(|r| r.contains(x, y)) {
                return Some(p);
            }
        }
        let f = window::sizable_border(self.maximized);
        if Rect::new(f + 2, f + 1, 16, 16).contains(x, y) {
            return Some(Part::Icon);
        }
        if let Some(i) = (0..16).find(|&i| self.layout.tool(i).is_some_and(|r| r.contains(x, y))) {
            return Some(Part::Tool(i));
        }
        if let Some(o) = self.layout.options()
            && let Some(i) = self.option_rects().iter().position(|r| Rect::new(o.x + r.x, o.y + r.y, r.w, r.h).contains(x, y))
        {
            return Some(Part::Option(i));
        }
        if let Some(i) = (0..PALETTE.len()).find(|&i| self.layout.color(i).is_some_and(|r| r.contains(x, y))) {
            return Some(Part::Color(i));
        }
        if let Some(t) = self.text_bar()
            && (t.contains(x, y) || self.size_list)
        {
            if let Some(i) = self.text_bar_parts().iter().position(|r| r.contains(x, y)) {
                return Some(Part::TextBar(i));
            }
            if t.contains(x, y) {
                return Some(Part::TextBar(usize::MAX));
            }
        }
        if self.tool == Tool::Text && self.text_at(x, y).is_some() && self.layout.view.contains(x, y) {
            return Some(Part::Canvas);
        }
        // The selection's handles may stand over the margin (and over the canvas's own handles).
        if self.selecting() && (self.sel_handle_at(x, y).is_some() || self.sel_inside(x, y)) && self.layout.view.contains(x, y) {
            return Some(Part::Canvas);
        }
        if let Some(h) = self.handle_at(x, y) {
            return Some(Part::Handle(h));
        }
        for axis in [Axis::H, Axis::V] {
            if let Some(parts) = self.bar_parts(axis)
                && let Some(&(p, _)) = parts.iter().find(|(_, r)| r.contains(x, y))
            {
                return Some(Part::Scroll(axis, p));
            }
        }
        if self.layout.view.contains(x, y) && self.canvas_rect().contains(x, y) {
            return Some(Part::Canvas);
        }
        None
    }

    fn rect(&self, part: Part) -> Option<Rect> {
        if let Some(b) = button_for(part) {
            return Some(window::sizable_button_rect(self.size.0, self.maximized, b));
        }
        match part {
            Part::Menu(i) => self.title_rect(i),
            Part::Tool(i) => self.layout.tool(i),
            Part::Color(i) => self.layout.color(i),
            Part::Scroll(axis, p) => self.bar_parts(axis).and_then(|parts| parts.iter().find(|(q, _)| *q == p).map(|(_, r)| *r)),
            Part::Canvas => Some(self.canvas_rect().intersect(self.layout.view)),
            _ => None,
        }
    }

    fn enabled(&self, _part: Part) -> bool {
        true
    }
    fn focus(&self) -> Part {
        Part::Canvas
    }
    fn set_focus(&mut self, _part: Part) {}
    fn tab_stops(&self) -> Vec<Part> {
        Vec::new()
    }
    fn set_pressed(&mut self, part: Option<Part>) {
        self.pressed = part;
    }
    fn show_keys(&mut self) {}
    fn enter(&self) -> Part {
        Part::Canvas
    }
    fn escape(&self) -> Part {
        Part::Canvas
    }

    fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
        self.dirty = None;
        if let Some(i) = self.titles.chosen.filter(|_| !self.titles.open) {
            let n = self.titles().len();
            match key {
                Key::Left => self.titles.chosen = Some((i + n - 1) % n),
                Key::Right => self.titles.chosen = Some((i + 1) % n),
                Key::Up | Key::Down | Key::Enter => return Some(self.open_by_key(i)),
                Key::Modifier => {}
                Key::Other(vk) if (u16::from(b'A')..=u16::from(b'Z')).contains(&vk) => {}
                _ => self.leave_menus(),
            }
            return Some(Vec::new());
        }
        if key != Key::Modifier {
            self.titles.keys = false;
        }
        if self.text_key(key, mods) {
            return Some(Vec::new());
        }
        if key == Key::Escape {
            self.drag = None;
            self.cancel_multi();
            self.cancel_stroke();
            // Esc ends the selection: dropped where it stands (notes §4.13, `sel-4-esc`).
            self.drop_selection();
            return Some(Vec::new());
        }
        let c = match key {
            Key::Delete if !mods.ctrl && !mods.shift => Some(Command::ClearSelection),
            Key::F4 if !mods.ctrl && !mods.shift => Some(Command::Repeat),
            _ => shortcut(self.edition, key, mods),
        };
        if let Some(c) = c {
            return Some(vec![Effect::Activate(Part::Ask(c))]);
        }
        Some(Vec::new())
    }

    fn alt_key(&mut self, key: Key) -> bool {
        if key == Key::Modifier {
            self.titles.keys = true;
        }
        false
    }

    fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
        if ch == ' ' {
            return vec![Effect::Activate(Part::KeyMenu)];
        }
        // The title whose access key (the letter after "&") is `ch`.
        let lower = ch.to_ascii_lowercase();
        match self.titles().iter().position(|t| t.split('&').nth(1).and_then(|s| s.chars().next()).is_some_and(|k| k.to_ascii_lowercase() == lower)) {
            Some(i) => self.open_by_key(i),
            None => Vec::new(),
        }
    }

    fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
        if self.titles.chosen.is_some() && !self.titles.open && ch.is_ascii_alphabetic() {
            return self.access(ch);
        }
        self.dirty = None;
        self.text_typed(ch);
        Vec::new()
    }

    fn space(&mut self) -> Vec<Effect<Part>> {
        Vec::new()
    }

    fn menu_key(&mut self) -> Vec<Effect<Part>> {
        if self.titles.chosen.is_some() {
            self.leave_menus();
        } else {
            self.back_to_bar(0);
        }
        Vec::new()
    }

    fn press(&mut self, part: Option<Part>, x: i32, y: i32) -> Press<Part> {
        self.dirty = None;
        self.leave_menus();
        match part {
            Some(p @ (Part::Minimize | Part::Maximize | Part::Close)) => Press::Hold(p),
            Some(p @ (Part::Icon | Part::Menu(_))) => Press::Act(p),
            Some(Part::Tool(i)) => {
                self.finish_multi();
                self.drop_selection();
                self.tool = Tool::ALL[i];
                self.magnify = None;
                Press::Done
            }
            Some(Part::Option(i)) => {
                self.choose_option(i);
                self.redraw_text();
                Press::Done
            }
            Some(Part::Color(i)) => {
                self.fg = palette(self.edition)[i];
                self.redraw_text();
                Press::Done
            }
            Some(Part::Handle(h)) => {
                self.drag = Some(Drag::Resize(h, (self.picture.w, self.picture.h)));
                Press::Grab(Part::Handle(h), 0)
            }
            Some(Part::Scroll(axis, ScrollPart::Thumb)) => {
                let (grab, from) = match axis {
                    Axis::H => (x, self.scroll.0),
                    Axis::V => (y, self.scroll.1),
                };
                self.drag = Some(Drag::Thumb(axis, grab, from));
                Press::Grab(Part::Scroll(axis, ScrollPart::Thumb), 0)
            }
            Some(Part::Scroll(axis, p)) => {
                // One step per press (98 repeats while held: PROVISIONAL, no repeat yet).
                let v = self.layout.view;
                let (page, line, pos) = match axis {
                    Axis::H => (v.w, (v.w / 10).max(1), self.scroll.0),
                    Axis::V => (v.h, (v.h / 10).max(1), self.scroll.1),
                };
                let to = match p {
                    ScrollPart::Back => pos - line,
                    ScrollPart::Forward => pos + line,
                    ScrollPart::PageBack => pos - page,
                    _ => pos + page,
                };
                self.scroll_to(axis, to);
                Press::Hold(Part::Scroll(axis, p))
            }
            // The left button during a right-button line or shape cancels it.
            Some(Part::Canvas) if self.stroke.as_ref().is_some_and(|s| s.right) => {
                self.cancel_stroke();
                Press::Done
            }
            Some(Part::TextBar(i)) => {
                if i < 4 + text_tool::SIZES.len() {
                    self.text_bar_press(i);
                }
                Press::Done
            }
            Some(Part::Canvas) if self.text_press(x, y) => Press::Grab(Part::Canvas, 0),
            Some(Part::Canvas) if self.sel_press(x, y) => Press::Grab(Part::Canvas, 0),
            Some(Part::Canvas) if self.multi_press(x, y, false) => Press::Grab(Part::Canvas, 0),
            Some(Part::Canvas) if self.start_stroke(x, y, false) && self.stroke.is_some() => Press::Grab(Part::Canvas, 0),
            Some(Part::Canvas) => Press::Done,
            None => Press::Nothing,
            Some(_) => Press::Done,
        }
    }

    fn release(&mut self, _part: Part) -> Vec<Effect<Part>> {
        match _part {
            Part::Minimize | Part::Maximize | Part::Close => vec![Effect::Activate(_part)],
            _ => Vec::new(),
        }
    }

    fn double_click(&mut self, x: i32, y: i32) -> Option<Vec<Effect<Part>>> {
        // A double click closes the Polygon back to its first corner (notes §4.12).
        if self.multi.as_ref().is_some_and(|m| m.kind == MultiKind::Polygon) {
            self.dirty = None;
            self.finish_multi();
            return Some(Vec::new());
        }
        if self.hit(x, y) == Some(Part::Icon) {
            return Some(vec![Effect::Close]);
        }
        if self.hit(x, y).is_none() && kit::TITLE_ROWS.contains(&y) {
            return Some(vec![Effect::Activate(Part::Maximize)]);
        }
        None
    }

    fn drag(&mut self, _part: Part, _grab_y: i32, _value: i32, x: i32, y: i32) -> bool {
        self.dirty = None;
        if self.text_drag.is_some() {
            return self.text_drag_to(x, y);
        }
        if self.sel_drag.is_some() {
            return self.sel_drag_to(x, y);
        }
        if self.multi.as_ref().is_some_and(|m| m.held) {
            return self.multi_drag(x, y);
        }
        if self.stroke.as_ref().is_some_and(|s| !s.right) {
            return self.continue_stroke(x, y);
        }
        match self.drag {
            Some(Drag::Resize(h, size)) => {
                let new = self.resize_size(h, x, y);
                self.drag = Some(Drag::Resize(h, new));
                new != size
            }
            Some(Drag::Thumb(axis, grab, from)) => {
                let Some(parts) = self.bar_parts(axis) else { return false };
                let (track, t) = (parts[3].1.x.min(parts[2].1.x), parts[2].1);
                let _ = track;
                let (cw, ch) = self.content();
                let v = self.layout.view;
                let (total, page, span) = match axis {
                    Axis::H => (cw, v.w, parts[1].1.x - parts[0].1.right() - t.w),
                    Axis::V => (ch, v.h, parts[1].1.y - parts[0].1.bottom() - t.h),
                };
                let moved = match axis {
                    Axis::H => x - grab,
                    Axis::V => y - grab,
                };
                let range = total - page;
                self.scroll_to(axis, from + (moved * range + span.max(1) / 2 * moved.signum()) / span.max(1))
            }
            None => false,
        }
    }

    fn dropped(&mut self, _part: Part, x: i32, y: i32) -> Vec<Effect<Part>> {
        self.dirty = None;
        if self.text_drag.is_some() {
            self.text_release(x, y);
            return Vec::new();
        }
        if self.sel_drag.is_some() {
            self.sel_release(x, y);
            return Vec::new();
        }
        if self.multi.as_ref().is_some_and(|m| m.held) {
            self.multi_drop(x, y);
            return Vec::new();
        }
        if self.stroke.as_ref().is_some_and(|s| !s.right) {
            self.continue_stroke(x, y);
            self.end_stroke();
            return Vec::new();
        }
        if let Some(Drag::Resize(h, _)) = self.drag {
            let (w, hh) = self.resize_size(h, x, y);
            if (w, hh) != (self.picture.w, self.picture.h) {
                let after = self.picture.resized(w, hh, self.bg);
                self.history.record(&self.picture, &after, Rect::new(0, 0, w, hh));
                self.picture = after;
            }
        }
        self.drag = None;
        self.relayout();
        Vec::new()
    }

    fn button(&mut self, button: Button, down: bool, x: i32, y: i32) -> Vec<Effect<Part>> {
        self.dirty = None;
        if button != Button::Right {
            return Vec::new();
        }
        // The right button draws in the background color (98's rule for every tool).
        // The right button during a left-button line or shape cancels it.
        if down && self.stroke.as_ref().is_some_and(|s| !s.right) {
            self.cancel_stroke();
            return Vec::new();
        }
        // The right button starts (or goes on with) a Polygon or a Curve in the background color.
        if down && self.stroke.is_none() && self.hit(x, y) == Some(Part::Canvas) && self.multi_press(x, y, true) {
            return Vec::new();
        }
        if !down && self.multi.as_ref().is_some_and(|m| m.held) {
            self.multi_drop(x, y);
            return Vec::new();
        }
        if down && self.stroke.is_none() && self.hit(x, y) == Some(Part::Canvas) && self.start_stroke(x, y, true) {
            return Vec::new();
        }
        if !down && self.stroke.as_ref().is_some_and(|s| s.right) {
            self.continue_stroke(x, y);
            self.end_stroke();
            self.dirty = None;
            return Vec::new();
        }
        if down && let Some(Part::Color(i)) = self.hit(x, y) {
            self.bg = palette(self.edition)[i];
            self.redraw_text();
            return Vec::new();
        }
        if !down && kit::TITLE_ROWS.contains(&y) && matches!(self.hit(x, y), None | Some(Part::Icon)) {
            return vec![Effect::Activate(Part::TitleMenu)];
        }
        Vec::new()
    }

    fn set_active(&mut self, active: bool) {
        self.dirty = None;
        self.end_stroke();
        self.active = active;
        if !active {
            self.leave_menus();
            self.titles.hot = None;
        }
    }

    fn hover(&mut self, x: i32, y: i32) -> bool {
        self.dirty = None;
        if self.stroke.as_ref().is_some_and(|s| s.right) {
            return self.continue_stroke(x, y);
        }
        // A Polygon's or Curve's point held by the right button follows the pointer.
        if self.multi.as_ref().is_some_and(|m| m.held) {
            return self.multi_drag(x, y);
        }
        let part = self.hit(x, y);
        let tool = match part {
            Some(Part::Tool(i)) => Some(i),
            _ => None,
        };
        let at = (self.layout.view.contains(x, y) && self.canvas_rect().contains(x, y)).then(|| self.picture_point(x, y));
        let hot = match part {
            Some(Part::Menu(i)) => Some(i),
            _ => None,
        };
        let hot_changed = std::mem::replace(&mut self.titles.hot, hot) != hot && self.era == Era::Win2000;
        let magnify = self.magnifier_box(x, y);
        let old_box = std::mem::replace(&mut self.magnify, magnify);
        let box_changed = old_box != magnify;
        let changed = tool != self.hover_tool || at != self.pointer_at || hot_changed || box_changed;
        // Only the status bar's panes change (unless a menu title lights): painted alone.
        // (XP's tool buttons light under the pointer: the whole window then.)
        let tool_lit = self.layout.xp && tool != self.hover_tool;
        if changed && !hot_changed && !tool_lit {
            let panes = self.layout.panes(self.screen_w);
            let mut parts = Vec::new();
            if box_changed {
                parts.extend([old_box, magnify].into_iter().flatten().map(|b| self.on_window(b)).filter(|r| r.w > 0 && r.h > 0));
            }
            if tool != self.hover_tool {
                parts.extend(panes.first().copied());
            }
            if at != self.pointer_at {
                parts.extend(panes.get(1).copied());
            }
            self.dirty = Some(parts);
        }
        self.hover_tool = tool;
        self.pointer_at = at;
        changed
    }

    fn pointer_left(&mut self) -> bool {
        self.dirty = None;
        let changed = self.hover_tool.is_some() || self.pointer_at.is_some() || self.magnify.is_some() || (self.titles.hot.is_some() && self.era == Era::Win2000);        self.magnify = None;
        self.hover_tool = None;
        self.pointer_at = None;
        self.titles.hot = None;
        changed
    }

    fn wheel(&mut self, notches: i32) {
        self.dirty = None;
        let line = (self.layout.view.h / 10).max(1);
        self.scroll_to(Axis::V, self.scroll.1 - notches * 3 * line);
    }

    fn pointer(&self, x: i32, y: i32) -> Pointer {
        match self.hit(x, y) {
            Some(Part::Handle(Handle::Right)) => Pointer::SizeWE,
            Some(Part::Canvas) if self.tool == Tool::Text => match self.text_at(x, y) {
                Some(Ok((0, 0) | (2, 2))) => Pointer::Drawn(&art::CURSOR_SIZE_NWSE),
                Some(Ok((2, 0) | (0, 2))) => Pointer::Drawn(&art::CURSOR_SIZE_NESW),
                Some(Ok((_, 1))) => Pointer::Drawn(&art::CURSOR_SIZE_WE),
                Some(Ok(_)) => Pointer::Drawn(&art::CURSOR_SIZE_NS),
                Some(Err(true)) => Pointer::Drawn(&art::CURSOR_MOVE),
                Some(Err(false)) => Pointer::Text,
                None => self.tool_pointer(),
            },
            Some(Part::Canvas) if self.selecting() => match self.sel_handle_at(x, y) {
                Some((0, 0) | (2, 2)) => Pointer::Drawn(&art::CURSOR_SIZE_NWSE),
                Some((2, 0) | (0, 2)) => Pointer::Drawn(&art::CURSOR_SIZE_NESW),
                Some((_, 1)) => Pointer::Drawn(&art::CURSOR_SIZE_WE),
                Some(_) => Pointer::Drawn(&art::CURSOR_SIZE_NS),
                None if self.sel_inside(x, y) => Pointer::Drawn(&art::CURSOR_MOVE),
                None => self.tool_pointer(),
            },
            Some(Part::Canvas) => self.tool_pointer(),
            _ => Pointer::Arrow,
        }
    }

    fn mouse_mods(&mut self, mods: Mods) {
        self.ctrl = mods.ctrl;
    }

    fn take_dirty(&mut self) -> Option<Vec<Rect>> {
        self.dirty.take()
    }

    /// A part of the canvas (the picture and its handles) or of the status bar.
    fn paint_part(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, part: Rect) -> bool {
        let within = |o: Rect| part.x >= o.x && part.y >= o.y && part.right() <= o.right() && part.bottom() <= o.bottom();
        if within(self.layout.view) {
            self.paint_canvas(fb, part);
            if self.text_bar().is_some_and(|t| t.intersect(part).w > 0 && t.intersect(part).h > 0) {
                self.paint_text_bar(fb, theme, fonts);
            }
            return true;
        }
        match self.layout.status {
            Some(s) if within(s) => {
                self.paint_status(fb, theme, fonts, s);
                true
            }
            _ => false,
        }
    }
}

trait Intersect {
    fn intersect(&self, o: Rect) -> Rect;
}

impl Intersect for Rect {
    fn intersect(&self, o: Rect) -> Rect {
        let (x0, y0) = (self.x.max(o.x), self.y.max(o.y));
        let (x1, y1) = (self.right().min(o.right()), self.bottom().min(o.bottom()));
        Rect::new(x0, y0, (x1 - x0).max(0), (y1 - y0).max(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An outside audit of 2026-12-03: the print size Save writes is the picture's own: 96 dpi for
    /// a new picture and after File > New or another opened picture; an opened bitmap's own is set
    /// by the Windows side after `opened` and kept through drawing and Save As.
    #[test]
    fn the_print_size_follows_the_picture() {
        let mut w = PaintWindow::new(Era::Win98, (10, 8));
        assert_eq!(w.resolution, bmp::Resolution::DEFAULT);
        let dpi300 = bmp::Resolution { x: 11811, y: 11811 };
        w.opened(Picture::new(4, 4, 0xFFFFFF), "C:\\x\\photo.bmp", true);
        w.resolution = dpi300;
        w.saved_as("C:\\x\\copy.bmp");
        assert_eq!(w.resolution, dpi300, "kept through Save As");
        assert_eq!(bmp::resolution_of(&bmp::write24_at(&w.picture, w.resolution)), Some(dpi300));
        w.new_picture();
        assert_eq!(w.resolution, bmp::Resolution::DEFAULT, "a new picture: 96 dpi");
        w.resolution = dpi300;
        w.opened(Picture::new(4, 4, 0xFFFFFF), "C:\\x\\holiday.jpg", false);
        assert_eq!(w.resolution, bmp::Resolution::DEFAULT, "another picture opened starts at 96 dpi");
    }

    /// The Polygon closes at a double click into one Undo step (style 2: the inside in the other
    /// color); the Curve ends at its second bend; Esc takes an unfinished one away; the Airbrush
    /// sprays at the click and on at each tick, inside its disc, as one Undo step.
    #[test]
    fn polygon_curve_and_airbrush() {
        let mut w = PaintWindow::new(Era::Win98, (60, 60));
        w.set_size((400, 400), false);
        let (ox, oy) = w.canvas_origin();
        let at = |x: i32, y: i32| (ox + x, oy + y);
        let blank = w.picture.clone();
        // Polygon, style 2 (outline black, inside white→ choose a red background).
        w.tool = Tool::Polygon;
        w.options.fill = 1;
        w.bg = 0xFF0000;
        let (x, y) = at(10, 10);
        assert!(matches!(w.press(Some(Part::Canvas), x, y), Press::Grab(..)));
        let (x, y) = at(40, 10);
        w.drag(Part::Canvas, 0, 0, x, y);
        w.dropped(Part::Canvas, x, y);
        let (x, y) = at(40, 40);
        w.press(Some(Part::Canvas), x, y);
        w.dropped(Part::Canvas, x, y);
        assert_eq!(w.history.len(), 0, "still open");
        w.double_click(x, y);
        assert_eq!(w.history.len(), 1, "one step");
        assert_eq!(w.picture.get(10, 10), Some(0xFF00_0000), "a corner in the line's color");
        assert_eq!(w.picture.get(35, 20), Some(0xFFFF_0000), "inside in the other color");
        assert_eq!(w.picture.get(15, 35), Some(0xFFFF_FFFF), "outside untouched");
        w.command(Command::Undo);
        assert_eq!(w.picture, blank);
        // Curve: a line, one bend, a second bend at the same place: ends.
        w.tool = Tool::Curve;
        let (x, y) = at(5, 50);
        w.press(Some(Part::Canvas), x, y);
        let (x, y) = at(55, 50);
        w.dropped(Part::Canvas, x, y);
        let (x, y) = at(30, 20);
        w.press(Some(Part::Canvas), x, y);
        w.dropped(Part::Canvas, x, y);
        assert_eq!(w.history.len(), 0);
        w.press(Some(Part::Canvas), x, y);
        w.dropped(Part::Canvas, x, y);
        assert_eq!(w.history.len(), 1, "the second bend ends it");
        assert_eq!(w.picture.get(5, 50), Some(0xFF00_0000));
        assert_eq!(w.picture.get(30, 50), Some(0xFFFF_FFFF), "bent away from the straight line");
        // Esc takes an unfinished curve away.
        let before = w.picture.clone();
        let (x, y) = at(5, 5);
        w.press(Some(Part::Canvas), x, y);
        let (x, y) = at(50, 5);
        w.dropped(Part::Canvas, x, y);
        w.key(Key::Escape, Mods::default());
        assert_eq!(w.picture, before);
        // Airbrush: a click sprays, a tick sprays more, all inside the small disc; one step.
        w.tool = Tool::Airbrush;
        let n0 = w.history.len();
        let (x, y) = at(30, 30);
        w.press(Some(Part::Canvas), x, y);
        assert!(w.spraying());
        let count = |p: &Picture| p.px.iter().zip(&before.px).filter(|(a, b)| a != b).count();
        let first = count(&w.picture);
        assert!((1..=10).contains(&first), "{first}");
        for _ in 0..10 {
            assert!(w.spray_tick());
        }
        let later = count(&w.picture);
        assert!(later > first);
        for (i, (a, b)) in w.picture.px.iter().zip(&before.px).enumerate() {
            if a != b {
                let (px, py) = (i as i32 % 60 - 30, i as i32 / 60 - 30);
                assert!(px * px + py * py <= 4 * 4 + 4, "({px},{py}) outside the disc");
            }
        }
        w.dropped(Part::Canvas, x, y);
        assert!(!w.spraying() && !w.spray_tick());
        assert_eq!(w.history.len(), n0 + 1);
    }

    /// A change marks the picture; Undo back to the start still counts (as 98's MFC did); New, an
    /// opened file and a save clear the mark; the title follows the file.
    #[test]
    fn a_changed_picture_is_marked_until_saved() {
        let mut w = PaintWindow::new(Era::Win98, (10, 8));
        assert!(!w.modified());
        assert_eq!(w.title(), "untitled - Paint");
        let before = w.picture.clone();
        w.picture.set(1, 1, 0);
        w.history.record(&before, &w.picture, Rect::new(1, 1, 1, 1));
        assert!(w.modified());
        assert_eq!(w.save_question(), "Save changes to untitled?");
        w.saved_as("C:\\pics\\cat.bmp");
        assert!(!w.modified());
        assert_eq!(w.title(), "cat - Paint");
        assert_eq!(w.recent, vec!["C:\\pics\\cat.bmp".to_string()]);
        assert_eq!(w.save_question(), "Save changes to C:\\pics\\cat.bmp?");
        w.command(Command::Undo);
        assert!(w.modified());
        w.new_picture();
        assert!(!w.modified() && !w.history.can_undo());
        assert_eq!((w.picture.w, w.picture.h, w.path.clone()), (10, 8, None));
        assert_eq!(w.title(), "untitled - Paint");
        w.opened(Picture::new(3, 2, 0xFF0000), "D:\\x.png", false);
        assert!(!w.modified());
        assert_eq!(w.title(), "x - Paint");
        assert_eq!(w.recent[0], "D:\\x.png");
        assert!(w.enabled(Command::Recent(1)) && !w.enabled(Command::Recent(2)));
        // A PNG is never written back: Save goes to Save As with "x.bmp" proposed (finding 1).
        assert!(!w.save_in_place());
        assert_eq!(w.save_as_name(), "x.bmp");
        w.opened(Picture::new(3, 2, 0xFF0000), "D:\\y.bmp", true);
        assert!(w.save_in_place());
        assert_eq!(w.save_as_name(), "y.bmp");
        w.opened(Picture::new(3, 2, 0xFF0000), "D:\\deep.bmp", false);
        assert_eq!((w.save_in_place(), w.save_as_name().as_str()), (false, "deep.bmp"));
        w.saved_as("D:\\deep2.bmp");
        assert!(w.save_in_place(), "a file Paint wrote itself is written back");
    }

    /// An unfinished Polygon, Curve, floating selection or open text box is a change: leaving asks
    /// (finding 3); `finish_all` ends a Polygon as a double click would, as one Undo step.
    #[test]
    fn unfinished_work_counts_as_a_change() {
        let mut w = PaintWindow::new(Era::Win98, (60, 60));
        w.set_size((400, 400), false);
        let (ox, oy) = w.canvas_origin();
        w.tool = Tool::Polygon;
        w.press(Some(Part::Canvas), ox + 10, oy + 10);
        w.drag(Part::Canvas, 0, 0, ox + 40, oy + 10);
        w.dropped(Part::Canvas, ox + 40, oy + 10);
        assert_eq!(w.history.len(), 0, "still open");
        assert!(w.modified(), "an open Polygon is a change");
        w.finish_all();
        assert_eq!(w.history.len(), 1, "closed into one step");
        assert!(w.modified());
        w.saved_as("C:\\p.bmp");
        assert!(!w.modified());
        w.tool = Tool::Curve;
        w.press(Some(Part::Canvas), ox + 5, oy + 50);
        w.dropped(Part::Canvas, ox + 55, oy + 50);
        assert!(w.modified(), "a Curve without its bends is a change");
        w.finish_all();
        w.saved_as("C:\\p.bmp");
        w.tool = Tool::Text;
        w.press(Some(Part::Canvas), ox + 5, oy + 5);
        w.drag(Part::Canvas, 0, 0, ox + 50, oy + 30);
        w.dropped(Part::Canvas, ox + 50, oy + 30);
        assert!(w.text.is_some() && w.modified(), "an open text box is a change");
    }

    #[test]
    fn the_first_window_lays_out_as_98s() {
        let w = PaintWindow::new(Era::Win98, PICTURE_SIZE);
        let l = w.layout_now();
        // The capture `whole/win98-first-start-window.png` (275 x 400).
        assert_eq!(l.client, Rect::new(4, 42, 267, 354));
        assert_eq!(l.work, Rect::new(61, 42, 210, 282));
        assert_eq!(l.view, Rect::new(63, 44, 190, 262));
        assert_eq!(l.hbar, Some(Rect::new(63, 306, 190, 16)));
        assert_eq!(l.vbar, Some(Rect::new(253, 44, 16, 262)));
        assert_eq!(l.color_box, Some(Rect::new(4, 324, 267, 49)));
        assert_eq!(l.status, Some(Rect::new(4, 373, 267, 23)));
        assert_eq!(w.canvas_origin(), (66, 47));
        let v = w.bar_parts(Axis::V).unwrap();
        assert_eq!(v[2].1, Rect::new(253, 60, 16, 197), "the vertical thumb");
        let h = w.bar_parts(Axis::H).unwrap();
        assert_eq!(h[2].1, Rect::new(79, 306, 74, 16), "the horizontal thumb");
        assert_eq!(l.panes(800).iter().map(|p| (p.x, p.right())).collect::<Vec<_>>(), [(4, 210), (212, 271)]);
    }

    #[test]
    fn the_brush_masks_are_98s() {
        assert_eq!(brush_mask(0).len(), 37);
        assert_eq!(brush_mask(1).len(), 12);
        assert_eq!(brush_mask(3).len(), 64);
        assert_eq!(brush_mask(6), vec![(0, 7), (1, 6), (2, 5), (3, 4), (4, 3), (5, 2), (6, 1), (7, 0)]);
    }
}

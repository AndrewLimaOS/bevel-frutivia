//! Windows 7 Basic's taskbar and Start menu pictures (used by `core::seven`), all from the
//! owner's own Windows 7 (brief 116): the Reference PC made from the owner's disc (Windows 7
//! Professional SP1, the Windows 7 Basic theme). Two kinds:
//!
//! - **Windows' own pictures**, taken as data from the PC's `aero.msstyles` (names ending `-pm`):
//!   **premultiplied**, as Windows stores them (the colour already times the see-through share;
//!   drawn with `dst = src + dst * (255 - a) / 255`), so a button's face is exact over any part of
//!   the bar.
//! - **Cuts from the PC's captures** (straight alpha, opaque) where Explorer draws in code, or a
//!   picture stands only on a background the capture shows: the bar's fade and end zone, the orb's
//!   states, Show desktop's and the hidden-icons arrow's states, the Start menu's search box and
//!   its magnifier (since brief 119 everything else of the menu is the theme's and explorer.exe's
//!   own pictures, at every scale).
//!
//! The cutting tool is `core/tests/seven_pc.rs` (`cut_seven_art`); the private list of where each
//! one came from is `private/art-inventory.md`. Until brief 116 a first pass from published
//! screenshots stood here; the bar's pictures among them equal the owner's PC pixel for pixel and
//! were cut again from it, the rest are gone.

use crate::{Art, Depth, Entry, Look};

const SEVEN: &[Look] = &[Look::Win7];

/// One entry of Windows 7's (True Color).
const fn seven(what: &'static str, bytes: &'static [u8]) -> Entry {
    Entry { what, looks: SEVEN, depth: Depth::TrueColor, art: Art::Bytes(bytes) }
}

pub(crate) const ENTRIES: &[Entry] = &[
    // 40x40: column 0 is the bar's body (rows 0, 1 its two top lines), columns 1..39 the fade
    // toward the darker end zone (the theme's 841 under 1010).
    seven("seven/bar-fade", include_bytes!("../assets/seven/bar-fade.rgba")),
    // 1x40: a column of the end zones.
    seven("seven/bar-zone", include_bytes!("../assets/seven/bar-zone.rgba")),
    // 56x160: the orb on the left end zone, 40 rows each: normal, with the Start menu open, under
    // the pointer, pressed (its part inside the bar; Windows lets it overhang the bar by 7 rows).
    seven("seven/orb", include_bytes!("../assets/seven/orb.rgba")),
    // 60x400 premultiplied (TaskBand2 part 5, picture 1014): the task button's 10 states of 40:
    // running, under the pointer, pressed, in front, in front under the pointer, in front pressed,
    // flashing, and the pinned program's (not running) normal, under the pointer and pressed (the
    // owner's captures: a pinned slot under the pointer is state 9, pressed 10); sizing margins 3.
    seven("seven/task-button-pm", include_bytes!("../assets/seven/task-button-pm.rgba")),
    // 42x5 premultiplied (TaskBand2 parts 9, 12, 11 and 10, pictures 1018, 1020, 1019, 1021): a
    // program's progress on its button, normal (green), paused (yellow), error (red) and the
    // marquee (indeterminate); sizing margins 2, 3, 2, 2 (yellow 2, 2, 2, 2; the marquee 0, 0, 2, 2).
    seven("seven/task-progress-green-pm", include_bytes!("../assets/seven/task-progress-green-pm.rgba")),
    seven("seven/task-progress-yellow-pm", include_bytes!("../assets/seven/task-progress-yellow-pm.rgba")),
    seven("seven/task-progress-red-pm", include_bytes!("../assets/seven/task-progress-red-pm.rgba")),
    seven("seven/task-progress-marquee-pm", include_bytes!("../assets/seven/task-progress-marquee-pm.rgba")),
    // 121x80 cells of 2 bytes: the light Windows 7 draws in code over a running program's button
    // under the pointer (its "colour hot-track"), measured on the contributor's VM (Windows 7
    // Ultimate, Aero, 100%) from one-colour test pictures at every pointer column: for each pixel,
    // the share of the picture's colour and the share of white plus 64 (both of 255; a white share
    // below 0 darkens), the pixel then `bar * (255 - colour - white) + colour * c + 255 * white`
    // under the frame. Rows 0..39 the button's inside, 40..79 its 2-pixel rim (the button's outer
    // 1-pixel ring and corners get none); column 60 + k for a pixel k columns right of the light's
    // middle, which is 2 columns right of the pointer.
    seven("seven/hot-light", include_bytes!("../assets/seven/hot-light.bin")),
    // 8x120 premultiplied (TaskBand2 part 13, picture 1022): the stack's edge, 3 states of 40
    // (2: two windows, 3: three or more).
    seven("seven/stack-edge-pm", include_bytes!("../assets/seven/stack-edge-pm.rgba")),
    // 8x120 premultiplied (TaskBand2 part 14, picture 1023): the stack's edge of the program in
    // front, 3 states of 40 (the owner's captures: a front stack's edge is this one).
    seven("seven/stack-edge-front-pm", include_bytes!("../assets/seven/stack-edge-front-pm.rgba")),
    // 24x120: the button with the arrow that shows the hidden notification icons, on the end zone,
    // 40 rows each: normal, under the pointer, pressed.
    seven("seven/tray-arrow-button", include_bytes!("../assets/seven/tray-arrow-button.rgba")),
    // The orb at 125%, 150% and 200% (explorer.exe's bitmaps 6806, 6807, 6808: 66, 81 and 106
    // square, 3 states each: normal, under the pointer, pressed), premultiplied when cut (each
    // colour times its alpha, rounded), laid over the bar's end zone overhanging it.
    seven("seven/orb-125-pm", include_bytes!("../assets/seven/orb-125-pm.rgba")),
    seven("seven/orb-150-pm", include_bytes!("../assets/seven/orb-150-pm.rgba")),
    seven("seven/orb-200-pm", include_bytes!("../assets/seven/orb-200-pm.rgba")),
    // The hidden-icons arrow at 120 and 144 DPI (TrayNotifyHoriz::Button, pictures 1063 25x72 and
    // 1064 29x84, 3 states each: normal, under the pointer, pressed), premultiplied as stored.
    seven("seven/tray-arrow-120-pm", include_bytes!("../assets/seven/tray-arrow-120-pm.rgba")),
    seven("seven/tray-arrow-144-pm", include_bytes!("../assets/seven/tray-arrow-144-pm.rgba")),
    // 17x80: the page arrows of a full bar (up in rows 0..19, down in 20..39; the fade's last 17
    // columns before the zone behind them), 40 rows each: normal, under the pointer (both light).
    seven("seven/page-arrows", include_bytes!("../assets/seven/page-arrows.rgba")),
    // 15x120: Show desktop at the bar's right end, 40 rows each: normal, under the pointer, pressed.
    seven("seven/show-desktop", include_bytes!("../assets/seven/show-desktop.rgba")),
    // Aero (the 7 style's glass, 2026-12-08), from Windows 7 Ultimate SP1's own files, the same
    // build as the Reference PC's (its picture 1014 equals `task-button-pm` byte for byte):
    // 1x3 premultiplied (TaskBar2Composited::TaskBar part 1, picture 845): the composited bar over
    // the glass, its two top lines and its fill (sizing margins 0, 0, 2, 0).
    seven("seven/aero-bar-845-pm", include_bytes!("../assets/seven/aero-bar-845-pm.rgba")),
    // 79x3 premultiplied (TaskBand2Composited::TaskBand2 part 1, picture 1028): the composited
    // band between the zones (sizing margins 39, 39, 2, 0).
    seven("seven/aero-band-1028-pm", include_bytes!("../assets/seven/aero-band-1028-pm.rgba")),
    // 15x120 premultiplied: Show desktop over the glass, 40 rows each: normal, under the pointer,
    // pressed; solved from the captures over black and over white (each pixel's colour and
    // see-through share; Windows draws it in code; under the pointer and pressed captured at
    // 100% before Aero Peek starts, matched within 2 levels on both).
    seven("seven/aero-show-desktop-pm", include_bytes!("../assets/seven/aero-show-desktop-pm.rgba")),
    // 54x162 premultiplied (explorer.exe's bitmap 6805, the set whose 125..200% bitmaps are above):
    // the orb at 100% over the glass, 3 states of 54 (normal, under the pointer, pressed), 7 rows
    // above the bar (found over the captures).
    seven("seven/orb-100-pm", include_bytes!("../assets/seven/orb-100-pm.rgba")),
    // 21x60 premultiplied (TrayNotifyHoriz::Button 1062 and TrayNotifyHorizOpen::Button 1066, 96
    // DPI): the hidden-icons arrow's button and its open box's, 3 states of 20.
    seven("seven/tray-arrow-96-pm", include_bytes!("../assets/seven/tray-arrow-96-pm.rgba")),
    seven("seven/tray-arrow-open-96-pm", include_bytes!("../assets/seven/tray-arrow-open-96-pm.rgba")),
    // 802x604, two bytes a pixel (a grey, its alpha; not premultiplied): DWM's glass reflection,
    // aero.msstyles' STREAM 971 (the DWM atlas, 1357x780) at DWMWindow part 40's rectangle
    // (555, 0, 1357, 604); every pixel of it is a grey (red = green = blue), kept once.
    seven("seven/glass-reflection", include_bytes!("../assets/seven/glass-reflection.ga")),
    // 79x80, four bytes a pixel, one file per DPI (96, 120, 144, 168, 192): DWM's frame and shadow
    // round an active captionless window with a sizing border (Windows 7's flyouts), measured over
    // black and white on Windows 7 Ultimate SP1 (2026-12-09) as a nine-grid (margins 13, 12, 17,
    // 19 round the window's corner squares of 24): per pixel the background's share, the glass's,
    // a colour added (0..255), and a flag byte (128: the reflection lies over it; 0..127: its
    // share of the white glow, in 127ths).
    seven("seven/dwm-frame-96", include_bytes!("../assets/seven/dwm-frame-96.bin")),
    seven("seven/dwm-frame-120", include_bytes!("../assets/seven/dwm-frame-120.bin")),
    seven("seven/dwm-frame-144", include_bytes!("../assets/seven/dwm-frame-144.bin")),
    seven("seven/dwm-frame-168", include_bytes!("../assets/seven/dwm-frame-168.bin")),
    seven("seven/dwm-frame-192", include_bytes!("../assets/seven/dwm-frame-192.bin")),
    // 228x175 alphas: the glow of a frame's top corners, aero.msstyles' DWM atlas, DWMWindow part
    // 34's first picture.
    seven("seven/dwm-glow-34", include_bytes!("../assets/seven/dwm-glow-34.a")),
    // 79x80 twice (an inactive window's, then the active one's), three bytes a pixel: Aero Peek's
    // glass sheet round a window, measured over black and white on Windows 7 Ultimate SP1 at 96 DPI
    // (2026-12-09) as a nine-grid (margins 13, 12, 17, 19 round corner squares of 24): per pixel
    // the outline's and shadow's grey premultiplied and their alpha, then 1 where the reflection
    // and the glow lie under them (inside the rounded corners), else 0.
    seven("seven/peek-sheet", include_bytes!("../assets/seven/peek-sheet.gaf")),
    // 31x87 and 55x87 premultiplied as stored (TrayNotify::Toolbar part 1, picture 1061, and
    // TrayNotify::Clock, picture 1060; sizing margins 2, 2, 14, 14; Aero and Windows 7 Basic
    // alike): the box under a notification icon and the clock, 3 states of 29 rows (normal:
    // empty, under the pointer, pressed).
    seven("seven/tray-box-1061-pm", include_bytes!("../assets/seven/tray-box-1061-pm.rgba")),
    seven("seven/clock-box-1060-pm", include_bytes!("../assets/seven/clock-box-1060-pm.rgba")),
    // 13x87 premultiplied as stored (picture 1046, its first 3 of 6 states of 29 rows: normal
    // empty, under the pointer, pressed): the language button's box (sizing margins 6, 6, 15, 13).
    seven("seven/lang-button-1046-pm", include_bytes!("../assets/seven/lang-button-1046-pm.rgba")),
    // 20x342 premultiplied (StartPanelPriv part 6, picture 781): the Start menu's left part (its
    // frame, the white pane, the two columns between the panes), sizing margins 12, 6, 11, 0.
    seven("seven/menu-left-pm", include_bytes!("../assets/seven/menu-left-pm.rgba")),
    // 9x373 premultiplied (StartPanelPriv part 9, picture 777): the right column with the right
    // edge, sizing margins 0, 8, 8, 0.
    seven("seven/menu-right-pm", include_bytes!("../assets/seven/menu-right-pm.rgba")),
    // 73x30 premultiplied (StartPanelPriv part 36, picture 803): a right-column entry under the
    // pointer, stretched with margins of 3 (exact at every scale with Windows' rounding for rows).
    seven("seven/menu-right-hot-pm", include_bytes!("../assets/seven/menu-right-hot-pm.rgba")),
    // The Start menu at every size (brief 119): the theme's own pictures, premultiplied as stored,
    // drawn as nine-grids by `core::seven::menu` (their sizing margins kept, the middles nearest).
    // 12x31 (StartPanelPriv part 2, 771): the left part's rows with All Programs, margins 9, 2, 30, 0.
    seven("seven/menu-all-programs-771-pm", include_bytes!("../assets/seven/menu-all-programs-771-pm.rgba")),
    // 44x54 (part 18, 783): the left part's bottom (the search band), margins 24, 19, 23, 29.
    seven("seven/menu-band-783-pm", include_bytes!("../assets/seven/menu-band-783-pm.rgba")),
    // 3x54 (part 14, 769): the right column's bottom, margins 0, 2, 0, 2.
    seven("seven/menu-band-right-769-pm", include_bytes!("../assets/seven/menu-band-right-769-pm.rgba")),
    // 232x1 (part 8, 766): the line above All Programs, drawn at its size.
    seven("seven/menu-line-766-pm", include_bytes!("../assets/seven/menu-line-766-pm.rgba")),
    // 133x2 (part 11, 762): a right-column separator, drawn at its size.
    seven("seven/menu-separator-762-pm", include_bytes!("../assets/seven/menu-separator-762-pm.rgba")),
    // Aero's (StartPanelComposited::StartPanelPriv, laid over DWM's glass), the same sizes and
    // parts as the Basic ones above: 811 (part 6, margins 13, 6, 11, 0), 808 (part 9), 806 (part
    // 2), 813 (part 18), 804 (part 14, margins 0, 2, 10, 43), 816 (part 8), 810 (part 11).
    seven("seven/menu-left-811-pm", include_bytes!("../assets/seven/menu-left-811-pm.rgba")),
    seven("seven/menu-right-808-pm", include_bytes!("../assets/seven/menu-right-808-pm.rgba")),
    seven("seven/menu-all-programs-806-pm", include_bytes!("../assets/seven/menu-all-programs-806-pm.rgba")),
    seven("seven/menu-band-813-pm", include_bytes!("../assets/seven/menu-band-813-pm.rgba")),
    seven("seven/menu-band-right-804-pm", include_bytes!("../assets/seven/menu-band-right-804-pm.rgba")),
    seven("seven/menu-line-816-pm", include_bytes!("../assets/seven/menu-line-816-pm.rgba")),
    seven("seven/menu-separator-810-pm", include_bytes!("../assets/seven/menu-separator-810-pm.rgba")),
    // 7x296 (part 29, 795): a program row under the pointer, 4 states of 74, margins 3.
    seven("seven/menu-row-hot-795-pm", include_bytes!("../assets/seven/menu-row-hot-795-pm.rgba")),
    // 5x115 (part 16, 756): All Programs' row, 5 states of 23 (1: under the pointer), margins 2, 2, 11, 6.
    seven("seven/menu-all-programs-hot-756-pm", include_bytes!("../assets/seven/menu-all-programs-hot-756-pm.rgba")),
    // 24x72 (part 37, 787): the Shut down button, 3 states of 24, margins 4, 3, 4, 4.
    seven("seven/menu-shutdown-787-pm", include_bytes!("../assets/seven/menu-shutdown-787-pm.rgba")),
    // 23x72 (part 23, 767): its arrow part, 3 states of 24, margins 1, 4, 4, 4.
    seven("seven/menu-shutdown-arrow-767-pm", include_bytes!("../assets/seven/menu-shutdown-arrow-767-pm.rgba")),
    // The arrow part's glyph at 96, 120 and 144 DPI (768 6x27, 789 7x33, 790 8x39; 3 states each).
    seven("seven/menu-shutdown-glyph-96-pm", include_bytes!("../assets/seven/menu-shutdown-glyph-96-pm.rgba")),
    seven("seven/menu-shutdown-glyph-120-pm", include_bytes!("../assets/seven/menu-shutdown-glyph-120-pm.rgba")),
    seven("seven/menu-shutdown-glyph-144-pm", include_bytes!("../assets/seven/menu-shutdown-glyph-144-pm.rgba")),
    // All Programs' arrow at 96, 120 and 144 DPI (part 4: 757 18x18, 758 23x23, 773 29x29).
    seven("seven/menu-all-programs-arrow-96-pm", include_bytes!("../assets/seven/menu-all-programs-arrow-96-pm.rgba")),
    seven("seven/menu-all-programs-arrow-120-pm", include_bytes!("../assets/seven/menu-all-programs-arrow-120-pm.rgba")),
    seven("seven/menu-all-programs-arrow-144-pm", include_bytes!("../assets/seven/menu-all-programs-arrow-144-pm.rgba")),
    // A program row's submenu arrow at 96 and 120 DPI (part 5: 775 4x7, 776 5x9).
    seven("seven/menu-submenu-arrow-96-pm", include_bytes!("../assets/seven/menu-submenu-arrow-96-pm.rgba")),
    seven("seven/menu-submenu-arrow-120-pm", include_bytes!("../assets/seven/menu-submenu-arrow-120-pm.rgba")),
    // The user tile's frame (explorer.exe's bitmaps 7013..7016: 64, 80, 96, 128 square),
    // premultiplied when cut; the user's picture shows through its middle.
    seven("seven/menu-tile-64-pm", include_bytes!("../assets/seven/menu-tile-64-pm.rgba")),
    seven("seven/menu-tile-80-pm", include_bytes!("../assets/seven/menu-tile-80-pm.rgba")),
    seven("seven/menu-tile-96-pm", include_bytes!("../assets/seven/menu-tile-96-pm.rgba")),
    seven("seven/menu-tile-128-pm", include_bytes!("../assets/seven/menu-tile-128-pm.rgba")),
    // The stock user picture of the owner's PC (user.bmp, the flower) at the tile's four sizes,
    // 48, 60, 72 and 96 square, shrunk by GDI+'s HighQualityBilinear (the nearest to the captures:
    // `private/probes/win7-pc/user-picture.ps1`), opaque.
    seven("seven/menu-user-picture-48", include_bytes!("../assets/seven/menu-user-picture-48.rgba")),
    seven("seven/menu-user-picture-60", include_bytes!("../assets/seven/menu-user-picture-60.rgba")),
    seven("seven/menu-user-picture-72", include_bytes!("../assets/seven/menu-user-picture-72.rgba")),
    seven("seven/menu-user-picture-96", include_bytes!("../assets/seven/menu-user-picture-96.rgba")),
    // The search box's magnifier at 96, 120 and 144 DPI (15, 18, 21 square, on the box's white; cuts).
    seven("seven/menu-search-glass-4", include_bytes!("../assets/seven/menu-search-glass-4.rgba")),
    seven("seven/menu-search-glass-5", include_bytes!("../assets/seven/menu-search-glass-5.rgba")),
    seven("seven/menu-search-glass-6", include_bytes!("../assets/seven/menu-search-glass-6.rgba")),
    // What the Start menu opens and the bar's other menus (brief 120, step 3; `cut_seven_more_art`),
    // the theme's own, premultiplied as stored.
    // Back's arrow at 96, 120 and 144 DPI (StartPanelPriv part 21: 759 18x18, 760 23x23, 774 29x29).
    seven("seven/menu-back-arrow-96-pm", include_bytes!("../assets/seven/menu-back-arrow-96-pm.rgba")),
    seven("seven/menu-back-arrow-120-pm", include_bytes!("../assets/seven/menu-back-arrow-120-pm.rgba")),
    seven("seven/menu-back-arrow-144-pm", include_bytes!("../assets/seven/menu-back-arrow-144-pm.rgba")),
    // 7x74 (StartMenuHover::TreeView part 1, 603): an All Programs row under the pointer, one
    // picture, margins 3.
    seven("seven/menu-list-hot-603-pm", include_bytes!("../assets/seven/menu-list-hot-603-pm.rgba")),
    // The Start menu while it searches (the Windows 7 VM, 2026-12-10): 27x342, the one white pane
    // across the whole menu (StartPanelPriv part 20: Basic's 782, margins 13, 13, 11, 0; Aero's 812,
    // StartPanelComposited, 13, 13, 13, 0); 46x54, the search band's left part, 783's twin
    // without the line between the panes (part 19: 784, margins 23, 21, 23, 29; Aero's 814, 24,
    // 21, 23, 29); 7x74, a result chosen by the
    // keys (TopMatch::ListView part 1 state 5, 601, margins 3; under the pointer 603 above).
    seven("seven/menu-search-pane-782-pm", include_bytes!("../assets/seven/menu-search-pane-782-pm.rgba")),
    seven("seven/menu-search-pane-812-pm", include_bytes!("../assets/seven/menu-search-pane-812-pm.rgba")),
    seven("seven/menu-search-band-784-pm", include_bytes!("../assets/seven/menu-search-band-784-pm.rgba")),
    seven("seven/menu-search-band-814-pm", include_bytes!("../assets/seven/menu-search-band-814-pm.rgba")),
    seven("seven/menu-search-selected-601-pm", include_bytes!("../assets/seven/menu-search-selected-601-pm.rgba")),
    // Cuts from the VM's captures at 96 DPI: 15x15 opaque, the search box's clear button (its X on
    // the box's white) where the magnifier stands; 16x18 premultiplied, "See more results"'
    // magnifier (its alpha solved from the capture over white and over 601: 95% of the pixels
    // exact over 601, the rest within 14).
    seven("seven/menu-search-clear-4", include_bytes!("../assets/seven/menu-search-clear-4.rgba")),
    seven("seven/menu-search-more-pm", include_bytes!("../assets/seven/menu-search-more-pm.rgba")),
    // The scroll bar (ScrollBar): 717 17x340, the arrow buttons' faces, 20 states of 17, margins 8;
    // 718, 719, 720: their glyphs, 13, 16 and 20 square, 20 states; 728 14x5, the vertical track,
    // 5 states of 1, margins 10, 3; 733 17x110, the vertical thumb, 5 states of 22, margins 8, 8,
    // 5, 5; 724, 725, 726: its gripper at 96, 120 and 144 DPI (9x10, 11x12, 14x16; 5 states).
    seven("seven/scroll-button-717-pm", include_bytes!("../assets/seven/scroll-button-717-pm.rgba")),
    seven("seven/scroll-glyph-13-pm", include_bytes!("../assets/seven/scroll-glyph-13-pm.rgba")),
    seven("seven/scroll-glyph-16-pm", include_bytes!("../assets/seven/scroll-glyph-16-pm.rgba")),
    seven("seven/scroll-glyph-20-pm", include_bytes!("../assets/seven/scroll-glyph-20-pm.rgba")),
    seven("seven/scroll-track-728-pm", include_bytes!("../assets/seven/scroll-track-728-pm.rgba")),
    seven("seven/scroll-thumb-733-pm", include_bytes!("../assets/seven/scroll-thumb-733-pm.rgba")),
    seven("seven/scroll-gripper-96-pm", include_bytes!("../assets/seven/scroll-gripper-96-pm.rgba")),
    seven("seven/scroll-gripper-120-pm", include_bytes!("../assets/seven/scroll-gripper-120-pm.rgba")),
    seven("seven/scroll-gripper-144-pm", include_bytes!("../assets/seven/scroll-gripper-144-pm.rgba")),
    // Windows' own popup menus (Menu): 974 1x1 the background; 975 3x3 the border, margins 1;
    // 976 16x64 and 977 18x72 the check at 96 and 120 DPI, 4 states; 978 7x21 the check's
    // background, 3 states, margins 3; 979 3x1 the gutter, margins 0, 2; 980 7x84 an entry, 4
    // states of 21 (2: under the pointer), margins 3; 981 1x6 the separator, margins 0, 0, 3, 1;
    // 982 9x18 the submenu arrow, 2 states.
    seven("seven/popup-background-974-pm", include_bytes!("../assets/seven/popup-background-974-pm.rgba")),
    seven("seven/popup-border-975-pm", include_bytes!("../assets/seven/popup-border-975-pm.rgba")),
    seven("seven/popup-check-96-pm", include_bytes!("../assets/seven/popup-check-96-pm.rgba")),
    seven("seven/popup-check-120-pm", include_bytes!("../assets/seven/popup-check-120-pm.rgba")),
    seven("seven/popup-check-back-978-pm", include_bytes!("../assets/seven/popup-check-back-978-pm.rgba")),
    seven("seven/popup-gutter-979-pm", include_bytes!("../assets/seven/popup-gutter-979-pm.rgba")),
    seven("seven/popup-item-980-pm", include_bytes!("../assets/seven/popup-item-980-pm.rgba")),
    seven("seven/popup-separator-981-pm", include_bytes!("../assets/seven/popup-separator-981-pm.rgba")),
    seven("seven/popup-arrow-982-pm", include_bytes!("../assets/seven/popup-arrow-982-pm.rgba")),
    // The window menu's pictures (Menu parts 17..20: 983 Close, 984 Maximize, 985 Minimize, 986
    // Restore; 11x20, 2 states of 10: normal, unavailable).
    seven("seven/popup-close-983-pm", include_bytes!("../assets/seven/popup-close-983-pm.rgba")),
    seven("seven/popup-maximize-984-pm", include_bytes!("../assets/seven/popup-maximize-984-pm.rgba")),
    seven("seven/popup-minimize-985-pm", include_bytes!("../assets/seven/popup-minimize-985-pm.rgba")),
    seven("seven/popup-restore-986-pm", include_bytes!("../assets/seven/popup-restore-986-pm.rgba")),
    // 9x22 (Tooltip part 1, 881): a tooltip's face, margins 4.
    seven("seven/tooltip-881-pm", include_bytes!("../assets/seven/tooltip-881-pm.rgba")),
    // Windows 7 Basic's list of a stack's windows: 1045 5x5 (BasicMenuMode::TaskbandExtendedUI
    // part 1), its face, margins 2; 1034 7x70 (part 3), an entry, 5 states of 14, margins 3, 3, 3, 6.
    seven("seven/stack-list-1045-pm", include_bytes!("../assets/seven/stack-list-1045-pm.rgba")),
    seven("seven/stack-list-hot-1034-pm", include_bytes!("../assets/seven/stack-list-hot-1034-pm.rgba")),
    // Aero's previews of a button's windows (TaskbandExtendedUI, Windows 7 Ultimate SP1's
    // aero.msstyles; `core::seven::preview`), premultiplied as stored: 1032 13x169 (part 1), the
    // frame over the glass, margins 6, 6, 39, 6; 1033 56x65 (part 2), its shadow, margins 20, 24,
    // 20, 24; 1035 6x6 (part 5), a picture's border, margins 2, 3, 2, 3; 966 13x104 (part 12), the
    // close button, 8 states of 13, margins 2, 2, 5, 7; its cross at 96, 120, 144 and 192 DPI
    // (1040 8x64, 1041 10x80, 1042 12x96, 1043 16x128; 8 states). A window's entry is 1034 above.
    seven("seven/preview-frame-1032-pm", include_bytes!("../assets/seven/preview-frame-1032-pm.rgba")),
    seven("seven/preview-shadow-1033-pm", include_bytes!("../assets/seven/preview-shadow-1033-pm.rgba")),
    seven("seven/preview-border-1035-pm", include_bytes!("../assets/seven/preview-border-1035-pm.rgba")),
    seven("seven/preview-close-966-pm", include_bytes!("../assets/seven/preview-close-966-pm.rgba")),
    seven("seven/preview-close-glyph-96-pm", include_bytes!("../assets/seven/preview-close-glyph-96-pm.rgba")),
    seven("seven/preview-close-glyph-120-pm", include_bytes!("../assets/seven/preview-close-glyph-120-pm.rgba")),
    seven("seven/preview-close-glyph-144-pm", include_bytes!("../assets/seven/preview-close-glyph-144-pm.rgba")),
    seven("seven/preview-close-glyph-192-pm", include_bytes!("../assets/seven/preview-close-glyph-192-pm.rgba")),
    // 9x92 (SearchBox part 1, 864): the Start menu's search box with its light ring, 4 states of 23
    // (the fourth: the box with the caret, as the menu opens), margins 3, 5, 5, 5 (brief 120, step 5).
    seven("seven/menu-search-box-864-pm", include_bytes!("../assets/seven/menu-search-box-864-pm.rgba")),
    // Windows 7's own notification-area and program pictures (2026-12-03), the 32-bit images of the
    // owner's Windows 7 files at their native sizes (straight alpha), brought in by
    // `private/probes/tray-pictures/to-art.ps1`: the speaker by level, 0 to 3, and muted (SndVolSSO.dll
    // 121 to 124, 120); a cable connection and unplugged (pnidui.dll 3048, 3020: the PC's own captures
    // show this picture, compared by eye; 3035 looks the same), a wireless one at five bars and not connected (3026, 3067); 16, 20, 24 and 32 each.
    seven("seven/tray-speaker-0-16", include_bytes!("../assets/seven/tray-speaker-0-16.rgba")),
    seven("seven/tray-speaker-0-20", include_bytes!("../assets/seven/tray-speaker-0-20.rgba")),
    seven("seven/tray-speaker-0-24", include_bytes!("../assets/seven/tray-speaker-0-24.rgba")),
    seven("seven/tray-speaker-0-32", include_bytes!("../assets/seven/tray-speaker-0-32.rgba")),
    seven("seven/tray-speaker-1-16", include_bytes!("../assets/seven/tray-speaker-1-16.rgba")),
    seven("seven/tray-speaker-1-20", include_bytes!("../assets/seven/tray-speaker-1-20.rgba")),
    seven("seven/tray-speaker-1-24", include_bytes!("../assets/seven/tray-speaker-1-24.rgba")),
    seven("seven/tray-speaker-1-32", include_bytes!("../assets/seven/tray-speaker-1-32.rgba")),
    seven("seven/tray-speaker-2-16", include_bytes!("../assets/seven/tray-speaker-2-16.rgba")),
    seven("seven/tray-speaker-2-20", include_bytes!("../assets/seven/tray-speaker-2-20.rgba")),
    seven("seven/tray-speaker-2-24", include_bytes!("../assets/seven/tray-speaker-2-24.rgba")),
    seven("seven/tray-speaker-2-32", include_bytes!("../assets/seven/tray-speaker-2-32.rgba")),
    seven("seven/tray-speaker-3-16", include_bytes!("../assets/seven/tray-speaker-3-16.rgba")),
    seven("seven/tray-speaker-3-20", include_bytes!("../assets/seven/tray-speaker-3-20.rgba")),
    seven("seven/tray-speaker-3-24", include_bytes!("../assets/seven/tray-speaker-3-24.rgba")),
    seven("seven/tray-speaker-3-32", include_bytes!("../assets/seven/tray-speaker-3-32.rgba")),
    seven("seven/tray-speaker-muted-16", include_bytes!("../assets/seven/tray-speaker-muted-16.rgba")),
    seven("seven/tray-speaker-muted-20", include_bytes!("../assets/seven/tray-speaker-muted-20.rgba")),
    seven("seven/tray-speaker-muted-24", include_bytes!("../assets/seven/tray-speaker-muted-24.rgba")),
    seven("seven/tray-speaker-muted-32", include_bytes!("../assets/seven/tray-speaker-muted-32.rgba")),
    seven("seven/tray-net-wired-16", include_bytes!("../assets/seven/tray-net-wired-16.rgba")),
    seven("seven/tray-net-wired-20", include_bytes!("../assets/seven/tray-net-wired-20.rgba")),
    seven("seven/tray-net-wired-24", include_bytes!("../assets/seven/tray-net-wired-24.rgba")),
    seven("seven/tray-net-wired-32", include_bytes!("../assets/seven/tray-net-wired-32.rgba")),
    seven("seven/tray-net-wired-off-16", include_bytes!("../assets/seven/tray-net-wired-off-16.rgba")),
    seven("seven/tray-net-wired-off-20", include_bytes!("../assets/seven/tray-net-wired-off-20.rgba")),
    seven("seven/tray-net-wired-off-24", include_bytes!("../assets/seven/tray-net-wired-off-24.rgba")),
    seven("seven/tray-net-wired-off-32", include_bytes!("../assets/seven/tray-net-wired-off-32.rgba")),
    seven("seven/tray-net-wireless-16", include_bytes!("../assets/seven/tray-net-wireless-16.rgba")),
    seven("seven/tray-net-wireless-20", include_bytes!("../assets/seven/tray-net-wireless-20.rgba")),
    seven("seven/tray-net-wireless-24", include_bytes!("../assets/seven/tray-net-wireless-24.rgba")),
    seven("seven/tray-net-wireless-32", include_bytes!("../assets/seven/tray-net-wireless-32.rgba")),
    seven("seven/tray-net-wireless-off-16", include_bytes!("../assets/seven/tray-net-wireless-off-16.rgba")),
    seven("seven/tray-net-wireless-off-20", include_bytes!("../assets/seven/tray-net-wireless-off-20.rgba")),
    seven("seven/tray-net-wireless-off-24", include_bytes!("../assets/seven/tray-net-wireless-off-24.rgba")),
    seven("seven/tray-net-wireless-off-32", include_bytes!("../assets/seven/tray-net-wireless-off-32.rgba")),
    // The wireless picture at 0 to 4 bars (pnidui.dll 3021 to 3025; 3026 is the five above), 16, 20, 24
    // and 32 each (2026-12-04, `private/probes/tray-pictures/wifi-bars.ps1`).
    seven("seven/tray-net-wireless-0-16", include_bytes!("../assets/seven/tray-net-wireless-0-16.rgba")),
    seven("seven/tray-net-wireless-0-20", include_bytes!("../assets/seven/tray-net-wireless-0-20.rgba")),
    seven("seven/tray-net-wireless-0-24", include_bytes!("../assets/seven/tray-net-wireless-0-24.rgba")),
    seven("seven/tray-net-wireless-0-32", include_bytes!("../assets/seven/tray-net-wireless-0-32.rgba")),
    seven("seven/tray-net-wireless-1-16", include_bytes!("../assets/seven/tray-net-wireless-1-16.rgba")),
    seven("seven/tray-net-wireless-1-20", include_bytes!("../assets/seven/tray-net-wireless-1-20.rgba")),
    seven("seven/tray-net-wireless-1-24", include_bytes!("../assets/seven/tray-net-wireless-1-24.rgba")),
    seven("seven/tray-net-wireless-1-32", include_bytes!("../assets/seven/tray-net-wireless-1-32.rgba")),
    seven("seven/tray-net-wireless-2-16", include_bytes!("../assets/seven/tray-net-wireless-2-16.rgba")),
    seven("seven/tray-net-wireless-2-20", include_bytes!("../assets/seven/tray-net-wireless-2-20.rgba")),
    seven("seven/tray-net-wireless-2-24", include_bytes!("../assets/seven/tray-net-wireless-2-24.rgba")),
    seven("seven/tray-net-wireless-2-32", include_bytes!("../assets/seven/tray-net-wireless-2-32.rgba")),
    seven("seven/tray-net-wireless-3-16", include_bytes!("../assets/seven/tray-net-wireless-3-16.rgba")),
    seven("seven/tray-net-wireless-3-20", include_bytes!("../assets/seven/tray-net-wireless-3-20.rgba")),
    seven("seven/tray-net-wireless-3-24", include_bytes!("../assets/seven/tray-net-wireless-3-24.rgba")),
    seven("seven/tray-net-wireless-3-32", include_bytes!("../assets/seven/tray-net-wireless-3-32.rgba")),
    seven("seven/tray-net-wireless-4-16", include_bytes!("../assets/seven/tray-net-wireless-4-16.rgba")),
    seven("seven/tray-net-wireless-4-20", include_bytes!("../assets/seven/tray-net-wireless-4-20.rgba")),
    seven("seven/tray-net-wireless-4-24", include_bytes!("../assets/seven/tray-net-wireless-4-24.rgba")),
    seven("seven/tray-net-wireless-4-32", include_bytes!("../assets/seven/tray-net-wireless-4-32.rgba")),
    // batmeter.dll's four strips (bitmaps 303 to 306: 43 frames of 16, 20, 24 and 32; premultiplied as
    // stored, made straight): frames 0 to 8 the battery by level, 18 the low warning, 19 the critical
    // cross, 30 no reading, 33 to 42 on mains by level (the composing rule is Bevel95's: `seven_tray`).
    seven("seven/tray-battery-16", include_bytes!("../assets/seven/tray-battery-16.rgba")),
    seven("seven/tray-battery-20", include_bytes!("../assets/seven/tray-battery-20.rgba")),
    seven("seven/tray-battery-24", include_bytes!("../assets/seven/tray-battery-24.rgba")),
    seven("seven/tray-battery-32", include_bytes!("../assets/seven/tray-battery-32.rgba")),
    // Program pictures: Notepad (notepad.exe 2), Windows Explorer (imageres.dll 1023, the pinned
    // Explorer's library folder on the PC's bar) and Windows Media Player (wmplayer.exe
    // IDR_MAINFRAME); 16, 24, 32, 48.
    seven("seven/icon-notepad-16", include_bytes!("../assets/seven/icon-notepad-16.rgba")),
    seven("seven/icon-notepad-24", include_bytes!("../assets/seven/icon-notepad-24.rgba")),
    seven("seven/icon-notepad-32", include_bytes!("../assets/seven/icon-notepad-32.rgba")),
    seven("seven/icon-notepad-48", include_bytes!("../assets/seven/icon-notepad-48.rgba")),
    seven("seven/icon-explorer-16", include_bytes!("../assets/seven/icon-explorer-16.rgba")),
    seven("seven/icon-explorer-24", include_bytes!("../assets/seven/icon-explorer-24.rgba")),
    seven("seven/icon-explorer-32", include_bytes!("../assets/seven/icon-explorer-32.rgba")),
    seven("seven/icon-explorer-48", include_bytes!("../assets/seven/icon-explorer-48.rgba")),
    seven("seven/icon-media-player-16", include_bytes!("../assets/seven/icon-media-player-16.rgba")),
    seven("seven/icon-media-player-24", include_bytes!("../assets/seven/icon-media-player-24.rgba")),
    seven("seven/icon-media-player-32", include_bytes!("../assets/seven/icon-media-player-32.rgba")),
    seven("seven/icon-media-player-48", include_bytes!("../assets/seven/icon-media-player-48.rgba")),
    // The volume flyout (SndVol.exe -f, `core::seven::volume`): the slider's thumb (TrackBar part 8,
    // 917/918/919: its focused, hot and normal states, shrunk to the thumb's size as Windows 7 drew
    // it, premultiplied), the wedge and ticks beside the slider (cut from the contributor's VM's captures at 96,
    // 120, 144, 168 and 192 DPI), the device's picture (mmres.dll 3010) and the mute button's
    // (SndVol.exe 110, 111) at each scale's size, straight (the sizes Windows 7 shrank: from its
    // captures over the white face), and the device's and mute buttons' hot and pressed boxes
    // (cut from the captures, the picture taken out).
    seven("seven/vol-thumb-96-pm", include_bytes!("../assets/seven/vol-thumb-96-pm.rgba")),
    seven("seven/vol-thumb-120-pm", include_bytes!("../assets/seven/vol-thumb-120-pm.rgba")),
    seven("seven/vol-thumb-144-pm", include_bytes!("../assets/seven/vol-thumb-144-pm.rgba")),
    seven("seven/vol-wedge-96", include_bytes!("../assets/seven/vol-wedge-96.rgba")),
    seven("seven/vol-wedge-120", include_bytes!("../assets/seven/vol-wedge-120.rgba")),
    seven("seven/vol-wedge-144", include_bytes!("../assets/seven/vol-wedge-144.rgba")),
    seven("seven/vol-wedge-168", include_bytes!("../assets/seven/vol-wedge-168.rgba")),
    seven("seven/vol-wedge-192", include_bytes!("../assets/seven/vol-wedge-192.rgba")),
    seven("seven/vol-device-32", include_bytes!("../assets/seven/vol-device-32.rgba")),
    seven("seven/vol-device-40", include_bytes!("../assets/seven/vol-device-40.rgba")),
    seven("seven/vol-device-48", include_bytes!("../assets/seven/vol-device-48.rgba")),
    seven("seven/vol-device-56", include_bytes!("../assets/seven/vol-device-56.rgba")),
    seven("seven/vol-device-64", include_bytes!("../assets/seven/vol-device-64.rgba")),
    seven("seven/vol-speaker-16", include_bytes!("../assets/seven/vol-speaker-16.rgba")),
    seven("seven/vol-speaker-20", include_bytes!("../assets/seven/vol-speaker-20.rgba")),
    seven("seven/vol-speaker-24", include_bytes!("../assets/seven/vol-speaker-24.rgba")),
    seven("seven/vol-speaker-28", include_bytes!("../assets/seven/vol-speaker-28.rgba")),
    seven("seven/vol-speaker-32", include_bytes!("../assets/seven/vol-speaker-32.rgba")),
    seven("seven/vol-muted-16", include_bytes!("../assets/seven/vol-muted-16.rgba")),
    seven("seven/vol-muted-20", include_bytes!("../assets/seven/vol-muted-20.rgba")),
    seven("seven/vol-muted-24", include_bytes!("../assets/seven/vol-muted-24.rgba")),
    seven("seven/vol-muted-28", include_bytes!("../assets/seven/vol-muted-28.rgba")),
    seven("seven/vol-muted-32", include_bytes!("../assets/seven/vol-muted-32.rgba")),
    seven("seven/vol-device-box-96", include_bytes!("../assets/seven/vol-device-box-96.rgba")),
    seven("seven/vol-device-box-120", include_bytes!("../assets/seven/vol-device-box-120.rgba")),
    seven("seven/vol-device-box-144", include_bytes!("../assets/seven/vol-device-box-144.rgba")),
    seven("seven/vol-device-box-168", include_bytes!("../assets/seven/vol-device-box-168.rgba")),
    seven("seven/vol-device-box-192", include_bytes!("../assets/seven/vol-device-box-192.rgba")),
    seven("seven/vol-mute-box-96", include_bytes!("../assets/seven/vol-mute-box-96.rgba")),
    seven("seven/vol-mute-box-120", include_bytes!("../assets/seven/vol-mute-box-120.rgba")),
    seven("seven/vol-mute-box-144", include_bytes!("../assets/seven/vol-mute-box-144.rgba")),
    seven("seven/vol-mute-box-168", include_bytes!("../assets/seven/vol-mute-box-168.rgba")),
    seven("seven/vol-mute-box-192", include_bytes!("../assets/seven/vol-mute-box-192.rgba")),
    // The network flyout (VAN.dll, `core::seven::network`): the network's category (pnidui.dll 2400 home,
    // 2402 work, 2401 public, 2407 unidentified; 32 at 96 DPI, 48 above), the refresh icon (VAN.dll 6; 28 is
    // Windows' shrink, cut from the contributor's VM's capture) and the refresh button under the pointer and pressed, icon
    // included (hot rows then pressed rows, opaque), cut from the contributor's VM's captures.
    seven("seven/net-home-32", include_bytes!("../assets/seven/net-home-32.rgba")),
    seven("seven/net-home-48", include_bytes!("../assets/seven/net-home-48.rgba")),
    seven("seven/net-work-32", include_bytes!("../assets/seven/net-work-32.rgba")),
    seven("seven/net-work-48", include_bytes!("../assets/seven/net-work-48.rgba")),
    seven("seven/net-public-32", include_bytes!("../assets/seven/net-public-32.rgba")),
    seven("seven/net-public-48", include_bytes!("../assets/seven/net-public-48.rgba")),
    seven("seven/net-unidentified-32", include_bytes!("../assets/seven/net-unidentified-32.rgba")),
    seven("seven/net-unidentified-48", include_bytes!("../assets/seven/net-unidentified-48.rgba")),
    seven("seven/net-refresh-16", include_bytes!("../assets/seven/net-refresh-16.rgba")),
    seven("seven/net-refresh-20", include_bytes!("../assets/seven/net-refresh-20.rgba")),
    seven("seven/net-refresh-24", include_bytes!("../assets/seven/net-refresh-24.rgba")),
    seven("seven/net-refresh-28", include_bytes!("../assets/seven/net-refresh-28.rgba")),
    seven("seven/net-refresh-32", include_bytes!("../assets/seven/net-refresh-32.rgba")),
    seven("seven/net-refresh-box-96", include_bytes!("../assets/seven/net-refresh-box-96.rgba")),
    seven("seven/net-refresh-box-120", include_bytes!("../assets/seven/net-refresh-box-120.rgba")),
    seven("seven/net-refresh-box-144", include_bytes!("../assets/seven/net-refresh-box-144.rgba")),
    seven("seven/net-refresh-box-168", include_bytes!("../assets/seven/net-refresh-box-168.rgba")),
    seven("seven/net-refresh-box-192", include_bytes!("../assets/seven/net-refresh-box-192.rgba")),
    // The network flyout's Wi-Fi list (`core::seven::network`), drawn by the contributor's Windows 7 VM itself: Explorer::LISTVIEW
    // part 1 (hot, selected, selected and hot; 7x74 at every DPI), LISTVIEW 9 (the expando, expanded), Button 3 (the
    // check box: unchecked and checked, each normal, hot, pressed) and Button 1 (hot, pressed, default; at the Connect
    // button's size), and WlanMM.dll's signal pictures (3132 + bars, secured; 3142 + bars, open) at 24, 32 and 48.
    seven("seven/wifi-item-2", include_bytes!("../assets/seven/wifi-item-2.rgba")),
    seven("seven/wifi-item-3", include_bytes!("../assets/seven/wifi-item-3.rgba")),
    seven("seven/wifi-item-6", include_bytes!("../assets/seven/wifi-item-6.rgba")),
    seven("seven/wifi-expando-15", include_bytes!("../assets/seven/wifi-expando-15.rgba")),
    seven("seven/wifi-expando-19", include_bytes!("../assets/seven/wifi-expando-19.rgba")),
    seven("seven/wifi-expando-23", include_bytes!("../assets/seven/wifi-expando-23.rgba")),
    // LISTVIEW 8 (collapsed) and 9 (expanded), normal, hot, pressed (the expanded normal above).
    seven("seven/wifi-expando-8-1-15", include_bytes!("../assets/seven/wifi-expando-8-1-15.rgba")),
    seven("seven/wifi-expando-8-1-19", include_bytes!("../assets/seven/wifi-expando-8-1-19.rgba")),
    seven("seven/wifi-expando-8-1-23", include_bytes!("../assets/seven/wifi-expando-8-1-23.rgba")),
    seven("seven/wifi-expando-8-2-15", include_bytes!("../assets/seven/wifi-expando-8-2-15.rgba")),
    seven("seven/wifi-expando-8-2-19", include_bytes!("../assets/seven/wifi-expando-8-2-19.rgba")),
    seven("seven/wifi-expando-8-2-23", include_bytes!("../assets/seven/wifi-expando-8-2-23.rgba")),
    seven("seven/wifi-expando-8-3-15", include_bytes!("../assets/seven/wifi-expando-8-3-15.rgba")),
    seven("seven/wifi-expando-8-3-19", include_bytes!("../assets/seven/wifi-expando-8-3-19.rgba")),
    seven("seven/wifi-expando-8-3-23", include_bytes!("../assets/seven/wifi-expando-8-3-23.rgba")),
    seven("seven/wifi-expando-9-2-15", include_bytes!("../assets/seven/wifi-expando-9-2-15.rgba")),
    seven("seven/wifi-expando-9-2-19", include_bytes!("../assets/seven/wifi-expando-9-2-19.rgba")),
    seven("seven/wifi-expando-9-2-23", include_bytes!("../assets/seven/wifi-expando-9-2-23.rgba")),
    seven("seven/wifi-expando-9-3-15", include_bytes!("../assets/seven/wifi-expando-9-3-15.rgba")),
    seven("seven/wifi-expando-9-3-19", include_bytes!("../assets/seven/wifi-expando-9-3-19.rgba")),
    seven("seven/wifi-expando-9-3-23", include_bytes!("../assets/seven/wifi-expando-9-3-23.rgba")),
    seven("seven/wifi-check-1-13", include_bytes!("../assets/seven/wifi-check-1-13.rgba")),
    seven("seven/wifi-check-2-13", include_bytes!("../assets/seven/wifi-check-2-13.rgba")),
    seven("seven/wifi-check-3-13", include_bytes!("../assets/seven/wifi-check-3-13.rgba")),
    seven("seven/wifi-check-5-13", include_bytes!("../assets/seven/wifi-check-5-13.rgba")),
    seven("seven/wifi-check-6-13", include_bytes!("../assets/seven/wifi-check-6-13.rgba")),
    seven("seven/wifi-check-7-13", include_bytes!("../assets/seven/wifi-check-7-13.rgba")),
    seven("seven/wifi-check-1-16", include_bytes!("../assets/seven/wifi-check-1-16.rgba")),
    seven("seven/wifi-check-2-16", include_bytes!("../assets/seven/wifi-check-2-16.rgba")),
    seven("seven/wifi-check-3-16", include_bytes!("../assets/seven/wifi-check-3-16.rgba")),
    seven("seven/wifi-check-5-16", include_bytes!("../assets/seven/wifi-check-5-16.rgba")),
    seven("seven/wifi-check-6-16", include_bytes!("../assets/seven/wifi-check-6-16.rgba")),
    seven("seven/wifi-check-7-16", include_bytes!("../assets/seven/wifi-check-7-16.rgba")),
    seven("seven/wifi-check-1-20", include_bytes!("../assets/seven/wifi-check-1-20.rgba")),
    seven("seven/wifi-check-2-20", include_bytes!("../assets/seven/wifi-check-2-20.rgba")),
    seven("seven/wifi-check-3-20", include_bytes!("../assets/seven/wifi-check-3-20.rgba")),
    seven("seven/wifi-check-5-20", include_bytes!("../assets/seven/wifi-check-5-20.rgba")),
    seven("seven/wifi-check-6-20", include_bytes!("../assets/seven/wifi-check-6-20.rgba")),
    seven("seven/wifi-check-7-20", include_bytes!("../assets/seven/wifi-check-7-20.rgba")),
    seven("seven/wifi-button-2-96", include_bytes!("../assets/seven/wifi-button-2-96.rgba")),
    seven("seven/wifi-button-3-96", include_bytes!("../assets/seven/wifi-button-3-96.rgba")),
    seven("seven/wifi-button-5-96", include_bytes!("../assets/seven/wifi-button-5-96.rgba")),
    seven("seven/wifi-button-2-120", include_bytes!("../assets/seven/wifi-button-2-120.rgba")),
    seven("seven/wifi-button-3-120", include_bytes!("../assets/seven/wifi-button-3-120.rgba")),
    seven("seven/wifi-button-5-120", include_bytes!("../assets/seven/wifi-button-5-120.rgba")),
    seven("seven/wifi-button-2-144", include_bytes!("../assets/seven/wifi-button-2-144.rgba")),
    seven("seven/wifi-button-3-144", include_bytes!("../assets/seven/wifi-button-3-144.rgba")),
    seven("seven/wifi-button-5-144", include_bytes!("../assets/seven/wifi-button-5-144.rgba")),
    seven("seven/wifi-button-2-168", include_bytes!("../assets/seven/wifi-button-2-168.rgba")),
    seven("seven/wifi-button-3-168", include_bytes!("../assets/seven/wifi-button-3-168.rgba")),
    seven("seven/wifi-button-5-168", include_bytes!("../assets/seven/wifi-button-5-168.rgba")),
    seven("seven/wifi-button-2-192", include_bytes!("../assets/seven/wifi-button-2-192.rgba")),
    seven("seven/wifi-button-3-192", include_bytes!("../assets/seven/wifi-button-3-192.rgba")),
    seven("seven/wifi-button-5-192", include_bytes!("../assets/seven/wifi-button-5-192.rgba")),
    seven("seven/wifi-signal-0-24", include_bytes!("../assets/seven/wifi-signal-0-24.rgba")),
    seven("seven/wifi-signal-open-0-24", include_bytes!("../assets/seven/wifi-signal-open-0-24.rgba")),
    seven("seven/wifi-signal-1-24", include_bytes!("../assets/seven/wifi-signal-1-24.rgba")),
    seven("seven/wifi-signal-open-1-24", include_bytes!("../assets/seven/wifi-signal-open-1-24.rgba")),
    seven("seven/wifi-signal-2-24", include_bytes!("../assets/seven/wifi-signal-2-24.rgba")),
    seven("seven/wifi-signal-open-2-24", include_bytes!("../assets/seven/wifi-signal-open-2-24.rgba")),
    seven("seven/wifi-signal-3-24", include_bytes!("../assets/seven/wifi-signal-3-24.rgba")),
    seven("seven/wifi-signal-open-3-24", include_bytes!("../assets/seven/wifi-signal-open-3-24.rgba")),
    seven("seven/wifi-signal-4-24", include_bytes!("../assets/seven/wifi-signal-4-24.rgba")),
    seven("seven/wifi-signal-open-4-24", include_bytes!("../assets/seven/wifi-signal-open-4-24.rgba")),
    seven("seven/wifi-signal-5-24", include_bytes!("../assets/seven/wifi-signal-5-24.rgba")),
    seven("seven/wifi-signal-open-5-24", include_bytes!("../assets/seven/wifi-signal-open-5-24.rgba")),
    seven("seven/wifi-signal-0-32", include_bytes!("../assets/seven/wifi-signal-0-32.rgba")),
    seven("seven/wifi-signal-open-0-32", include_bytes!("../assets/seven/wifi-signal-open-0-32.rgba")),
    seven("seven/wifi-signal-1-32", include_bytes!("../assets/seven/wifi-signal-1-32.rgba")),
    seven("seven/wifi-signal-open-1-32", include_bytes!("../assets/seven/wifi-signal-open-1-32.rgba")),
    seven("seven/wifi-signal-2-32", include_bytes!("../assets/seven/wifi-signal-2-32.rgba")),
    seven("seven/wifi-signal-open-2-32", include_bytes!("../assets/seven/wifi-signal-open-2-32.rgba")),
    seven("seven/wifi-signal-3-32", include_bytes!("../assets/seven/wifi-signal-3-32.rgba")),
    seven("seven/wifi-signal-open-3-32", include_bytes!("../assets/seven/wifi-signal-open-3-32.rgba")),
    seven("seven/wifi-signal-4-32", include_bytes!("../assets/seven/wifi-signal-4-32.rgba")),
    seven("seven/wifi-signal-open-4-32", include_bytes!("../assets/seven/wifi-signal-open-4-32.rgba")),
    seven("seven/wifi-signal-5-32", include_bytes!("../assets/seven/wifi-signal-5-32.rgba")),
    seven("seven/wifi-signal-open-5-32", include_bytes!("../assets/seven/wifi-signal-open-5-32.rgba")),
    seven("seven/wifi-signal-0-48", include_bytes!("../assets/seven/wifi-signal-0-48.rgba")),
    seven("seven/wifi-signal-open-0-48", include_bytes!("../assets/seven/wifi-signal-open-0-48.rgba")),
    seven("seven/wifi-signal-1-48", include_bytes!("../assets/seven/wifi-signal-1-48.rgba")),
    seven("seven/wifi-signal-open-1-48", include_bytes!("../assets/seven/wifi-signal-open-1-48.rgba")),
    seven("seven/wifi-signal-2-48", include_bytes!("../assets/seven/wifi-signal-2-48.rgba")),
    seven("seven/wifi-signal-open-2-48", include_bytes!("../assets/seven/wifi-signal-open-2-48.rgba")),
    seven("seven/wifi-signal-3-48", include_bytes!("../assets/seven/wifi-signal-3-48.rgba")),
    seven("seven/wifi-signal-open-3-48", include_bytes!("../assets/seven/wifi-signal-open-3-48.rgba")),
    seven("seven/wifi-signal-4-48", include_bytes!("../assets/seven/wifi-signal-4-48.rgba")),
    seven("seven/wifi-signal-open-4-48", include_bytes!("../assets/seven/wifi-signal-open-4-48.rgba")),
    seven("seven/wifi-signal-5-48", include_bytes!("../assets/seven/wifi-signal-5-48.rgba")),
    seven("seven/wifi-signal-open-5-48", include_bytes!("../assets/seven/wifi-signal-open-5-48.rgba")),
    // A Jump List's face: StartPanelPriv part 12 (779, 1x149, margins 0, 0, 9, 9; opaque).
    seven("seven/jump-face-779-pm", include_bytes!("../assets/seven/jump-face-779-pm.rgba")),
    // Its entries' pictures: imageres.dll 5100 (unpin), 5101 (pin), 5102 (close window); 16, 20,
    // 24, 32, straight.
    seven("seven/jump-unpin-16", include_bytes!("../assets/seven/jump-unpin-16.rgba")),
    seven("seven/jump-unpin-20", include_bytes!("../assets/seven/jump-unpin-20.rgba")),
    seven("seven/jump-unpin-24", include_bytes!("../assets/seven/jump-unpin-24.rgba")),
    seven("seven/jump-unpin-32", include_bytes!("../assets/seven/jump-unpin-32.rgba")),
    seven("seven/jump-pin-16", include_bytes!("../assets/seven/jump-pin-16.rgba")),
    seven("seven/jump-pin-20", include_bytes!("../assets/seven/jump-pin-20.rgba")),
    seven("seven/jump-pin-24", include_bytes!("../assets/seven/jump-pin-24.rgba")),
    seven("seven/jump-pin-32", include_bytes!("../assets/seven/jump-pin-32.rgba")),
    seven("seven/jump-close-16", include_bytes!("../assets/seven/jump-close-16.rgba")),
    seven("seven/jump-close-20", include_bytes!("../assets/seven/jump-close-20.rgba")),
    seven("seven/jump-close-24", include_bytes!("../assets/seven/jump-close-24.rgba")),
    seven("seven/jump-close-32", include_bytes!("../assets/seven/jump-close-32.rgba")),
    // Windows 7's controls in Bevel95's property sheets (`core::aero_controls`): aero.msstyles' own
    // 96-DPI pictures (IMAGE 516 Button.PushButton, 508 CheckBox, 517 RadioButton, 515 GroupBox, 527
    // ComboBox.ReadOnly, 822 Tab.TabItem), straight alpha, their states one under the other.
    seven("seven/aero-push-button", include_bytes!("../assets/seven/aero-push-button.rgba")),
    seven("seven/aero-check-box", include_bytes!("../assets/seven/aero-check-box.rgba")),
    seven("seven/aero-radio-button", include_bytes!("../assets/seven/aero-radio-button.rgba")),
    seven("seven/aero-group-box", include_bytes!("../assets/seven/aero-group-box.rgba")),
    seven("seven/aero-combo-readonly", include_bytes!("../assets/seven/aero-combo-readonly.rgba")),
    seven("seven/aero-tab-item", include_bytes!("../assets/seven/aero-tab-item.rgba")),
    // ScrollBar parts 1 (the arrow button, IMAGE 717, 20 states of 17, with its glyph 718, 20 of 13),
    // 3 (the vertical thumb, 733, 5 of 22), 9 (its gripper, 724, 5 of 10) and 6 (the vertical
    // track, 728, 5 rows of 14).
    seven("seven/aero-scroll-arrow", include_bytes!("../assets/seven/aero-scroll-arrow.rgba")),
    seven("seven/aero-scroll-glyph", include_bytes!("../assets/seven/aero-scroll-glyph.rgba")),
    seven("seven/aero-scroll-thumb", include_bytes!("../assets/seven/aero-scroll-thumb.rgba")),
    seven("seven/aero-scroll-gripper", include_bytes!("../assets/seven/aero-scroll-gripper.rgba")),
    seven("seven/aero-scroll-track", include_bytes!("../assets/seven/aero-scroll-track.rgba")),
    // Their caption's X (`core::aero_controls::frame`): aero.msstyles' DWM atlas (STREAM 971),
    // DWMWindow parts 9 and 10 (the close button alone, in front and not, 4 states of 22; the
    // atlas's ATLASRECT 8002), 12 (its 96-DPI glyph, 4 of 14) and 11 (the red glow round it when
    // hot), straight alpha as the atlas holds them.
    seven("seven/dwm-close", include_bytes!("../assets/seven/dwm-close.rgba")),
    seven("seven/dwm-close-inactive", include_bytes!("../assets/seven/dwm-close-inactive.rgba")),
    seven("seven/dwm-close-glyph", include_bytes!("../assets/seven/dwm-close-glyph.rgba")),
    seven("seven/dwm-close-glow", include_bytes!("../assets/seven/dwm-close-glow.rgba")),
    // Their caption's icon: Taskbar and Start Menu Properties' (imageres.dll icon group 80, 16 x 16,
    // straight alpha; found by matching the contributor's VM's caption).
    seven("seven/sheet-icon", include_bytes!("../assets/seven/sheet-icon.rgba")),
    // The same icon as Windows 7 draws it on a frame without DWM (lighter): solved, colour and
    // alpha, from the contributor's VM's sheet in front and behind (two known caption backgrounds).
    seven("seven/sheet-icon-basic", include_bytes!("../assets/seven/sheet-icon-basic.rgba")),
    // The same caption under Windows 7 Basic: aero.msstyles' Window parts 1 (IMAGE 934, the
    // caption, 2 states), 7, 8 and 9 (941, 942, 940: the frame's left, right and bottom), 18 and 23
    // (936, 943: the close button, 8 states) and its 96-DPI glyph (937).
    seven("seven/basic-caption", include_bytes!("../assets/seven/basic-caption.rgba")),
    seven("seven/basic-frame-left", include_bytes!("../assets/seven/basic-frame-left.rgba")),
    seven("seven/basic-frame-right", include_bytes!("../assets/seven/basic-frame-right.rgba")),
    seven("seven/basic-frame-bottom", include_bytes!("../assets/seven/basic-frame-bottom.rgba")),
    seven("seven/basic-close", include_bytes!("../assets/seven/basic-close.rgba")),
    seven("seven/basic-close-glyph", include_bytes!("../assets/seven/basic-close-glyph.rgba")),
];

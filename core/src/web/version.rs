//! Which Internet Explorer a look wears (lot 4, 2026-12-16): IE 4.01 under Windows 98, IE 5.01
//! under Windows 2000, IE 6 under the XP style, IE 7 under Vista and IE 8 under Windows 7.
//! Windows 95's own was IE 3, which nothing here paints yet: it keeps showing IE 4's window,
//! provisional as before (`BrowserWindow::era_for`), and that stays on the checklist.
//!
//! The version is a fact about the look, not a new era: `Era` still knows only 95, 98 and 2000
//! and `BarStyle` carries XP, Vista and 7, so the browser takes both (`IeVersion::of`), the same
//! way the Control Panel takes its `Look`. What the version changes here: the menus (IE 6's and
//! IE 7/8's own entries), the status bar's parts, the tab strip and Aero frame of IE 7/8, and
//! the name the About line would say. Art is drawn by code or is the existing sheets'; no
//! Microsoft picture is added.

use crate::theme::{BarStyle, Era};

/// An Internet Explorer, as a look wears it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IeVersion {
    /// Windows 98's (and, provisionally, Windows 95's: its own IE 3 is not painted yet).
    #[default]
    Ie4,
    /// Windows 2000's.
    Ie5,
    /// Windows XP's.
    Ie6,
    /// Windows Vista's: tabs and the Aero frame arrive.
    Ie7,
    /// Windows 7's: tabs and Aero, as IE 7 with its own menus.
    Ie8,
}

impl IeVersion {
    /// The browser of a running look: the bar style names the later Windows, the classic style
    /// leaves the era to say which. Windows 3.1 had no Internet Explorer of its own in the box;
    /// its look borrows 95's windows, so it borrows this one too.
    pub const fn of(era: Era, style: BarStyle) -> IeVersion {
        match style {
            BarStyle::Xp => IeVersion::Ie6,
            BarStyle::Vista => IeVersion::Ie7,
            BarStyle::Seven => IeVersion::Ie8,
            BarStyle::Classic | BarStyle::Win31 => match era {
                Era::Win95 | Era::Win98 => IeVersion::Ie4,
                Era::Win2000 => IeVersion::Ie5,
            },
        }
    }

    /// The era whose frame, colours and pictures paint this browser (XP, Vista and 7 over the
    /// 2000 look, as the rest of Bevel95 paints under those styles; the Aero frame of IE 7/8 is
    /// drawn over it by code in `tabs`).
    pub const fn era(self) -> Era {
        match self {
            IeVersion::Ie4 => Era::Win98,
            IeVersion::Ie5 | IeVersion::Ie6 | IeVersion::Ie7 | IeVersion::Ie8 => Era::Win2000,
        }
    }

    /// Its name, as its own About box and the checklist say it.
    pub const fn name(self) -> &'static str {
        match self {
            IeVersion::Ie4 => "Internet Explorer 4.01",
            IeVersion::Ie5 => "Internet Explorer 5.01",
            IeVersion::Ie6 => "Internet Explorer 6",
            IeVersion::Ie7 => "Internet Explorer 7",
            IeVersion::Ie8 => "Internet Explorer 8",
        }
    }

    /// Whether it has the tab strip (IE 7 on).
    pub const fn has_tabs(self) -> bool {
        matches!(self, IeVersion::Ie7 | IeVersion::Ie8)
    }

    /// Whether its frame is Aero glass (Vista's and 7's), drawn by code over the classic frame.
    pub const fn aero(self) -> bool {
        matches!(self, IeVersion::Ie7 | IeVersion::Ie8)
    }

    /// Whether it is IE 6 or later: the Tools menu, Organize Favorites and History as their own
    /// entries, the address bar's Go button.
    pub const fn six_or_later(self) -> bool {
        matches!(self, IeVersion::Ie6 | IeVersion::Ie7 | IeVersion::Ie8)
    }

    /// The status bar's fixed parts after the text, as each version had them (IE 4 measured;
    /// IE 5 measured; IE 6 as IE 5's with a wider zone for its privacy report icon; IE 7/8 the
    /// zoom part at the end). PROVISIONAL for IE 6-8: no Reference PC ran them, the widths are
    /// the documented parts at the classic scale, to be checked on a real Windows.
    pub const fn status_parts(self) -> &'static [i32] {
        match self {
            IeVersion::Ie4 => &[148, 22, 22, 22, 290],
            IeVersion::Ie5 => &[22, 22, 151],
            IeVersion::Ie6 => &[22, 22, 22, 151],
            IeVersion::Ie7 => &[22, 151, 64],
            IeVersion::Ie8 => &[22, 22, 151, 64],
        }
    }

    /// The zone words of the status bar's last-but-one part (IE 7/8 put zoom after the zone).
    pub const fn zone_words(self, local: bool) -> &'static str {
        match (local, self) {
            (true, _) => "My Computer",
            (false, IeVersion::Ie4) => "Internet zone",
            (false, _) => "Internet",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_look_wears_its_own_explorer() {
        assert_eq!(IeVersion::of(Era::Win98, BarStyle::Classic), IeVersion::Ie4);
        assert_eq!(IeVersion::of(Era::Win95, BarStyle::Classic), IeVersion::Ie4, "95's IE 3 is not painted yet");
        assert_eq!(IeVersion::of(Era::Win2000, BarStyle::Classic), IeVersion::Ie5);
        assert_eq!(IeVersion::of(Era::Win2000, BarStyle::Xp), IeVersion::Ie6);
        assert_eq!(IeVersion::of(Era::Win2000, BarStyle::Vista), IeVersion::Ie7);
        assert_eq!(IeVersion::of(Era::Win2000, BarStyle::Seven), IeVersion::Ie8);
        assert!(IeVersion::Ie7.has_tabs() && IeVersion::Ie8.aero());
        assert!(!IeVersion::Ie6.has_tabs() && IeVersion::Ie6.six_or_later());
        assert_eq!(IeVersion::Ie6.era(), Era::Win2000);
    }
}

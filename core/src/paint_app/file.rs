//! Paint's files, the parts that need no Windows: the name the title shows, the extension a save
//! adds, the recent files as the File menu shows them, the words of the messages, and a picture
//! read by Bevel95's reader turned into Paint's canvas (decisions.md, "Paint", step 5).

use super::picture::Picture;
use super::settings::MAX_SIDE;

/// The kinds the Open window offers: 98's three (notes §6), "All Picture Files" with what Bevel95's
/// reader takes (98's list depended on the graphic filters installed).
pub const OPEN_KINDS: [(&str, &str); 3] = [
    ("Bitmap Files (*.bmp)", "*.bmp"),
    ("All Picture Files", "*.bmp;*.dib;*.jpg;*.jpeg;*.png;*.gif"),
    ("All Files", "*.*"),
];

/// The one kind the Save As window offers (98's own words for its fourth kind).
pub const SAVE_KINDS: [(&str, &str); 1] = [("24-bit Bitmap (*.bmp;*.dib)", "*.bmp;*.dib")];

/// How many recent files the File menu keeps (98's four).
pub const RECENT: usize = 4;

/// The window's title before the first save.
pub const UNTITLED: &str = "untitled";

/// The name the title shows for the file at `path`: its name without the extension, as 98's
/// "p24 - Paint" after saving p24.bmp.
pub fn title_name(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    match file.rfind('.') {
        Some(i) if i > 0 => file[..i].to_string(),
        _ => file.to_string(),
    }
}

/// The path a save writes: `.bmp` added when the name typed has no extension (Windows' Save As
/// window adds it too, `lpstrDefExt`; this keeps the rule whatever the window did).
pub fn with_extension(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    match file.rfind('.') {
        Some(i) if i > 0 && i + 1 < file.len() => path.to_string(),
        Some(i) if i + 1 == file.len() => format!("{path}bmp"),
        _ => format!("{path}.bmp"),
    }
}

/// The folder of the file at `path` (remembered as the next file window's folder).
pub fn folder_of(path: &str) -> Option<String> {
    let i = path.rfind(['\\', '/'])?;
    let folder = &path[..i];
    // "C:" alone means the drive's current folder: the root is meant.
    Some(if folder.ends_with(':') { format!("{folder}\\") } else { folder.to_string() })
}

/// The recent files with `path` put first (once, case aside), at most `RECENT`.
pub fn recent_with(recent: &[String], path: &str) -> Vec<String> {
    let mut v = vec![path.to_string()];
    v.extend(recent.iter().filter(|r| !r.eq_ignore_ascii_case(path)).cloned());
    v.truncate(RECENT);
    v
}

/// A recent file as the File menu shows it (MFC's rule, as 98's "1 c:\qmono"): the path without
/// its extension; a long one keeps its drive and its last parts, "..." between.
pub fn recent_label(path: &str) -> String {
    const MOST: usize = 30;
    let shown = match path.rfind('.') {
        Some(i) if i > path.rfind(['\\', '/']).map_or(0, |s| s + 1) => &path[..i],
        _ => path,
    };
    if shown.chars().count() <= MOST {
        return shown.to_string();
    }
    let parts: Vec<&str> = shown.split('\\').collect();
    if parts.len() < 3 {
        return shown.to_string();
    }
    let last = parts[parts.len() - 1];
    // The drive, "...", and as many last folders as fit.
    let mut tail = last.to_string();
    for p in parts[1..parts.len() - 1].iter().rev() {
        let longer = format!("{p}\\{tail}");
        if parts[0].len() + 5 + longer.chars().count() > MOST {
            break;
        }
        tail = longer;
    }
    format!("{}\\...\\{tail}", parts[0])
}

/// The question before a changed picture is left: 98's "Save changes to untitled?" (MFC's words;
/// a saved picture is named by its full path, as MFC did).
pub fn save_question(path: Option<&str>) -> String {
    format!("Save changes to {}?", path.unwrap_or(UNTITLED))
}

/// What Open says when a file cannot be read (98's words, PROVISIONAL: not captured on the PC).
pub const CANNOT_READ: &str = "Paint cannot read this file. This is not a valid bitmap file, or its format is not currently supported.";
/// What Open says when a picture is larger than Paint takes (Bevel95's own words).
pub const TOO_LARGE: &str = "This picture is too large for Paint. Paint opens pictures of up to 4096 x 4096 pixels.";
/// What Save says when the file could not be written (Bevel95's own words; the old file is as it was).
pub const CANNOT_SAVE: &str = "Paint could not save this file. The disk may be full or write-protected, or the file is in use. The file on the disk has not been changed.";

/// A save refused before anything was written (Bevel95's own words; the review of 2026-12-01).
pub fn read_only(path: &str) -> String {
    format!("The file {path} is read-only, so Paint does not save over it.\n\nUse Save As to save the picture under another name.")
}
pub fn several_names(path: &str) -> String {
    format!(
        "The file {path} has more than one name on the disk (a hard link). Paint does not write over such a file, so it has not been changed.\n\nUse Save As to save the picture under another name."
    )
}
pub fn bad_name(path: &str) -> String {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    format!("Windows cannot keep a file named \"{name}\" (a name may not end in a dot or a space, nor be a device's name such as CON or NUL).\n\nChoose another name.")
}
/// Reading or saving stopped inside Paint (a fault of Paint's: the review's finding 7).
pub const WORK_FAILED: &str = "Paint could not finish reading or saving the file because of an error inside Paint. Your picture is still here: save it, under another name if need be.";

/// File > Set As Wallpaper (Tiled / Centered): background.txt's text with the look's wallpaper
/// made the picture's file (its whole path, as Display Properties' Browse... keeps a person's own
/// picture), tiled or centred; the look's pattern and every other look's lines stay. Under XP's bar
/// style (`xp`) the XP style's own choice is the one changed, never the 2000 look's that its
/// programs draw in (an outside review of 2026-12-12, finding 21: XP's desktop did not change and
/// the 2000 look's wallpaper did).
pub fn wallpaper_text(text: &str, era: crate::theme::Era, xp: bool, path: &str, tiled: bool) -> String {
    use crate::display::{self, Show};
    if xp {
        let mut choice = display::parse_xp(text);
        choice.wallpaper = Some(path.to_string());
        choice.show = if tiled { Show::Tile } else { Show::Center };
        return display::with_xp_choice(text, &choice);
    }
    let i = match era {
        crate::theme::Era::Win95 => 0,
        crate::theme::Era::Win98 => 1,
        crate::theme::Era::Win2000 => 2,
    };
    let mut choice = display::parse(text)[i].clone();
    choice.wallpaper = Some(path.to_string());
    choice.show = if tiled { Show::Tile } else { Show::Center };
    display::with_choice(text, era, &choice)
}

/// A picture read by Bevel95's reader (32-bit, 0xAARRGGBB, not premultiplied) as Paint's canvas:
/// see-through pixels laid on white (a PNG's or GIF's). None when it is larger than Paint takes.
pub fn canvas_of(w: i32, h: i32, pixels: &[u32]) -> Option<Picture> {
    if !(1..=MAX_SIDE).contains(&w) || !(1..=MAX_SIDE).contains(&h) || pixels.len() != (w as usize) * (h as usize) {
        return None;
    }
    let px = pixels
        .iter()
        .map(|&p| {
            let a = p >> 24;
            if a == 255 {
                return p;
            }
            let over = |c: u32| (c * a + 255 * (255 - a) + 127) / 255;
            0xFF00_0000 | over((p >> 16) & 0xFF) << 16 | over((p >> 8) & 0xFF) << 8 | over(p & 0xFF)
        })
        .collect();
    Some(Picture { w, h, px })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_as_wallpaper_changes_only_the_looks_wallpaper() {
        use crate::display::{Show, parse};
        use crate::theme::Era;
        let t = wallpaper_text("", Era::Win98, false, "C:\\Pictures\\kid.bmp", true);
        let c = parse(&t);
        assert_eq!(c[1].wallpaper.as_deref(), Some("C:\\Pictures\\kid.bmp"));
        assert_eq!(c[1].show, Show::Tile);
        assert_eq!(c[0], crate::display::Choice::plain(), "95's lines stay");
        let again = wallpaper_text(&t, Era::Win98, false, "C:\\Pictures\\kid.bmp", false);
        assert_eq!(parse(&again)[1].show, Show::Center);
    }

    /// An outside review of 2026-12-12, finding 21: under XP's bar style (Paint draws in the 2000
    /// look) Set As Wallpaper changes the XP style's choice, and the 2000 look's stays; and the other
    /// way round.
    #[test]
    fn set_as_wallpaper_under_xp_changes_xps_choice_only() {
        use crate::display::{Show, parse, parse_xp, xp_default};
        use crate::theme::Era;
        let classic = wallpaper_text("", Era::Win2000, false, "C:\\Pictures\\old.bmp", true);
        let both = wallpaper_text(&classic, Era::Win2000, true, "C:\\Pictures\\kid.bmp", false);
        let xp = parse_xp(&both);
        assert_eq!((xp.wallpaper.as_deref(), xp.show), (Some("C:\\Pictures\\kid.bmp"), Show::Center));
        assert_eq!(parse(&both)[2], parse(&classic)[2], "the 2000 look's choice stays");
        assert_eq!(parse(&both)[2].wallpaper.as_deref(), Some("C:\\Pictures\\old.bmp"));
        let back = wallpaper_text(&both, Era::Win2000, false, "C:\\Pictures\\new.bmp", true);
        assert_eq!(parse_xp(&back), xp, "XP's choice stays when the 2000 look's changes");
        assert_eq!(parse_xp(&classic), xp_default(), "a classic look's change leaves XP's default");
    }

    #[test]
    fn the_title_shows_the_name_without_its_extension() {
        assert_eq!(title_name("C:\\My Documents\\p24.bmp"), "p24");
        assert_eq!(title_name("D:\\a.b\\drawing"), "drawing");
        assert_eq!(title_name("x.y.bmp"), "x.y");
        assert_eq!(title_name("C:\\.hidden"), ".hidden");
    }

    #[test]
    fn bmp_is_added_when_no_extension_is_typed() {
        assert_eq!(with_extension("C:\\pics\\cat"), "C:\\pics\\cat.bmp");
        assert_eq!(with_extension("C:\\pics\\cat."), "C:\\pics\\cat.bmp");
        assert_eq!(with_extension("C:\\pics\\cat.bmp"), "C:\\pics\\cat.bmp");
        assert_eq!(with_extension("C:\\pics\\cat.dib"), "C:\\pics\\cat.dib");
        assert_eq!(with_extension("C:\\my.pics\\cat"), "C:\\my.pics\\cat.bmp");
    }

    #[test]
    fn folders_and_recent_files() {
        assert_eq!(folder_of("C:\\a\\b.bmp").as_deref(), Some("C:\\a"));
        assert_eq!(folder_of("C:\\b.bmp").as_deref(), Some("C:\\"));
        assert_eq!(folder_of("b.bmp"), None);
        let r = recent_with(&["C:\\a.bmp".into(), "C:\\B.bmp".into(), "C:\\c.bmp".into(), "C:\\d.bmp".into()], "C:\\b.bmp");
        assert_eq!(r, vec!["C:\\b.bmp", "C:\\a.bmp", "C:\\c.bmp", "C:\\d.bmp"]);
        assert_eq!(recent_with(&r, "C:\\e.bmp").len(), RECENT);
        assert_eq!(recent_label("c:\\qmono.bmp"), "c:\\qmono");
        let long = recent_label("C:\\Users\\someone\\Pictures\\Drawings\\2026\\a very long name.bmp");
        assert!(long.starts_with("C:\\...\\") && long.ends_with("a very long name"), "{long}");
    }

    #[test]
    fn see_through_pixels_are_laid_on_white_and_large_pictures_refused() {
        let p = canvas_of(2, 1, &[0x00FF_0000, 0x80FF_0000]).unwrap();
        assert_eq!(p.px, vec![0xFFFF_FFFF, 0xFFFF_7F7F]);
        assert!(canvas_of(4097, 1, &vec![0; 4097]).is_none());
        assert!(canvas_of(4096, 1, &vec![0xFF00_0000; 4096]).is_some());
        assert!(canvas_of(2, 2, &[0; 3]).is_none());
    }

    #[test]
    fn the_question_names_the_picture() {
        assert_eq!(save_question(None), "Save changes to untitled?");
        assert_eq!(save_question(Some("C:\\x.bmp")), "Save changes to C:\\x.bmp?");
    }
}

//! Personalize (lot 12): Windows 7's and Vista's themes, at our
//! charge, from the person's own ISO pack — never a third-party
//! theme pack. The extractor carries the `.theme` files and every
//! wallpaper they slideshow (`themes/…`, `wallpaper/…` in the pack);
//! this module reads a `.theme` file, says what applying it changes
//! (wallpaper slideshow, window colour, sounds, cursors, screen
//! saver), and paints the Personalize window to choose in.
//!
//! Applying touches only this program's own surfaces and, on
//! Windows with the person's confirmation, their own HKCU settings
//! — never a system file. The host carries out the plan; the plan
//! itself is pure and testable here.

use crate::fb::{Framebuffer, Icon, Rect};
use crate::seven::glass::Colorization;
use crate::text::Fonts;
use crate::theme::rgb;

/// One theme of an era, as the pack carries it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Theme {
    /// Pack name, e.g. `themes/nature`.
    pub pack_name: String,
    pub title: String,
    /// Wallpaper pack names the slideshow cycles (empty: keep the
    /// person's wallpaper).
    pub wallpapers: Vec<String>,
    pub slideshow_seconds: u32,
    pub color: Option<Colorization>,
    /// Sound scheme name from the .theme file, if it sets one.
    pub sounds: Option<String>,
    /// Cursor scheme name, if it sets one.
    pub cursors: Option<String>,
    /// Screen saver program name, if it sets one.
    pub screensaver: Option<String>,
}

/// Windows 7's installed themes on the owner's media (measured
/// 2026-12-17): the six Aero themes and the Ease of Access ones.
/// Vista's: Aero and Windows Classic. Regional themes sit only in
/// the component store on this media — not installed, not listed.
pub fn catalog(seven: bool) -> Vec<Theme> {
    let aero = |name: &str, title: &str, folder: Option<&str>, imgs: std::ops::Range<i32>| Theme {
        pack_name: format!("themes/{name}"),
        title: title.to_string(),
        wallpapers: folder
            .map(|f| imgs.map(|n| format!("wallpaper/{f}-img{n}")).collect())
            .unwrap_or_else(|| vec!["wallpaper/default".to_string()]),
        slideshow_seconds: 1800,
        color: Some(Colorization::default()),
        sounds: Some("Windows Default".to_string()),
        cursors: Some("Windows Aero".to_string()),
        screensaver: None,
    };
    if seven {
        let mut themes = vec![
            aero("aero", "Windows 7", None, 0..0),
            aero("architecture", "Architecture", Some("architecture"), 13..19),
            aero("characters", "Characters", Some("characters"), 19..25),
            aero("landscapes", "Landscapes", Some("landscapes"), 7..13),
            aero("nature", "Nature", Some("nature"), 1..7),
            aero("scenes", "Scenes", Some("scenes"), 25..31),
        ];
        for (name, title) in [
            ("basic", "Windows 7 Basic"),
            ("classic", "Windows Classic"),
            ("hc1", "High Contrast #1"),
            ("hc2", "High Contrast #2"),
            ("hcblack", "High Contrast Black"),
            ("hcwhite", "High Contrast White"),
        ] {
            themes.push(Theme {
                pack_name: format!("themes/ease-{name}"),
                title: title.to_string(),
                wallpapers: Vec::new(),
                slideshow_seconds: 0,
                color: None,
                sounds: None,
                cursors: None,
                screensaver: None,
            });
        }
        themes
    } else {
        vec![
            Theme {
                pack_name: "themes/aero".to_string(),
                title: "Windows Vista".to_string(),
                wallpapers: vec!["wallpaper/default".to_string()],
                slideshow_seconds: 0,
                color: Some(Colorization::default()),
                sounds: Some("Windows Default".to_string()),
                cursors: Some("Windows Aero".to_string()),
                screensaver: None,
            },
            Theme {
                pack_name: "themes/classic".to_string(),
                title: "Windows Classic".to_string(),
                wallpapers: Vec::new(),
                slideshow_seconds: 0,
                color: None,
                sounds: None,
                cursors: None,
                screensaver: None,
            },
        ]
    }
}

/// Reads a `.theme` file (INI) into what it changes: display name,
/// wallpaper/slideshow, colourisation, sound/cursor schemes and
/// screen saver. Unknown sections are ignored, as Windows ignores
/// them; nothing here is executed.
pub fn parse_theme(pack_name: &str, text: &str) -> Theme {
    let mut theme = Theme {
        pack_name: pack_name.to_string(),
        title: pack_name.rsplit('/').next().unwrap_or(pack_name).to_string(),
        wallpapers: Vec::new(),
        slideshow_seconds: 0,
        color: None,
        sounds: None,
        cursors: None,
        screensaver: None,
    };
    let mut section = String::new();
    let mut color = Colorization::default();
    let mut have_color = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_ascii_lowercase();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let (key, value) = (key.trim().to_ascii_lowercase(), value.trim().trim_matches('"'));
        match (section.as_str(), key.as_str()) {
            ("theme", "displayname") => {
                // "@%SystemRoot%\\...,-123" is a resource reference; the
                // catalog title stands instead of the reference.
                if !value.starts_with('@') && !value.is_empty() {
                    theme.title = value.to_string();
                }
            }
            ("control panel\\desktop", "wallpaper") if !value.is_empty() => {
                theme.wallpapers = vec![value.to_string()];
            }
            ("slideshow", "interval") => theme.slideshow_seconds = value.parse().unwrap_or(0) / 1000,
            ("slideshow", "imagesrootpath") if !value.is_empty() => {
                theme.wallpapers = vec![value.to_string()];
            }
            ("visualstyles", "colorizationcolor") => {
                if let Ok(v) = u32::from_str_radix(value.trim_start_matches("0x"), 16) {
                    color.color = v;
                    have_color = true;
                }
            }
            ("visualstyles", "colorizationcolorbalance") => {
                color.color_balance = value.parse().unwrap_or(color.color_balance);
                have_color = true;
            }
            ("visualstyles", "colorizationafterglowbalance") => {
                color.afterglow_balance = value.parse().unwrap_or(color.afterglow_balance);
                have_color = true;
            }
            ("visualstyles", "colorizationblurbg") | ("visualstyles", "colorizationblurbalance") => {
                color.blur_balance = value.parse().unwrap_or(color.blur_balance);
                have_color = true;
            }
            ("sounds", "scheme") | ("appevents\\schemes", "default") if !value.is_empty() => {
                theme.sounds = Some(value.to_string());
            }
            ("control panel\\cursors", "scheme") if !value.is_empty() => {
                theme.cursors = Some(value.to_string());
            }
            ("boot", "scrnsave.exe") | ("control panel\\desktop", "scrnsave.exe") if !value.is_empty() => {
                theme.screensaver = Some(value.to_string());
            }
            _ => {}
        }
    }
    if have_color {
        theme.color = Some(color);
    }
    theme
}

/// What applying a theme changes, in words for the confirmation and
/// as the host's work list. Only this program's surfaces and the
/// person's own settings — never a system file.
pub fn apply_plan(theme: &Theme) -> Vec<String> {
    let mut plan = Vec::new();
    if theme.wallpapers.len() > 1 {
        plan.push(format!(
            "desktop wallpaper slideshow: {} pictures from the pack, every {} minutes",
            theme.wallpapers.len(),
            (theme.slideshow_seconds / 60).max(1)
        ));
    } else if let Some(wallpaper) = theme.wallpapers.first() {
        plan.push(format!("desktop wallpaper: {wallpaper} from the pack"));
    }
    if let Some(color) = &theme.color {
        plan.push(format!(
            "window colour: {} (glass colourisation on our own windows)",
            color.name().unwrap_or("custom")
        ));
    }
    if let Some(sounds) = &theme.sounds {
        plan.push(format!("sound scheme: {sounds} (the pack's own sounds)"));
    }
    if let Some(cursors) = &theme.cursors {
        plan.push(format!("cursor scheme: {cursors} (the pack's own cursors)"));
    }
    if let Some(saver) = &theme.screensaver {
        plan.push(format!("screen saver: {saver} (our recreated one)"));
    }
    if plan.is_empty() {
        plan.push("window dress only; wallpaper, sounds and cursors stay as they are".to_string());
    }
    plan
}

/// The Personalize window: theme tiles in a grid (preview picture
/// from the pack where the host has one), the chosen one ringed,
/// and the four links along the bottom as Windows 7 lays them.
pub struct Personalize {
    pub themes: Vec<Theme>,
    pub chosen: usize,
}

pub fn tile_rect(window: Rect, index: usize) -> Rect {
    let (cols, tile_w, tile_h) = (4, 150, 118);
    let x = window.x + 24 + (index as i32 % cols) * (tile_w + 14);
    let y = window.y + 64 + (index as i32 / cols) * (tile_h + 14);
    Rect::new(x, y, tile_w, tile_h)
}

impl Personalize {
    pub fn hit(&self, window: Rect, x: i32, y: i32) -> Option<usize> {
        (0..self.themes.len()).find(|&i| tile_rect(window, i).contains(x, y))
    }

    pub fn paint(&self, fb: &mut Framebuffer, fonts: &Fonts, previews: &[Option<&Icon>]) {
        let window = Rect::new(0, 0, fb.width, fb.height);
        fb.fill(window, rgb(0xF0F0F0));
        fb.fill(Rect::new(0, 0, fb.width, 48), rgb(0xDCE8F5));
        let title = crate::text::segoe(16, false);
        title.draw(fb, 24, 14, "Personalize", rgb(0x1E3A5C));
        fonts.regular.draw(fb, 24, 48 - fonts.regular.height - 2, "Change the visuals and sounds on your computer", rgb(0x444444));
        for (i, theme) in self.themes.iter().enumerate() {
            let tile = tile_rect(window, i);
            fb.fill(tile, rgb(0xFFFFFF));
            let preview = Rect::new(tile.x + 6, tile.y + 6, tile.w - 12, tile.h - 34);
            match previews.get(i).copied().flatten() {
                Some(icon) => {
                    for y in 0..preview.h {
                        for x in 0..preview.w {
                            let sx = x * icon.width / preview.w.max(1);
                            let sy = y * icon.height / preview.h.max(1);
                            fb.set(preview.x + x, preview.y + y, icon.pixels[(sy * icon.width + sx) as usize] | 0xFF00_0000);
                        }
                    }
                }
                None => {
                    for y in 0..preview.h {
                        let share = y * 255 / preview.h.max(1);
                        fb.hline(preview.x, preview.y + y, preview.w, rgb(0x7FB2D9) + (share as u32) * 0x0101);
                    }
                }
            }
            // A little glass window over the preview, as the tiles show.
            let mini = Rect::new(preview.x + 18, preview.y + 14, preview.w - 36, 26);
            fb.fill(mini, rgb(0xB8DBFD));
            fb.frame(mini, rgb(0x5A7A9C), rgb(0x5A7A9C));
            let label = fonts.regular.elide(&theme.title, tile.w - 12);
            fonts.regular.draw(fb, tile.x + 6, tile.bottom() - 24, &label, rgb(0x222222));
            if i == self.chosen {
                fb.frame(tile, rgb(0x2E6DA8), rgb(0x2E6DA8));
                fb.frame(tile.inset(1, 1, 1, 1), rgb(0x2E6DA8), rgb(0x2E6DA8));
            } else {
                fb.frame(tile, rgb(0xC8C8C8), rgb(0xC8C8C8));
            }
        }
        let links = ["Desktop Background", "Window Color", "Sounds", "Screen Saver"];
        let y = fb.height - 36;
        let mut x = 24;
        for link in links {
            fonts.regular.draw(fb, x, y, link, rgb(0x0066CC));
            x += fonts.regular.measure(link) + 36;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogs_match_the_media() {
        let seven = catalog(true);
        assert_eq!(seven.len(), 12);
        assert_eq!(seven[4].title, "Nature");
        assert_eq!(seven[4].wallpapers.len(), 6);
        assert_eq!(seven[4].wallpapers[0], "wallpaper/nature-img1");
        assert_eq!(catalog(false).len(), 2);
    }

    #[test]
    fn a_theme_file_reads_into_its_changes() {
        let theme = parse_theme(
            "themes/nature",
            "[Theme]\nDisplayName=Nature\n[Control Panel\\Desktop]\nWallpaper=%SystemRoot%\\web\\wallpaper\\Nature\\img1.jpg\n\
             [Slideshow]\nInterval=1800000\n[VisualStyles]\nColorizationColor=0x6614A600\nColorizationColorBalance=5\n\
             [Control Panel\\Cursors]\nScheme=Windows Aero\n",
        );
        assert_eq!(theme.title, "Nature");
        assert_eq!(theme.slideshow_seconds, 1800);
        assert_eq!(theme.color.map(|c| c.color), Some(0x6614_A600));
        assert_eq!(theme.cursors.as_deref(), Some("Windows Aero"));
        assert!(apply_plan(&theme).iter().any(|line| line.contains("window colour")));
    }
}

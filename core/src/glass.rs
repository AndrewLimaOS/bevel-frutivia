//! OpenGlass-style glass for Bevel Frutivia's own Vista/7 windows
//! (lot 12, Athrio 2026-12-17), without touching system files and
//! without injecting into anybody else's window.
//!
//! OpenGlass itself restores DWM glass by hooking the compositor —
//! that road is closed here by the project's rules. This is the
//! equivalent system of our own, for the windows this program
//! paints: the backdrop behind the window is blurred with the
//! measured DWM kernel (`seven::glass`, read off a real Windows 7),
//! colourised with DWM's own formula and balances, laid with the
//! glass reflection, and the caption title keeps its white glow.
//! Blur strength, reflection strength, colourisation and glow are
//! adjustable (`Settings`, the `glass_*` lines of settings.txt).
//!
//! Honest reach: our own windows only. A third-party window's frame
//! belongs to that program and to the host compositor; without
//! injection there is no honest way to re-glass it, and this program
//! does not inject. On the Windows host the backdrop still has to be
//! captured (or DWM blur-behind asked for our own window) by the
//! platform layer — named in the parity checklist; the core engine
//! here takes the backdrop as a picture and is what the renders
//! prove.

use crate::fb::{Framebuffer, Rect};
use crate::seven::glass::{self as dwm, Colorization};

/// The glass controls (settings.txt `glass_*` lines).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub enabled: bool,
    /// Extra blur passes over the measured DWM kernel: 0 is DWM's
    /// own blur, up to 4 for a frostier frame.
    pub blur: u8,
    /// Reflection strength, percent of DWM's own (0..=200).
    pub reflection: u8,
    /// Colourisation: DWM's colour and balances.
    pub color: Colorization,
    /// Caption glow radius in pixels (0..=3; DWM's is 1).
    pub glow: u8,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { enabled: true, blur: 0, reflection: 100, color: Colorization::default(), glow: 1 }
    }
}

impl Settings {
    /// One settings.txt line (`glass_blur = 2` and friends), if it is
    /// one of ours; `None` leaves the line to the rest of the file.
    pub fn apply_line(&mut self, key: &str, value: &str) -> bool {
        let value = value.trim();
        match key.trim() {
            "glass" => self.enabled = matches!(value, "yes" | "on" | "true"),
            "glass_blur" => self.blur = value.parse::<u8>().unwrap_or(0).min(4),
            "glass_reflection" => self.reflection = value.parse::<u8>().unwrap_or(100).min(200),
            "glass_glow" => self.glow = value.parse::<u8>().unwrap_or(1).min(3),
            "glass_color" => {
                if let Some(c) = Colorization::named(value) {
                    self.color = c;
                } else if let Ok(rgb) = u32::from_str_radix(value, 16)
                    && value.len() == 6
                {
                    self.color.color = 0xFF00_0000 | (rgb & 0xFF_FFFF);
                }
            }
            "glass_intensity" => {
                // Colour balance percent; afterglow and blur share the rest
                // in DWM's own proportion.
                let intensity = value.parse::<u8>().unwrap_or(8).min(90);
                let rest = 100 - intensity;
                self.color.color_balance = intensity;
                self.color.afterglow_balance = (u16::from(rest) * 47 / 100) as u8;
                self.color.blur_balance = rest - self.color.afterglow_balance;
            }
            _ => return false,
        }
        true
    }

    /// The settings.txt lines for these controls.
    pub fn lines(&self) -> String {
        let color = self.color.name().map(|n| n.to_lowercase()).unwrap_or_else(|| format!("{:06X}", self.color.color & 0xFF_FFFF));
        format!(
            "glass = {}\nglass_blur = {}\nglass_reflection = {}\nglass_intensity = {}\nglass_color = {}\nglass_glow = {}\n",
            if self.enabled { "yes" } else { "no" },
            self.blur,
            self.reflection,
            self.color.color_balance,
            color,
            self.glow,
        )
    }
}

/// One extra box-blur pass (3x3) over a picture, edges repeated.
fn blur_pass(src: &Framebuffer) -> Framebuffer {
    let mut out = Framebuffer::new(src.width, src.height, 0xFF00_0000);
    for y in 0..src.height {
        for x in 0..src.width {
            let mut sum = [0u32; 3];
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let p = src.get((x + dx).clamp(0, src.width - 1), (y + dy).clamp(0, src.height - 1));
                    for (i, shift) in [16, 8, 0].into_iter().enumerate() {
                        sum[i] += (p >> shift) & 255;
                    }
                }
            }
            out.set(x, y, 0xFF00_0000 | (sum[0] / 9) << 16 | (sum[1] / 9) << 8 | (sum[2] / 9));
        }
    }
    out
}

/// The glass for a window `w`×`h` whose top-left is (`x0`, `y0`) in
/// `behind` (the screen picture around it, reaching past the window
/// where the screen goes on): DWM's measured blur and colourisation,
/// the adjustable extra blur, and the reflection at the chosen
/// strength, window-shifted as DWM shifts it. The whole window's
/// picture is returned; the caller lays the client over the middle,
/// so only the frame shows the glass.
pub fn window_glass(behind: &Framebuffer, x0: i32, y0: i32, w: i32, h: i32, settings: &Settings) -> Framebuffer {
    let mut glass = dwm::glass(behind, x0, y0, w, h, &settings.color);
    for _ in 0..settings.blur.min(4) {
        glass = blur_pass(&glass);
    }
    if settings.reflection > 0 {
        let strength = 0.9 * f32::from(settings.reflection) / 100.0;
        let reflect = dwm::window_reflection(x0 as f32 + w as f32 / 2.0, strength, behind.width, behind.height);
        for y in 0..glass.height {
            for x in 0..glass.width {
                let (grey_alpha, alpha) = reflect(x0 + x, y0 + y);
                if alpha <= 0.0 {
                    continue;
                }
                let p = glass.get(x, y);
                let ch = |v: u32| (((v & 255) as f32 * (1.0 - alpha) + grey_alpha + 0.5) as u32).min(255);
                glass.set(x, y, 0xFF00_0000 | ch(p >> 16) << 16 | ch(p >> 8) << 8 | ch(p));
            }
        }
    }
    glass
}

/// Lays `glass` (from `window_glass`, the window's own size) into the
/// frame of `fb` — everywhere outside `inside`, the client — leaving
/// the client picture untouched.
pub fn lay_frame(fb: &mut Framebuffer, glass: &Framebuffer, inside: Rect) {
    for y in 0..fb.height.min(glass.height) {
        for x in 0..fb.width.min(glass.width) {
            if !inside.contains(x, y) {
                fb.set(x, y, glass.get(x, y));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn busy() -> Framebuffer {
        let mut fb = Framebuffer::new(320, 240, 0xFF20_4060);
        for (i, p) in fb.pixels.iter_mut().enumerate() {
            *p = 0xFF00_0000 | ((i * 2654435761) as u32 & 0x00FF_FFFF);
        }
        fb
    }

    #[test]
    fn glass_blurs_and_the_controls_bite() {
        let behind = busy();
        let plain = window_glass(&behind, 40, 30, 200, 140, &Settings::default());
        // The busy backdrop shows through, blurred: neighbouring pixels
        // differ far less than the backdrop's own.
        let jump = |fb: &Framebuffer, x: i32, y: i32| {
            let (a, b) = (fb.get(x, y), fb.get(x + 1, y));
            (0..3).map(|i| ((a >> (8 * i)) & 255).abs_diff((b >> (8 * i)) & 255)).max().unwrap()
        };
        assert!(jump(&plain, 60, 60) < jump(&behind, 100, 90) || jump(&plain, 60, 60) < 40);
        let frostier = window_glass(&behind, 40, 30, 200, 140, &Settings { blur: 4, ..Settings::default() });
        assert_ne!(frostier.pixels, plain.pixels);
        let no_reflection = window_glass(&behind, 40, 30, 200, 140, &Settings { reflection: 0, ..Settings::default() });
        assert_ne!(no_reflection.pixels, plain.pixels);
        let ruby = window_glass(
            &behind,
            40,
            30,
            200,
            140,
            &Settings { color: Colorization::named("ruby").unwrap(), ..Settings::default() },
        );
        assert_ne!(ruby.pixels, plain.pixels);
        // The frame lays round the client, the client untouched.
        let mut window = Framebuffer::new(200, 140, 0xFFFF_FFFF);
        lay_frame(&mut window, &plain, Rect::new(8, 30, 184, 102));
        assert_eq!(window.get(100, 80), 0xFFFF_FFFF);
        assert_eq!(window.get(100, 10), plain.get(100, 10));
    }

    #[test]
    fn settings_lines_round_trip() {
        let mut settings = Settings::default();
        for (key, value) in [("glass_blur", "3"), ("glass_reflection", "50"), ("glass_color", "sea"), ("glass_glow", "2"), ("glass", "yes")] {
            assert!(settings.apply_line(key, value));
        }
        assert!(!settings.apply_line("era", "win95"));
        let mut again = Settings::default();
        for line in settings.lines().lines() {
            let (key, value) = line.split_once('=').unwrap();
            assert!(again.apply_line(key, value), "{line}");
        }
        assert_eq!(again.blur, 3);
        assert_eq!(again.reflection, 50);
        assert_eq!(again.glow, 2);
        assert_eq!(again.color.name(), Some("Sea"));
    }
}

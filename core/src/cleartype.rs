//! Windows 7's ClearType letters laid over a background (brief 120): GDI gives each of a letter
//! pixel's red, green and blue one of seven coverage levels (k of 6), and lays the letter's colour
//! over the background channel by channel through its gamma, not as `back + (ink - back) ×
//! coverage` in the screen's values (white on black gives 58 for a sixth, black on white 206 on
//! F0F0F0: the same coverage, two different steps).
//!
//! The blend is a stock Windows 7's (ClearType contrast 1200, Windows' default; white on black 0,
//! 58, 102, 144, 182, 219, 255), measured on the contributor's Windows 7 VM on 2026-12-09. The
//! levels were first read on the maintainers' Windows 7 Reference PC, which has the stock values
//! but whose emulator draws them differently (114, 155, 186, 212, 234): partly covered pixels came
//! out lighter than a stock Windows 7's.
//!
//! The Vista look uses this same table (its Segoe UI letters through `text::segoe`, and the Start
//! menu's bold words, `vista_start::word`), so its letters changed with it on 2026-12-09. It has
//! no golden pictures; its private comparison (`core/tests/vista_pc.rs`) sees the darker steps.
//!
//! The blend of a channel is Windows' own where it was measured: for the inks the Windows 7 style
//! draws with, channel by channel (black, white, the search hint's 6D6D6D, the program names'
//! 282828, the theme's 575757, 454545, 4B4B4B, the right-column pictures' 021571's three values,
//! 0070C0's) over every background value 0..=255 and every level, read off GDI's own drawing of
//! Segoe UI 12 px "WMag" in the VM (`TABLE`, from `art`; 99.6% of 133 000 channels over coloured
//! backgrounds as the table says). Any other ink takes gamma 2.2 in linear light, rounded
//! (PROVISIONAL).

/// The ink values whose blend was measured, in the table's order.
pub const MEASURED_INKS: [u8; 12] = [0x00, 0xFF, 0x6D, 0x57, 0x28, 0x45, 0x4B, 0x02, 0x15, 0x71, 0x70, 0xC0];

/// The measured blend: for ink `i` of `MEASURED_INKS`, background `b` and level `k` (0..=6),
/// byte `(i * 256 + b) * 7 + k`. Even the ends are Windows' own: a level of 0 does not always
/// leave the background as it was, nor 6 give the ink (Windows' blend goes through tables that
/// round: 282828 fully covered on white shows 272727, black on 111111 at level 0 shows 151515).
const TABLE: crate::art::Pic = crate::art::pic("letters/cleartype-blend", crate::art::ANY);

/// Gamma 2.2 in linear light: a sixth-step coverage `k` of `ink` over `back`, one channel.
pub fn by_gamma(ink: u8, back: u8, k: u8) -> u8 {
    let dec = |v: u8| (f64::from(v) / 255.0).powf(2.2);
    let lin = (dec(ink) * f64::from(k) + dec(back) * f64::from(6 - k)) / 6.0;
    (lin.powf(1.0 / 2.2) * 255.0).round().clamp(0.0, 255.0) as u8
}

/// One channel: coverage level `k` (0..=6) of `ink` over `back`.
pub fn channel(ink: u8, back: u8, k: u8) -> u8 {
    let k = k.min(6);
    match MEASURED_INKS.iter().position(|&m| m == ink) {
        Some(i) if TABLE.len() == MEASURED_INKS.len() * 256 * 7 => TABLE[(i * 256 + usize::from(back)) * 7 + usize::from(k)],
        _ => match k {
            0 => back,
            6 => ink,
            _ => by_gamma(ink, back, k),
        },
    }
}

/// A pixel: `levels` (red, green, blue; each 0..=6) of `ink` over `back` (0xAARRGGBB, opaque).
pub fn blend(back: u32, ink: u32, levels: [u8; 3]) -> u32 {
    let ch = |shift: u32, k: u8| u32::from(channel(((ink >> shift) & 0xFF) as u8, ((back >> shift) & 0xFF) as u8, k)) << shift;
    0xFF00_0000 | ch(16, levels[0]) | ch(8, levels[1]) | ch(0, levels[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stock Windows 7's steps (the VM's GDI): white on black, and black on the menus' F0F0F0.
    #[test]
    fn black_and_white_are_windows_own() {
        let white_on_black = [0u8, 58, 102, 144, 182, 219, 255];
        let black_on_menu = [240u8, 206, 171, 135, 96, 54, 0];
        for k in 0..=6u8 {
            assert_eq!(channel(255, 0, k), white_on_black[usize::from(k)], "white on black, level {k}");
            assert_eq!(channel(0, 0xF0, k), black_on_menu[usize::from(k)], "black on F0F0F0, level {k}");
        }
    }
}

//! Real program pictures: the freedesktop icon-theme lookup (the `Icon=` of a
//! `.desktop` file, or a StatusNotifier item's `IconName`) plus PNG decoding,
//! by hand over the `png` crate already in the lockfile. SVG-only icons are
//! skipped with the core's generic picture standing in: rendering SVG needs a
//! renderer this prototype does not pull in (see README).
//!
//! Lookup follows the Icon Theme specification's shape: icon base folders
//! (`~/.icons`, `$XDG_DATA_HOME/icons`, each `$XDG_DATA_DIRS/icons`, then
//! `/usr/share/pixmaps`), themes in order (the caller's theme from
//! `$BEVEL_LINUX_ICON_THEME` with its `Inherits=` chain, then `hicolor`, then
//! any other installed theme as a pragmatic last resort — the bar does not
//! yet ask the desktop which theme it uses), and inside a theme the size
//! folders (`16x16/apps`, `scalable/status`, ...). The closest size wins:
//! exact first, then the smallest larger (downscaling keeps detail), then
//! the largest smaller. Symbolic variants lose to full-color ones.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use bevel_core::fb::Icon;

/// Decoded pictures by (icon name, size, smooth), so repainting a menu never
/// re-reads the theme. `None` is cached too: a missing icon stays missing
/// until the bar restarts, as desktops cache it.
fn cache() -> &'static Mutex<HashMap<(String, i32, bool), Option<Icon>>> {
    static CACHE: OnceLock<Mutex<HashMap<(String, i32, bool), Option<Icon>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The picture for an `Icon=`/`IconName` value at `size`×`size`, or `None`
/// when the theme has no PNG for it (the caller keeps the generic picture).
/// `smooth` picks bilinear scaling (XP and later); the classic looks scale
/// by nearest pixel, as their own pictures were drawn.
pub fn program_icon(name: Option<&str>, size: i32, smooth: bool) -> Option<Icon> {
    let name = name.filter(|n| !n.is_empty())?;
    let key = (name.to_string(), size, smooth);
    if let Some(hit) = cache().lock().unwrap().get(&key) {
        return hit.clone();
    }
    let icon = lookup(name, size).and_then(|path| decode_png(&path).ok()).map(|raw| fit(&raw, size, smooth));
    cache().lock().unwrap().insert(key, icon.clone());
    icon
}

/// The icon base folders, best first.
fn base_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(&home).join(".icons"));
    }
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")));
    if let Some(home) = data_home {
        dirs.push(home.join("icons"));
    }
    let data_dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    for dir in data_dirs.split(':').filter(|d| !d.is_empty()) {
        dirs.push(Path::new(dir).join("icons"));
    }
    dirs
}

/// The themes to try, best first: `$BEVEL_LINUX_ICON_THEME` and what it
/// inherits, then `hicolor` (the spec's required fallback), then every other
/// installed theme (sorted, so the choice is stable) — a program whose icon
/// only its own theme ships still gets its picture.
fn themes(bases: &[PathBuf]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let push = |name: &str, out: &mut Vec<String>| {
        if !name.is_empty() && !out.iter().any(|t| t == name) {
            out.push(name.to_string());
        }
    };
    if let Ok(want) = std::env::var("BEVEL_LINUX_ICON_THEME") {
        // The theme and its Inherits chain, breadth-first, cycle-safe.
        let mut queue = vec![want];
        while let Some(theme) = queue.first().cloned() {
            queue.remove(0);
            if out.contains(&theme) {
                continue;
            }
            push(&theme, &mut out);
            for base in bases {
                if let Ok(index) = std::fs::read_to_string(base.join(&theme).join("index.theme")) {
                    for line in index.lines() {
                        if let Some(inherits) = line.trim().strip_prefix("Inherits=") {
                            queue.extend(inherits.split(',').map(|s| s.trim().to_string()));
                        }
                    }
                    break;
                }
            }
        }
    }
    push("hicolor", &mut out);
    let mut rest: Vec<String> = Vec::new();
    for base in bases {
        if let Ok(entries) = std::fs::read_dir(base) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if entry.path().is_dir() && !rest.contains(&name) {
                    rest.push(name);
                }
            }
        }
    }
    rest.sort();
    for theme in rest {
        push(&theme, &mut out);
    }
    out
}

/// One candidate file and the size its folder promises (`None`: scalable).
struct Candidate {
    path: PathBuf,
    size: Option<i32>,
    symbolic: bool,
}

/// How well a candidate serves `want`: lower is better. Exact size, then
/// smallest larger, then scalable, then largest smaller; symbolic last.
fn rank(candidate: &Candidate, want: i32) -> (i32, i32) {
    let symbolic = i32::from(candidate.symbolic);
    let fit = match candidate.size {
        Some(size) if size == want => 0,
        Some(size) if size > want => 1000 + (size - want),
        None => 2000,
        Some(size) => 3000 + (want - size),
    };
    (symbolic, fit)
}

/// Every PNG for `name` inside one theme folder of one base folder.
fn theme_candidates(theme_dir: &Path, name: &str) -> Vec<Candidate> {
    let mut out = Vec::new();
    let Ok(sizes) = std::fs::read_dir(theme_dir) else { return out };
    for size_entry in sizes.flatten() {
        let size_dir = size_entry.path();
        if !size_dir.is_dir() {
            continue;
        }
        let size_name = size_entry.file_name().to_string_lossy().into_owned();
        let (size, symbolic) = parse_size_dir(&size_name);
        // <theme>/<size>/<context>/<name>.png, and <theme>/<size>/<name>.png.
        let mut folders = vec![size_dir.clone()];
        if let Ok(contexts) = std::fs::read_dir(&size_dir) {
            folders.extend(contexts.flatten().map(|e| e.path()).filter(|p| p.is_dir()));
        }
        for folder in folders {
            let path = folder.join(format!("{name}.png"));
            if path.is_file() {
                let symbolic = symbolic || folder.file_name().is_some_and(|c| c == "symbolic");
                out.push(Candidate { path, size, symbolic });
            }
        }
    }
    out
}

/// `16x16` -> 16, `16x16@2x` -> 32 (the @2x folders hold double pixels),
/// `scalable`/`symbolic` -> no fixed size.
fn parse_size_dir(name: &str) -> (Option<i32>, bool) {
    let symbolic = name.contains("symbolic");
    let (base, scale) = match name.split_once('@') {
        Some((base, scale)) => (base, scale.trim_end_matches('x').parse::<i32>().unwrap_or(1)),
        None => (name, 1),
    };
    let size = base
        .split_once('x')
        .and_then(|(w, _)| w.parse::<i32>().ok())
        .map(|w| w * scale.max(1));
    (size, symbolic)
}

/// Finds the best PNG file for `name` at `size`, in the system's bases/themes.
pub fn lookup(name: &str, size: i32) -> Option<PathBuf> {
    lookup_in(&base_dirs(), &themes(&base_dirs()), name, size)
}

/// `lookup` over explicit bases and themes (the tests' fake theme tree).
pub fn lookup_in(bases: &[PathBuf], themes: &[String], name: &str, size: i32) -> Option<PathBuf> {
    // An absolute path is the file itself, when it is a PNG we can read.
    if name.starts_with('/') {
        let path = PathBuf::from(name);
        return (path.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) && path.is_file()).then_some(path);
    }
    // A name carrying its extension: the spec says strip it for themed lookup.
    let stem = name.strip_suffix(".png").or_else(|| name.strip_suffix(".svg")).or_else(|| name.strip_suffix(".xpm")).unwrap_or(name);
    for theme in themes {
        let mut candidates = Vec::new();
        for base in bases {
            candidates.extend(theme_candidates(&base.join(theme), stem));
        }
        if let Some(best) = candidates.iter().min_by_key(|c| rank(c, size)) {
            return Some(best.path.clone());
        }
    }
    // The legacy pixmaps folder, last.
    for dir in ["/usr/share/pixmaps", "/usr/local/share/pixmaps"] {
        let path = Path::new(dir).join(format!("{stem}.png"));
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

/// Decodes a PNG file into a core `Icon` (`0xAARRGGBB`, straight alpha).
/// Palette, grayscale and 16-bit files are expanded to 8-bit RGB(A).
pub fn decode_png(path: &Path) -> Result<Icon, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| format!("{}: {e}", path.display()))?;
    let mut buf = vec![0u8; reader.output_buffer_size().ok_or_else(|| format!("{}: no output size", path.display()))?];
    let info = reader.next_frame(&mut buf).map_err(|e| format!("{}: {e}", path.display()))?;
    let (width, height) = (info.width as i32, info.height as i32);
    if width <= 0 || height <= 0 || width > 4096 || height > 4096 {
        return Err(format!("{}: unreasonable size {width}x{height}", path.display()));
    }
    let channels = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Grayscale => 1,
        png::ColorType::Indexed => return Err(format!("{}: palette did not expand", path.display())),
    };
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for px in buf[..info.buffer_size()].chunks_exact(channels) {
        let (r, g, b, a) = match channels {
            4 => (px[0], px[1], px[2], px[3]),
            3 => (px[0], px[1], px[2], 255),
            2 => (px[0], px[0], px[0], px[1]),
            _ => (px[0], px[0], px[0], 255),
        };
        pixels.push((u32::from(a) << 24) | (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b));
    }
    Ok(Icon { width, height, pixels })
}

/// Fits `raw` into a `size`×`size` picture, aspect kept and centred on
/// transparency. Downscaling averages the covered pixels (alpha-weighted);
/// upscaling is nearest for the classic looks and bilinear for XP and
/// later (`smooth`).
pub fn fit(raw: &Icon, size: i32, smooth: bool) -> Icon {
    if raw.width == size && raw.height == size {
        return raw.clone();
    }
    let scale = size as f32 / raw.width.max(raw.height).max(1) as f32;
    let tw = ((raw.width as f32 * scale).round() as i32).clamp(1, size);
    let th = ((raw.height as f32 * scale).round() as i32).clamp(1, size);
    let resized = resize(raw, tw, th, smooth);
    if tw == size && th == size {
        return resized;
    }
    let mut pixels = vec![0u32; (size * size) as usize];
    let (ox, oy) = ((size - tw) / 2, (size - th) / 2);
    for y in 0..th {
        for x in 0..tw {
            pixels[((y + oy) * size + x + ox) as usize] = resized.pixels[(y * tw + x) as usize];
        }
    }
    Icon { width: size, height: size, pixels }
}

/// Resizes to exactly `tw`×`th`: area-averaged when shrinking (or when
/// `smooth` asks for it at any scale, where it reads as bilinear), nearest
/// when growing for the classic looks.
fn resize(raw: &Icon, tw: i32, th: i32, smooth: bool) -> Icon {
    let (sw, sh) = (raw.width.max(1), raw.height.max(1));
    let mut pixels = Vec::with_capacity((tw * th) as usize);
    for y in 0..th {
        for x in 0..tw {
            pixels.push(if !smooth && tw > sw && th > sh {
                let sx = (x * sw / tw).min(sw - 1);
                let sy = (y * sh / th).min(sh - 1);
                raw.pixels[(sy * sw + sx) as usize]
            } else if smooth && tw >= sw && th >= sh {
                bilinear(raw, (x as f32 + 0.5) * sw as f32 / tw as f32 - 0.5, (y as f32 + 0.5) * sh as f32 / th as f32 - 0.5)
            } else {
                // The source rectangle this pixel covers, averaged with
                // fractional edge weights, alpha-premultiplied.
                let (x0, x1) = (x as f32 * sw as f32 / tw as f32, (x + 1) as f32 * sw as f32 / tw as f32);
                let (y0, y1) = (y as f32 * sh as f32 / th as f32, (y + 1) as f32 * sh as f32 / th as f32);
                let mut sum = [0f32; 4];
                let mut total = 0f32;
                for sy in y0.floor() as i32..(y1.ceil() as i32).min(sh) {
                    let wy = (y1.min(sy as f32 + 1.0) - y0.max(sy as f32)).max(0.0);
                    for sx in x0.floor() as i32..(x1.ceil() as i32).min(sw) {
                        let weight = wy * (x1.min(sx as f32 + 1.0) - x0.max(sx as f32)).max(0.0);
                        let p = raw.pixels[(sy * sw + sx) as usize];
                        let a = (p >> 24) as f32 / 255.0;
                        sum[0] += a * weight;
                        for (k, shift) in [16, 8, 0].into_iter().enumerate() {
                            sum[k + 1] += ((p >> shift) & 0xFF) as f32 * a * weight;
                        }
                        total += weight;
                    }
                }
                if sum[0] <= 0.0 || total <= 0.0 {
                    0
                } else {
                    let channel = |k: usize| (sum[k] / sum[0]).round().clamp(0.0, 255.0) as u32;
                    ((((sum[0] / total) * 255.0).round() as u32) << 24)
                        | (channel(1) << 16)
                        | (channel(2) << 8)
                        | channel(3)
                }
            });
        }
    }
    Icon { width: tw, height: th, pixels }
}

/// Bilinear sample at fractional (x, y), alpha-premultiplied so transparent
/// edges do not bleed their stored color.
fn bilinear(icon: &Icon, x: f32, y: f32) -> u32 {
    let (w, h) = (icon.width, icon.height);
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let mut sum = [0f32; 4];
    for (dx, dy, weight) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
        let (sx, sy) = ((x0 + dx).clamp(0, w - 1), (y0 + dy).clamp(0, h - 1));
        let p = icon.pixels[(sy * w + sx) as usize];
        let a = (p >> 24) as f32 / 255.0;
        sum[0] += a * weight;
        for (k, shift) in [16, 8, 0].into_iter().enumerate() {
            sum[k + 1] += ((p >> shift) & 0xFF) as f32 * a * weight;
        }
    }
    if sum[0] <= 0.0 {
        return 0;
    }
    let channel = |k: usize| (sum[k] / sum[0]).round().clamp(0.0, 255.0) as u32;
    (((sum[0] * 255.0).round() as u32) << 24) | (channel(1) << 16) | (channel(2) << 8) | channel(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake theme tree in a scratch folder: two themes, several sizes,
    /// a symbolic variant, a scalable PNG.
    fn fake_tree() -> (PathBuf, Vec<PathBuf>) {
        let root = std::env::temp_dir().join(format!("bevel-icons-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let make = |rel: &str| {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, b"not really a png").unwrap();
            path
        };
        make("icons/hicolor/16x16/apps/myapp.png");
        make("icons/hicolor/32x32/apps/myapp.png");
        make("icons/hicolor/48x48/apps/myapp.png");
        make("icons/hicolor/scalable/apps/myapp.png");
        make("icons/hicolor/16x16/status/myapp-symbolic.png");
        make("icons/hicolor/symbolic/apps/only-symbolic.png");
        make("icons/fancy/24x24/apps/myapp.png");
        make("icons/fancy/16x16/apps/fancy-only.png");
        (root.clone(), vec![root.join("icons")])
    }

    #[test]
    fn lookup_picks_exact_then_larger_then_smaller() {
        let (root, bases) = fake_tree();
        let themes = vec!["hicolor".to_string(), "fancy".to_string()];
        let at = |size| lookup_in(&bases, &themes, "myapp", size).unwrap();
        assert!(at(16).ends_with("hicolor/16x16/apps/myapp.png"));
        assert!(at(32).ends_with("hicolor/32x32/apps/myapp.png"));
        // 24 has no hicolor file: smallest larger (32) beats scalable/smaller,
        // and hicolor as a whole beats the fancy theme's exact 24.
        assert!(at(24).ends_with("hicolor/32x32/apps/myapp.png"));
        assert!(at(64).ends_with("hicolor/scalable/apps/myapp.png"));
        // Extension on the name is stripped; missing names find nothing.
        assert!(lookup_in(&bases, &themes, "myapp.png", 16).is_some());
        assert!(lookup_in(&bases, &themes, "no-such-app", 16).is_none());
        // An icon only the later theme ships is still found there.
        assert!(lookup_in(&bases, &themes, "fancy-only", 16).unwrap().ends_with("fancy/16x16/apps/fancy-only.png"));
        // Symbolic-only is a last resort, not a miss.
        assert!(lookup_in(&bases, &themes, "only-symbolic", 16).is_some());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn size_folders_parse() {
        assert_eq!(parse_size_dir("16x16"), (Some(16), false));
        assert_eq!(parse_size_dir("16x16@2x"), (Some(32), false));
        assert_eq!(parse_size_dir("scalable"), (None, false));
        assert_eq!(parse_size_dir("symbolic"), (None, true));
    }

    #[test]
    fn fit_scales_both_ways() {
        let raw = Icon { width: 2, height: 2, pixels: vec![0xFFFF_0000, 0xFF00_FF00, 0xFF00_00FF, 0xFFFF_FFFF] };
        let down = fit(&raw, 1, true);
        assert_eq!((down.width, down.height), (1, 1));
        let up_nearest = fit(&raw, 4, false);
        assert_eq!(up_nearest.pixels[0], 0xFFFF_0000);
        assert_eq!(up_nearest.pixels[15], 0xFFFF_FFFF);
        let up_smooth = fit(&raw, 4, true);
        assert_eq!((up_smooth.width, up_smooth.height), (4, 4));
        // A wide picture is centred, not stretched: corners stay transparent.
        let wide = Icon { width: 4, height: 2, pixels: vec![0xFF11_2233; 8] };
        let fitted = fit(&wide, 4, false);
        assert_eq!(fitted.pixels[0] >> 24, 0);
        assert_eq!(fitted.pixels[2 * 4] >> 24, 0xFF);
    }
}

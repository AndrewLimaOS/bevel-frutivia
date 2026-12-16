# Bevel Frutivia on Linux (`platform/linux`)

The Linux side of **Bevel Frutivia**, the fork of
[Bevel95](https://github.com/madkmedia/Bevel95) by Andrew Lima. One
platform-independent core (`core/`, `bevel-core`) paints every look; each platform
only shows the pixels and feeds the bar its data:

- `platform/win/` — the generic **Windows** flavor: faithful to each era.
- `platform/linux/` — the generic **Linux** flavor: the same faithful looks
  (Windows 95 / 98 / 2000 / XP / Vista / 7) on a Linux desktop.
- The **Frutivia** flavor is different on purpose: Frutivia OS's own identity
  (glass orb, original icons, Ocean sounds, sound accessibility) as a theme/art
  pack over this same Linux platform layer, replacing the experimental win4wine
  installer in Frutivia OS. It is not in the prototype yet, and its art pack stays
  separate from the generic one, so the Frutivia ISO never carries Microsoft art.

This is prototype v0. It proves the core paints the bar outside Windows, headless
and in a real X11 window. It does not yet react to input or know about real
windows: the task buttons, tray icons and titles are demo data (`src/demo.rs`),
only the clock is real.

## Build and run

Needs Rust (stable) and, for the X11 window, libX11 at build and run time
(`libx11-dev` on Debian/Ubuntu). The only crates are `bevel-core` and `png`
(already in the workspace lockfile); the X11 window talks to libX11 directly.

```sh
# Paint every look offscreen, one PNG each (no display needed):
cargo run -p bevel-linux -- --png /tmp/bevel-linux --era all --width 1280 --scale 2

# One look, pixel-exact at 1x:
cargo run -p bevel-linux -- --png /tmp/bevel-linux --era win95 --width 1280 --scale 1

# The bar as an X11 dock window along the bottom of the screen:
cargo run -p bevel-linux -- --x11 --era win95 --scale 2

# Headless X11 (as in CI), with a screenshot read back from the root window:
xvfb-run -a -s "-screen 0 1280x720x24" \
  cargo run -p bevel-linux -- --x11 --era 7 --seconds 1 --screenshot /tmp/x11-win7.png
```

`--era` takes `win95`, `win98`, `win2000`, `xp`, `vista`, `7` or `all`
(Windows 3.1 has no taskbar). `--width` is the PNG's width; the bar is painted
at 1x by the core and enlarged by the whole-number `--scale` with nearest
pixels, exactly as the Windows flavor enlarges its 1x painting, so whole sizes
stay pixel-exact.

The whole workspace does not build on Linux: `platform/win`, `platform/winkit`
and `programs/*` are Windows-only by design (raw Win32 through `windows-sys`).
The Linux gate is:

```sh
cargo check -p bevel-linux -p bevel-core
cargo test -p bevel-core --lib
```

## How it works

The minimal API the Windows bar uses, and this prototype reuses unchanged:

- `bevel_core::theme::bar_theme(era, depth, style)` — the look's theme
  (metrics, colors, bar height, font face).
- `bevel_core::text::stored(face, px, bold)` — the era's letters, stored as
  pixels in the core, so no system font is ever asked for.
- `bevel_core::paint::Bar` — everything the bar shows (tasks, tray, clock,
  pinned programs), as plain data.
- `bevel_core::paint::paint_bar(&mut Framebuffer, theme, &fonts, &bar)` —
  paints the whole bar at 1x into `0xAARRGGBB` pixels and returns the layout
  for hit-testing. Classic, XP, Vista and 7 dispatch inside the core.
- `bevel_core::scale::upscale` — the whole-number enlargement.
- `bevel_core::art_file::install` — hands the core its shared art file
  (`bevel95.dat`, the large pictures XP/Vista/7 draw from) before painting.
  The prototype looks for `$BEVEL95_DAT`, then beside the exe, then the working
  folder; with no file it builds the same bytes in memory and says so. A
  shipped build must carry the `.dat` beside the program, like the Windows
  flavor, instead of embedding the pictures.

The X11 window (`src/x11.rs`) is the minimum that proves the painting reaches
the screen: a `_NET_WM_WINDOW_TYPE_DOCK` window the painted size, along the
bottom edge, `XPutImage` on map and on Expose, and an optional screenshot read
back with `XGetImage`. No input handling yet.

## Next steps

1. **A real panel**: reserve the strip (`_NET_WM_STRUT_PARTIAL` on X11;
   Wayland `wlr-layer-shell` for Plasma/wlroots, which is where Frutivia's
   Principal/Gaming editions live), multi-monitor, bar on any edge
   (`bevel_core::bar_place` already lays that out).
2. **Real data**: the window list and activation (X11 `_NET_CLIENT_LIST` /
   EWMH; Wayland foreign-toplevel), the tray (StatusNotifierItem over D-Bus,
   plus the legacy XEmbed tray on X11), network/battery/volume from the
   system, and the clock ticking once a minute.
3. **Input**: hit-testing from the `BarLayout` `paint_bar` already returns —
   Start button, task buttons, tray, clock — then the interactive Start menu
   (the core already paints it: `paint::paint_menu`, `seven_start`,
   `vista_start`, `xp_start`).
4. **The Frutivia flavor**: its own theme/art pack over this layer (orb,
   Glass/Liquid Glass, original skeuomorphic icons, Ocean sounds, the
   three shared languages, sound accessibility), packaged for Frutivia OS
   in place of win4wine; Wine/Winetricks stay for Windows apps and WinBoat
   stays optional for a real Windows VM.
5. **Fidelity work on the generic flavors**: Vista/7 Aero glass behind the
   bar (`Bar::seven_glass` needs a blurred backdrop from the compositor),
   native-DPI painting for the 7 style instead of enlargement, animations.

## License

GPL-3.0-or-later, like the rest of Bevel95's own code. The pictures in `art/`
are Microsoft's and are not covered by that license (see the root README);
nothing from the reference ISOs is copied into this repository.

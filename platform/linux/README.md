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

This is prototype v2: real data. The Start menu lists the system's real
programs (`.desktop` files, `src/apps.rs`) and choosing one launches it; the
Programs / All Programs entry opens a cascade with every program. The task
buttons are the window manager's real windows, read the EWMH way
(`_NET_CLIENT_LIST`, `_NET_WM_NAME`, `_NET_ACTIVE_WINDOW`, `_NET_WM_STATE`,
`_NET_WM_ICON`); clicking a task activates its window or iconifies it when
already active. The clock is the system's and ticks once a minute. What is
still demo data is the tray (network/power/volume pictures and names,
`src/demo.rs`): StatusNotifier over D-Bus is the next step, designed below.
Program pictures in the menu are the core's generic ones for now; each app's
`Icon=` name is parsed and carried, but icon-theme lookup plus PNG/SVG
decoding is its own step.

## Build and run

Needs Rust (stable) and, for the X11 window, libX11 at build and run time
(`libx11-dev` on Debian/Ubuntu). The only crates are `bevel-core` and `png`
(already in the workspace lockfile); the X11 window talks to libX11 directly.

```sh
# Paint every look offscreen, bar and open Start menu, one PNG each:
cargo run -p bevel-linux -- --png /tmp/bevel-linux --era all --width 1280 --scale 2

# One look, pixel-exact at 1x:
cargo run -p bevel-linux -- --png /tmp/bevel-linux --era win95 --width 1280 --scale 1

# The bar as an X11 dock window along the bottom of the screen:
cargo run -p bevel-linux -- --x11 --era win95 --scale 2

# Headless X11 (as in CI), with a screenshot read back from the root window:
xvfb-run -a -s "-screen 0 1280x720x24" \
  cargo run -p bevel-linux -- --x11 --era 7 --seconds 1 --screenshot /tmp/x11-win7.png

# The real-data proof: synthetic XTest clicks drive the real event path
# (open the menu, hover Programs to open the cascade, launch the test program
# from it, prove its window stands on the bar, minimize and re-activate it
# from its task button, reopen with Super, close with Esc), screenshotting
# each step. Xvfb has no window manager, so in selftest mode only the bar
# also plays a minimal EWMH window manager (client list, active window,
# iconify) and the launched program is this binary's own --test-window,
# reached through a real .desktop file the selftest writes to a scratch
# folder: the parsing, launching, reading and activation paths are the
# production ones.
xvfb-run -a -s "-screen 0 1280x720x24" \
  cargo run -p bevel-linux -- --selftest /tmp/bevel-linux --era win95 --scale 2
```

In the X11 window: click Start (or the orb) or press Super to open the era's
Start menu, which lists the real programs (the first ones pinned/often-used
on XP, the program column on Vista/7); hovering Programs / All Programs
opens the cascade with every program, and choosing a program launches it,
detached in its own session, with the pid logged. `Exec` field codes follow
the Desktop Entry specification (`%f`/`%F`/`%u`/`%U` expand to nothing from
the menu, `%i`/`%c`/`%k`/`%%` expand as specified); `Terminal=true` runs
inside `$TERMINAL` or the first terminal emulator found, and says so in the
log when there is none. Up/Down move the highlight, Right opens the cascade,
Left/Esc closes it first, Enter chooses, Esc/Super/Start again/a click
outside closes. Task buttons are the real windows: click activates, click
again while active iconifies. On the 7 style the pinned slots are the first
real programs and launch on click, until pinning is a setting. Tray, clock
and Show-desktop clicks are logged (the tray is still demo data). Hover glow is the XP/Vista/7 styles' own
(`Bar::pointer`); the classic looks do not light up under the pointer, as the
originals did not. Super is grabbed on the root window; a desktop that already
owns it refuses the grab (counted X error, no crash) and Start still opens by
click. `--selftest` loads libXtst at run time (dlopen), so the bar itself
never links it.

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

The X11 layer (`src/x11.rs`) is a `_NET_WM_WINDOW_TYPE_DOCK` bar window along
the bottom edge and an override-redirect `_NET_WM_WINDOW_TYPE_POPUP_MENU`
window for the Start menu, both `XPutImage`d from the core's painting. While
the menu is open the pointer and keyboard are grabbed, as real menus do, so
clicks outside and Esc reach it. Input routing that needs no X11 types — which
part of the bar a point is over, from the `BarLayout` `paint_bar` returns, and
how the menu highlight steps with the arrow keys — lives in `src/shell.rs`
with unit tests. The menus themselves are the core's own constructors, the
same ones the Windows flavor opens with (`start::menu`, `xp_start::menu_in`,
`seven_start::vista_menu`, `seven_start::menu`), laid out through
`start::layout_root` and painted by `paint::paint_menu`, with the cascade
placed by `start::place_cascade`; `src/startmenu.rs` feeds them the real
programs and maps every entry back to an action through the core's own
`item_at`/`entry_at`, so the mapping cannot drift from the painting.
`src/apps.rs` parses `.desktop` files by hand (XDG precedence, localized
names, `NoDisplay`/`Hidden`/`TryExec` honored) and launches with the spec's
field-code expansion; no crate was added. The window list is read from the
root's EWMH properties and refreshed on `PropertyNotify` plus a 500 ms poll
(title/state changes do not always touch the root); a window's own
`_NET_WM_ICON` is used when it offers one, else the core's generic picture.

## Next steps

1. **A real panel**: reserve the strip (`_NET_WM_STRUT_PARTIAL` on X11;
   Wayland `wlr-layer-shell` for Plasma/wlroots, which is where Frutivia's
   Principal/Gaming editions live), multi-monitor, bar on any edge
   (`bevel_core::bar_place` already lays that out).
2. **The tray, for real**: StatusNotifierItem/Watcher over D-Bus, designed
   but not built: own `org.kde.StatusNotifierWatcher` on the session bus,
   track `RegisterStatusNotifierItem`/`Unregister...`, read each item's
   `IconName`/`IconPixmap`, `Title`, `Status` and `ToolTip`, forward clicks
   as `Activate`/`SecondaryActivate`/`ContextMenu` with screen coordinates,
   and listen for `NewIcon`/`NewStatus`. It needs a D-Bus client: either a
   small hand-rolled wire-protocol subset (auth, hello, method calls,
   signals: a few hundred lines, no crate) or a light crate decision made
   with the same care as the rest. Plus the legacy XEmbed tray on X11,
   network/battery/volume from the system (NetworkManager/UPower/PipeWire
   are also D-Bus), and real program icons (icon-theme lookup + PNG decode;
   SVG needs a renderer or a cache of rendered sizes).
3. **Deeper input**: the other cascades (Documents, Settings, Find and the
   right-column fold-outs still log), right-click menus (the bar's own, a
   task's, the tray's), dragging task buttons, tooltips, the 7 style's
   search box and in-place All Programs list (the cascade popup stands in
   for it now), access keys, grouping several windows of one program into
   one task, and pinning as a real setting.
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

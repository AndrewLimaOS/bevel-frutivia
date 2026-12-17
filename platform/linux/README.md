# Bevel Frutivia on Linux (`platform/linux`)

The Linux side of **Bevel Frutivia**, the fork of
[Bevel95](https://github.com/madkmedia/Bevel95) by Andrew Lima. One
platform-independent core (`core/`, `bevel-core`) paints every look; each platform
only shows the pixels and feeds the bar its data:

- `platform/win/` — the generic **Windows** flavor: faithful to each era.
- `platform/linux/` — the generic **Linux** flavor: the same faithful looks
  (Windows 95 / 98 / 2000 / XP / Vista / 7) on a Linux desktop.
- The **Frutivia** flavor (`--flavor frutivia`) is different on purpose:
  Frutivia OS's own identity over this same Linux platform layer — aqua
  Glass/Liquid Glass bar, the saturated orb (orb D) as Start, a true
  two-column menu, original code-drawn icons, optional Ocean-soft sound —
  replacing the experimental win4wine installer in Frutivia OS. It never
  installs the generic art pack, and since lot 8 it also has its own
  build that does not even link it (below), so the Frutivia ISO never
  carries Microsoft art. See `docs/frutivia-integration.md`.

This is prototype v6: the Frutivia flavor over the resident panel with real
task buttons on both backends. On X11 it reserves its strip
with the EWMH strut (`_NET_WM_STRUT_PARTIAL` plus the legacy
`_NET_WM_STRUT`, dock type, all desktops, skip-taskbar/pager, sticky)
on the monitor `--monitor` names, so maximized windows stop above it;
on Wayland it is a `zwlr_layer_shell_v1` surface anchored to the
bottom edge with an exclusive zone, which is how a panel lives on
KWin (Plasma — Frutivia Basic/Gaming) and wlroots compositors.
`--backend auto` picks Wayland when `$WAYLAND_DISPLAY` is set and
falls back to the X11 panel (XWayland) when the compositor offers no
layer-shell — GNOME/Mutter today, and Cinnamon's experimental Wayland
session (Muffin) likewise — saying so in the log instead of crashing.
`--no-strut` floats the bar without reserving the strip on either
backend. Cinnamon's X11 session (Muffin) is a first-class home:
`packaging/cinnamon/` carries a control applet (start/stop, era,
scale, monitor) and an autostart entry; the applet only runs this
binary, which is the bar. Under it, real data, real tray, real
program icons: The Start
menu lists the system's real programs (`.desktop` files, `src/apps.rs`) with
each program's own icon from the icon theme (freedesktop lookup + PNG
decoding, `src/icons.rs`; the core's generic picture stands in when the
theme has no PNG, SVG-only icons included), and choosing one launches it;
the Programs / All Programs entry opens a cascade with every program. The
task buttons are the window manager's real windows, read the EWMH way
(`_NET_CLIENT_LIST`, `_NET_WM_NAME`, `_NET_ACTIVE_WINDOW`, `_NET_WM_STATE`,
`_NET_WM_ICON`); clicking a task activates its window or iconifies it when
already active. The clock is the system's and ticks once a minute. The tray
is the session's real StatusNotifier items over D-Bus (`src/tray.rs`, over a
hand-rolled D-Bus client, `src/dbus.rs` — no crate): the bar is a host, and
when no watcher owns `org.kde.StatusNotifierWatcher` it takes the watcher
role too. The demo tray (network/power/volume, `src/demo.rs`) stands only
when there is no session bus or no item, and the log says so.

## Build and run

Needs Rust (stable) and, for the X11 window, libX11 at build and run time
(`libx11-dev` on Debian/Ubuntu). The only crates are `bevel-core` and `png`
(already in the workspace lockfile); the X11 window talks to libX11 directly.

Two builds (lot 8). The default `generic` build carries every look and
the core's generic art (`bevel-art`, through the core's `generic-art`
feature). The Frutivia-only build carries only the Frutivia flavor and
links no bevel-art at all — no generic pictures, sounds or stored
letters inside the binary; the flavor's letters are its own, rasterized
from Noto Sans under the SIL OFL (`src/frutivia_letters/`,
`tools/make-frutivia-letters.py`). The two features refuse to stand
together, so the clean binary cannot be made by accident. This is the
build Frutivia OS ships:

```sh
cargo build --release -p bevel-linux --no-default-features --features frutivia-only
# generic eras are refused by it: --era win95 is an unknown era there
```

Measured 2026-12-16 (release, stripped, same machine): the generic
binary that stood in the Frutivia tree was 22,059,696 bytes with the
generic art embedded; the Frutivia-only binary is 1,368,936 bytes,
with no `bevel95.dat` and no generic asset names in its strings
(checked with `strings`). The generic build keeps working exactly as
before, art pack and all.

```sh
# Paint every generic look offscreen, bar and open Start menu, one PNG each:
cargo run -p bevel-linux -- --png /tmp/bevel-linux --era all --width 1280 --scale 2

# The Frutivia flavor offscreen (bar, two-column menu, cascade), English
# by default, Portuguese with --lang pt:
cargo run -p bevel-linux -- --png /tmp/bevel-linux --flavor frutivia --width 1280 --scale 2
cargo run -p bevel-linux -- --png /tmp/bevel-linux --era frutivia --lang pt --width 1280 --scale 2

# One look, pixel-exact at 1x:
cargo run -p bevel-linux -- --png /tmp/bevel-linux --era win95 --width 1280 --scale 1

# The bar as a resident panel (auto backend: Wayland layer-shell when
# $WAYLAND_DISPLAY is set, else the X11 strut panel; --x11/--wayland
# force one). --monitor takes an index, a name, or primary; --no-strut
# floats it without reserving the strip:
cargo run -p bevel-linux -- --backend auto --era win95 --scale auto
cargo run -p bevel-linux -- --x11 --era 7 --monitor DP-1
cargo run -p bevel-linux -- --wayland --era xp
# The Frutivia flavor as the resident panel (sound off unless --sound):
cargo run -p bevel-linux -- --backend auto --flavor frutivia --scale auto
cargo run -p bevel-linux -- --backend auto --flavor frutivia --lang pt --sound

# Headless X11 (as in CI), with a screenshot read back from the root window:
xvfb-run -a -s "-screen 0 1280x720x24" \
  cargo run -p bevel-linux -- --x11 --era 7 --seconds 1 --screenshot /tmp/x11-win7.png

# The real-data proof: synthetic XTest clicks drive the real event path
# (a fake StatusNotifier item registers, stands on the bar, takes a click
# and leaves when stopped; open the menu, hover Programs to open the
# cascade, launch the test program from it, prove its window stands on the
# bar, minimize and re-activate it from its task button, reopen with
# Super, close with Esc), screenshotting each step. Xvfb has no window
# manager, so in selftest mode only the bar also plays a minimal EWMH
# window manager (client list, active window, iconify) and the launched
# program is this binary's own --test-window, reached through a real
# .desktop file the selftest writes to a scratch folder: the parsing,
# launching, reading and activation paths are the production ones. The
# tray steps need a session bus; without one they are skipped and said so.
dbus-run-session -- xvfb-run -a -s "-screen 0 1280x720x24" \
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
real programs (with their real icons) and launch on click, until pinning is
a setting. Tray clicks go to the item (`Activate`, middle
`SecondaryActivate`, right `ContextMenu`, screen coordinates); Passive
items and overflow past eight hide behind the XP/7 arrow, which opens them
out. Show desktop asks the WM to show the desktop (`_NET_SHOWING_DESKTOP`
on X11; minimize-all via foreign-toplevel on Wayland). The fixed Start
entries act for real (`src/actions.rs`): Computer/Home/Documents and the
other places open the desktop's own file manager (Dolphin on KDE, Nemo on
Cinnamon, Nautilus on GNOME, `xdg-open` fallback) at the XDG folder,
Settings/Control Panel opens systemsettings / cinnamon-settings /
gnome-control-center, Sleep is `systemctl suspend`, and Restart/Shut
Down/Log Off ask first (kdialog/zenity/yad) before
`systemctl reboot`/`poweroff` — with no dialog tool they refuse rather
than act unconfirmed. `BEVEL_LINUX_DRY_RUN=1` prints commands instead of
running them. Super+Alt+B hides/shows the bar on X11 (the Frutivia menu
also carries a visible Hide bar entry); the `bevel-frutivia` launcher
script toggles the process on any desktop and manages autostart. Hover glow is the XP/Vista/7 styles' own
(`Bar::pointer`); the classic looks do not light up under the pointer, as the
originals did not. Super is grabbed on the root window; a desktop that already
owns it refuses the grab (counted X error, no crash) and Start still opens by
click. `--selftest` loads libXtst at run time (dlopen), so the bar itself
never links it.

`--era` takes `win95`, `win98`, `win2000`, `xp`, `vista`, `7`, `frutivia`
or `all` (the six generic looks; Windows 3.1 has no taskbar), and
`--flavor generic|frutivia` picks the flavor directly. The Frutivia
flavor speaks English first; `--lang pt` (or a Portuguese `$LANG`) is
complete Portuguese, and `--lang panromana|pangermanika|pansinika` are
wired with labels falling back to English until Athrio coins their words
(the signature "La vida nova es bona." shows in every language). Its
menu search box is decorative for now, and its optional Ocean click (`--sound`,
off by default, `--no-sound` always wins) is a short, quiet, synthesized
droplet played through `pw-play`/`paplay`/`aplay` when one exists —
sound accessibility is a requirement, so the bar is silent unless asked.
`packaging/frutivia/bevel-frutivia.desktop` launches it as "Bevel
Frutivia — Classic Desktop". `--scale` defaults to `auto`: 1x on ordinary
screens (1024x768 through 2560x1440), 2x only on 4K-class panels;
`--scale N` forces a whole number. On X11 the dock pins itself with
`WM_NORMAL_HINTS` (position/size, SouthWest gravity) and
`_NET_WM_STATE_ABOVE`, and re-anchors to the bottom edge if the WM moves
it (KWin beside the Plasma panel); the launcher additionally sets the
Plasma panel to autohide while the bar stands. `--width` is the PNG's width; the bar is painted
at 1x by the core and enlarged by the whole-number `--scale` with nearest
pixels, exactly as the Windows flavor enlarges its 1x painting, so whole sizes
stay pixel-exact.

The whole workspace does not build on Linux: `platform/win`, `platform/winkit`
and `programs/*` are Windows-only by design (raw Win32 through `windows-sys`).
The Linux gate is:

```sh
cargo check -p bevel-linux -p bevel-core
cargo check -p bevel-linux --no-default-features --features frutivia-only
cargo test -p bevel-core --lib
```

## Portable build, packages, and compatibility

A plain `cargo build --release` links against the build machine's glibc
(2.39 in the current build VM), and that binary does not even load on
Debian 12 (glibc 2.36) or Ubuntu 22.04 (2.35). The portable build links
with `zig cc -target x86_64-linux-gnu.2.31` instead — zig carries
versioned glibc stubs — plus a generated stub for libX11 (the only
direct link, `#[link(name = "X11")]` in `src/x11.rs`; libXtst/libXrandr
are dlopen and Wayland is hand-rolled wire, so nothing else links). The
script fails if the resulting symbol ceiling passes the target:

```sh
ZIG=/path/to/zig sh platform/linux/packaging/build-portable.sh
# -> target/portable/bevel-linux-<version>-x86_64-glibc2.31
sh platform/linux/packaging/package.sh
# -> target/portable/dist/: .deb, generic tarball (with install.sh), SHA256SUMS
```

Measured on the 0.2.0 portable binary: highest referenced symbol
`GLIBC_2.30` (target 2.31), `DT_NEEDED` only `libX11.so.6`, `libm.so.6`,
`libpthread.so.0`, `libc.so.6`, `libdl.so.2`; `--help` and `--png` run
in the build VM. `packaging/rpm/bevel-frutivia.spec` (Fedora/openSUSE)
and `packaging/arch/PKGBUILD` (Arch/AUR, `-bin`) repackage the same
tarball; neither `rpmbuild` nor `makepkg` exists in the build VM, so
both are syntax-checked only and must be built once on their distro
before anyone promises them. No release is published from these scripts
yet — they only produce files.

Compatibility is two separate questions: the **distro** (does the binary
load: glibc version + `libX11.so.6`) and the **desktop environment**
(how the bar resides). "Expected" below means the documented
requirement is met but the binary has not run on that distro yet;
nothing is promised beyond that.

| Distro | glibc | Portable build (needs ≥ 2.31) | Native build from this VM (needs 2.39) | Package |
|---|---|---|---|---|
| Debian 12 | 2.36 | expected | does not load | `.deb` |
| Debian 13 | 2.41 | expected | expected | `.deb` |
| Ubuntu 22.04 | 2.35 | expected | does not load | `.deb` |
| Ubuntu 24.04 | 2.39 | expected | expected | `.deb` |
| Linux Mint 21.x (Ubuntu 22.04 base) | 2.35 | expected | does not load | `.deb` |
| Linux Mint 22.x (Ubuntu 24.04 base) | 2.39 | expected | expected | `.deb` |
| Arch (rolling) | current | expected | expected | `PKGBUILD` (unbuilt) |
| Fedora (current) | current | expected | expected | `.spec` (unbuilt) |
| openSUSE Leap 15.5+ / Tumbleweed | ≥ 2.31 / current | expected | Leap: does not load; Tumbleweed: expected | `.spec` (unbuilt) |
| Frutivia OS (Debian 13 base) | 2.41 | expected; not yet proven inside the ISO | expected | `.deb` / ISO integration |

Not supported by this binary: glibc older than 2.31, musl distros
(Alpine), and non-x86_64 (no arm64/i386 portable build yet; the
Frutivia Legacy 32-bit edition still needs its own i386 build).

| Environment | Residence | Status |
|---|---|---|
| Plasma (KWin) Wayland | layer-shell, exclusive zone | expected — no KWin in the test environment yet |
| Plasma X11 | EWMH strut | expected |
| GNOME (Mutter) Wayland | no layer-shell: XWayland fallback, logged | fallback by design |
| GNOME X11 | EWMH strut | expected |
| Cinnamon (Muffin) X11 | EWMH strut + control applet | proven (Muffin strut proof, applet in `packaging/cinnamon/`) |
| Cinnamon Wayland (experimental) | no layer-shell: XWayland fallback, logged | fallback by design |
| Xfce (Xfwm4) X11 | EWMH strut | expected, untested |
| wlroots (sway) Wayland | layer-shell, exclusive zone | proven on sway; other wlroots compositors expected |
| Wayland with neither layer-shell nor XWayland | — | not supported |

## How it works

The minimal API the Windows bar uses, and this prototype reuses unchanged:

- `bevel_core::theme::bar_theme(era, depth, style)` — the look's theme
  (metrics, colors, bar height, font face).
- `bevel_core::text::stored(face, px, bold)` — a generic era's letters,
  stored as pixels in the core, so no system font is ever asked for. The
  Frutivia flavor draws with its own letters instead
  (`frutivia::letters`, Noto Sans rasterized under the OFL, lot 8), in
  both builds, so the flavor looks the same in each and the
  Frutivia-only binary carries no Windows-font glyphs.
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
its monitor's bottom edge (monitors from XRandR, loaded at run time;
the whole screen when there is no libXrandr to ask) and an
override-redirect `_NET_WM_WINDOW_TYPE_POPUP_MENU` window for the
Start menu, both `XPutImage`d from the core's painting. Residence is
set before mapping: all desktops, skip-taskbar/pager, sticky, and the
strut partial/legacy pair as CARDINALs (a window manager that checks
the property type — Muffin does — ignores an ATOM-typed strut, which
the Muffin proof caught). The strut arithmetic is `src/strut.rs`,
unit-tested for side-by-side and stacked monitors. The Wayland layer
(`src/wayland.rs`) speaks the wire protocol by hand over the
compositor socket, like `src/dbus.rs` speaks D-Bus: registry, shm
buffers painted from the core's framebuffer, seat pointer/keyboard
(objects created only as capabilities appear), outputs, and the
layer shell — bar anchored bottom/left/right with its height as
exclusive zone and no keyboard interactivity of its own (a panel that
takes keyboard focus on click deactivates the window its task button
just activated, which the sway proof caught), menu and cascade as
overlay surfaces with exclusive keyboard while open. The window list
is foreign-toplevel over the same socket: the wlr manager when
offered, else the ext list read-only, else none, logged; title, app
id, state and outputs accumulate pending and stand at each handle's
`done`, as the protocols ask, and the seat's pointer/keyboard objects
are released and recreated as capabilities come and go (a wl_pointer
whose device left never speaks again). No crate and no libwayland
link, so the binary runs the same with no Wayland libraries
installed. A click on another program does
not reach a layer surface, so the menu closes on keyboard-focus loss,
Esc, Super when the compositor passes it, or Start/the bar. While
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
The Frutivia flavor is `src/frutivia.rs`: its own painting (glass
gradient, saturated orb, two-column menu, cascade, original glyph icons)
into the same `Bar`/`MenuRender` shapes, so input routing, real data,
tray, strut and layer-shell are shared unchanged; a Frutivia run never
calls `art_file::install`, which the log states, and the
Frutivia-only build (lot 8) compiles the generic looks, menus and art
lookups out entirely — the core's `generic-art` feature is off, so
bevel-art is not linked and every art lookup in the core comes back
empty by construction. `src/apps.rs` parses `.desktop` files by hand (XDG precedence, localized
names, `NoDisplay`/`Hidden`/`TryExec` honored) and launches with the spec's
field-code expansion; no crate was added. The window list is read from the
root's EWMH properties and refreshed on `PropertyNotify` plus a 500 ms poll
(title/state changes do not always touch the root); a window's own
`_NET_WM_ICON` is used when it offers one, else the core's generic picture.
`src/icons.rs` resolves an `Icon=`/`IconName` through the icon-theme
folders (`$BEVEL_LINUX_ICON_THEME` and its `Inherits=` chain, then
`hicolor`, then any installed theme; closest size wins, symbolic last),
decodes the PNG and fits it (nearest for the classic looks, bilinear/area
for XP and later), cached by name and size. `src/dbus.rs` is a small
hand-rolled D-Bus wire client (auth, hello, calls, replies, signals,
properties; the types StatusNotifier uses) and `src/tray.rs` the
StatusNotifier host/watcher over it: registration both ways, property
reads, `NewIcon`/`NewStatus` refreshes, `NameOwnerChanged` removal,
attention blinking, and the fake item (`--fake-tray-item`, `--own-watcher`
to also play watcher) the selftest proves it against.

## Next steps

1. **Residence, deeper**: bar on any edge (`bevel_core::bar_place`
   already lays that out), one bar per monitor, following monitor
   hotplug and output changes live, fractional scale on Wayland, and
   proving the ext foreign-toplevel list against a compositor that
   offers it (the sway here offers only the wlr manager; no KWin was
   available in the test environment).
2. **The tray, deeper**: the legacy XEmbed tray on X11, the item's own
   D-Bus menu (`com.canonical.dbusmenu`) behind `ContextMenu`, tooltips on
   hover, network/battery/volume from the system (NetworkManager/UPower/
   PipeWire are also D-Bus) as system icons beside the items, asking the
   desktop which icon theme it uses instead of `$BEVEL_LINUX_ICON_THEME`,
   and SVG icons (a renderer, or a cache of rendered sizes).
3. **Deeper input**: the other cascades (Documents, Settings, Find and the
   right-column fold-outs still log), right-click menus (the bar's own, a
   task's, the tray's), dragging task buttons, tooltips, the 7 style's
   search box and in-place All Programs list (the cascade popup stands in
   for it now), access keys, grouping several windows of one program into
   one task, and pinning as a real setting.
4. **The Frutivia flavor, deeper**: it stands (v6: glass bar, orb,
   two-column menu, code-drawn icons, Ocean click, en/pt). Next are its
   own words in Panromana/Pangermanika/Pansinika as Athrio coins them,
   search that filters, places/Settings/power that act, pinning as a
   setting, a Selawik/system-font text path (today its own Noto Sans
   letters, lot 8), and packaging into Frutivia OS in place of win4wine
   (`docs/frutivia-integration.md`); Wine/Winetricks stay for Windows
   apps and WinBoat stays optional for a real Windows VM. The Legacy
   32-bit edition still needs its own i386 build of the Frutivia-only
   flavor.
5. **Fidelity work on the generic flavors**: Vista/7 Aero glass behind the
   bar (`Bar::seven_glass` needs a blurred backdrop from the compositor),
   native-DPI painting for the 7 style instead of enlargement, animations.

## License

GPL-3.0-or-later, like the rest of Bevel95's own code. The pictures in `art/`
are Microsoft's and are not covered by that license (see the root README);
nothing from the reference ISOs is copied into this repository. The
Frutivia flavor's letters (`src/frutivia_letters/`) are rasterized from
Noto Sans and stay under the SIL Open Font License 1.1, reproduced in
that folder.

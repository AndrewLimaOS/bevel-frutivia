# Bevel Frutivia on Cinnamon

The bar is the Rust binary (`bevel-linux`); this folder only wires it
into a Cinnamon session. Nothing here reimplements the bar in
JavaScript.

On Cinnamon's X11 session the window manager is Muffin, and the bar is
a resident EWMH panel there: `_NET_WM_WINDOW_TYPE_DOCK`, on all
desktops (`_NET_WM_DESKTOP` = all, sticky, skip-taskbar/pager), and
reserving its strip with `_NET_WM_STRUT_PARTIAL` (plus the legacy
`_NET_WM_STRUT`), so maximized windows stop above it. The tray is the
session's real StatusNotifier items; Cinnamon's own panel can stay or
go, as you like — two bars reserve two strips. Super opens the Start
menu unless Cinnamon already owns the key, in which case the grab is
refused, the log says so, and Start still opens by click.

Cinnamon also has an experimental Wayland session. As of Muffin 6.0,
its compositor does not offer `zwlr_layer_shell_v1`, so there is no
layer-shell residence to claim there: `--backend auto` (what the
applet and the autostart entry run) detects that, logs it, and falls
back to the X11 panel through XWayland, where the strut still
reserves the strip. If a future Muffin grows layer-shell, the same
command picks the Wayland panel up with no change here.

## Install (manual)

Build the binary and put it on `PATH` (or point the applet's
*bevel-linux command* setting at it):

```sh
cargo build --release -p bevel-linux
install -Dm755 target/release/bevel-linux ~/.local/bin/bevel-linux
```

The control applet (start/stop, era, scale, monitor):

```sh
cp -r bevel-frutivia@andrewlima ~/.local/share/cinnamon/applets/
```

Then add *Bevel Frutivia* from Cinnamon's Applets settings and click
its panel icon. Right-click → Configure picks the era; changing it
restarts a running bar.

Autostart with the session (instead of, or beside, the applet):

```sh
install -Dm644 autostart/bevel-frutivia.desktop \
    ~/.config/autostart/bevel-frutivia.desktop
```

Edit its `Exec=` line for another era, scale, or `--monitor`. It is
`OnlyShowIn=X-Cinnamon`, so other sessions ignore it.

## Honest state

The strut/dock/sticky behavior is proved against Muffin 6.0.1 itself
(headless Xvfb: a maximized window stops exactly above the bar, the
bar stands on all desktops). The applet and autostart files are
validated as far as they can be without a Cinnamon session (JSON,
JavaScript syntax, desktop-entry validation); loading the applet in
a real Cinnamon panel is the remaining proof.

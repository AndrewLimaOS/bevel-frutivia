# Greeter themes — the era logon screens on Linux, honestly

The sign-in screen on Linux belongs to the display manager. Bevel Frutivia
does not replace it and does not modify system files: what ships here are
**themes** for the greeters that take themes, which **you** copy into place
yourself (the commands below need `sudo` because the theme folders are the
system's — that is your decision on your machine, made once, and undoing it
is deleting the folder). Authentication stays where it always was: the
display manager talks to PAM; a theme only shows the user list and the
password field the greeter's API gives it. No password is stored, logged or
sent anywhere by these files. The full reasoning is in
`docs/logon-screens.md`.

All three dresses (XP, Vista, 7) are drawn with gradients and shapes only —
no Microsoft asset, no generic AI-made picture. An account with no picture
gets a neutral silhouette drawn by code.

## Status per greeter

| Greeter | Status | What is here |
|---|---|---|
| **SDDM** | **Supported, theme shipped — expected** (written against SDDM's documented QML theme API; not yet run under a real SDDM in this lot) | `sddm/bevel-frutivia/` — complete QML theme, era in `theme.conf` |
| **LightDM + webkit2 greeter** (`lightdm-webkit2-greeter`) | **Supported where that greeter is installed, theme shipped — expected** (documented JS API; not yet run under a real LightDM in this lot) | `lightdm/bevel-frutivia/index.html` — one file, era switcher on screen |
| LightDM + GTK greeter | **Not supported** — it takes GTK themes, not a logon layout, so no faithful era screen is possible there | — |
| **GDM** | **Not supported** — GDM has no user theme mechanism for the login screen; its shell theme is a system resource and replacing it modifies system files, which we do not do. Use SDDM or LightDM for the era dress; GDM keeps its own screen | — |

"Expected" means: the code follows the documented API and previews correctly,
but nobody has signed in through it on a real machine yet in this lot. The
first real run is a checklist item, not a claim.

## SDDM

```sh
# Look at it first, without installing (test mode asks no real password):
sddm-greeter --test-mode --theme platform/linux/packaging/greeter/sddm/bevel-frutivia
# (newer SDDM: sddm-greeter-qt6)

# Install it yourself:
sudo cp -r platform/linux/packaging/greeter/sddm/bevel-frutivia /usr/share/sddm/themes/
```

Then pick it: KDE System Settings → Login Screen (SDDM), or in
`/etc/sddm.conf.d/bevel-frutivia.conf`:

```ini
[Theme]
Current=bevel-frutivia
```

Choose the era in the installed copy's `theme.conf` (`era=xp`, `era=vista`
or `era=7`). To undo: pick another theme and delete
`/usr/share/sddm/themes/bevel-frutivia`.

## LightDM (webkit2 greeter)

Needs the `lightdm-webkit2-greeter` package (the GTK greeter cannot use
this). Preview by opening `lightdm/bevel-frutivia/index.html` in a browser —
sample users stand in and no password is asked or taken.

```sh
sudo cp -r platform/linux/packaging/greeter/lightdm/bevel-frutivia /usr/share/lightdm-webkit/themes/
```

Then in `/etc/lightdm/lightdm-webkit2-greeter.conf`:

```ini
[greeter]
webkit_theme = bevel-frutivia
```

and make sure LightDM uses that greeter (`greeter-session=
lightdm-webkit2-greeter` in `/etc/lightdm/lightdm.conf`). The era is the
`ERA` line at the top of `index.html`, or the small switcher at the top
right of the screen (dress only). To undo: point `webkit_theme` back and
delete the folder.

## Our own lock curtain in the running session (specified, queued)

The Windows host already shows our lock curtain when locking from the bar
(`docs/logon-screens.md`). The Linux equivalent is specified here and queued
for the front that owns `platform/linux/src/` — it is **not** wired in this
lot, because that code is another front's in parallel work, and half-wiring
a lock screen is worse than queueing it whole:

- A fullscreen overlay in the look's dress (the core's `logon` model paints
  it, as on Windows): clock, date, the current user and picture, "Locked",
  and the labelled buttons — **Unlock** (a click or any key lifts the
  curtain, asking nothing; it is a curtain, not a lock), **Switch User** and
  **Lock (system password)**, both handing over to the real thing:
  `loginctl lock-session` (the desktop's own locker + PAM asks the password),
  and for switching, the display manager's greeter via
  `dm-tool switch-to-greeter` where LightDM provides it, else
  `loginctl lock-session` and the locker's own switch-user.
- Wayland: a `zwlr_layer_shell_v1` surface on the overlay layer anchored to
  all edges with exclusive keyboard interactivity (the same protocol the
  panel already uses, `src/wayland.rs`); compositors without layer-shell
  (GNOME/Mutter) get no curtain and the menu entry calls
  `loginctl lock-session` directly — said in the log, as the panel's
  fallback is.
- X11: an override-redirect window covering the monitor, grabbing pointer
  and keyboard while it stands (and releasing both the moment it lifts, on
  every path out).
- It never collects a password: there is no password field in the curtain,
  in any look. Where a password must be asked, the system's locker asks it.
- `logon = windows`-style opt-out in the Linux settings, defaulting to our
  screens, as on Windows.

Until that lands, locking on Linux is the desktop's own locker — which is
the safe default anyway.

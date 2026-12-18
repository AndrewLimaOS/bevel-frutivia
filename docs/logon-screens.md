# Logon, welcome and lock screens — without touching the system

Bevel Frutivia's generic flavors (Windows and Linux) show each era's logon,
welcome and lock screens **without modifying a single system file and without
ever collecting a password**. This note says where those screens can honestly
stand, where they cannot, and what carries out the real authentication in each
case. The model and painting are the core's (`core/src/logon.rs`, tested
headless); the Windows host is `platform/win/src/logon.rs`; the Linux greeter
themes are `platform/linux/packaging/greeter/`.

## The hard boundary

Replacing the real sign-in screen is not a theme. On Windows it takes a
**credential provider** — a COM DLL registered under
`HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Authentication\Credential
Providers`, loaded by LogonUI on the secure desktop. Registering one modifies
the system, needs administrator rights, and puts our code in the path of every
password typed on the machine. On Linux the equivalent is replacing the
display manager's greeter binary or its PAM stack. Both are outside Bevel
Frutivia's rule for the generic flavors ("everything is drawn over the host, or
is our own program; settings that must change go through documented APIs or
open the host's own settings pages" — `docs/windows-parity.md`), so **neither
is done, in any look, behind any setting**. Ctrl+Alt+Del (the secure attention
sequence) likewise belongs to the system and is never intercepted; the Windows
2000 prompt we draw says so and hands over.

What remains is still most of what a person sees:

| Moment | Our screen | Who asks the password |
|---|---|---|
| After the system's logon | the look's **welcome** screen, briefly (click/key/timer dismisses) | the system already did, before us |
| After the system unlock | the same welcome screen | the system already did |
| Lock (Windows) — Vista's lock button, the power menu's entry, the curtain's own button | **the system's real lock** (`LockWorkStation`, as Win+L) | the system, on its own screen |
| Lock screen (era style) — its own power-menu shortcut | our **lock curtain** in the look's dress (Unlock in the classic, Vista and 7 looks; Switch User, power and "Lock (Windows)" beside it) | nobody — a click or key lifts it, and no screen mentions a password at all (2026-12-17: the password is the system's own; the era screen is a separate shortcut and never replaces the system's lock) |
| Switch User from our menu | the look's **user list** (real accounts, real pictures) | choosing another account hands over to the system's sign-in, which asks and switches |
| Log Off from our menu | the look's **logging-off** screen, then the real logoff | — |
| The real sign-in itself | **not ours** | the system (Windows LogonUI / the display manager + PAM) |
| Linux display-manager greeter | **themes** the user installs for SDDM/LightDM (below) | the display manager + PAM, as always |

The lock curtain is a curtain, not a lock: it hides the desktop and wears the
era's dress, and anyone at the keyboard can lift it. Its screens show the
user, their picture and the branding, with Unlock (Vista/7 and the classic
dialog), Switch User, power and the system's own "Lock (Windows)" button —
and no mention of a password anywhere (Athrio, 2026-12-17). The two locks
are clearly separate paths: the system's real lock (Win+L /
`LockWorkStation` on Windows, `loginctl lock-session` on Linux) always
exists as itself, and the era's lock screen is another shortcut beside it,
never its replacement.

## Windows host (`platform/win/src/logon.rs`)

- One layered, topmost window of our own over the bar's monitor, painted by
  the core at 1× and enlarged by the size in force, as the Alt-Tab box is.
  It takes the focus while it stands (it is a screen, not a tooltip) and gives
  it back when it goes. No other program's window is touched, no hook is
  added, no system file or registry value is written.
- **Users** are the real local accounts: `NetUserEnum` (level 1,
  `FILTER_NORMAL_ACCOUNT`, disabled accounts left out, the current account
  first), the current name from `GetUserNameW`. **Pictures** are the account
  pictures Windows itself names (`HKLM\...\AccountPicture\Users\<SID>`, read
  only, the same source the XP/7 Start menus use; another account's SID by
  `LookupAccountNameW`). An account with no picture gets the neutral
  silhouette drawn by code — never a stock Microsoft picture.
- **Welcome after logon**: at bar start, `WTSQuerySessionInformation`
  (`WTSLogonTime`) says when the session signed in; the welcome screen shows
  only if that was moments ago, so a manual bar restart does not replay it.
  **After unlock** (`WM_WTSSESSION_CHANGE` / `WTS_SESSION_UNLOCK`, already
  registered for the idle tick) it shows again, briefly.
- **Menu wiring**: Vista's lock button and power menu, 7's lock button and
  power-menu Lock/Switch User, and XP's Log Off → Switch User all open our
  screens first (the shut-down/log-off confirmations are unchanged; Log Off
  shows the logging-off screen and then calls `ExitWindowsEx` as before).
  `logon = windows` in settings.txt turns all of it off and every entry goes
  straight to Windows' own screens, as before this lot.
- **Sounds, background, branding, frame and account pictures** come from
  the user's own era asset pack where it has them (`logon/welcome`,
  `logon/lock`, `logon/logoff`, `logon/background`, `logon/branding`,
  `logon/logo`, `logon/picture-frame`, `logon/user-picture-*`),
  hash-verified by the loader before use (`era_assets`); absent, silence
  and the code-drawn backdrop measured below. Lot 11 (2026-12-17) put
  every logon resource the media carries into the extractor: XP's
  logonui.exe UIFILE and bitmaps (logo, glow, dividers, picture frames,
  power/undock/go/info buttons) and its 24 account pictures plus guest;
  Vista/7's authui.dll UIFILE and picture frames, basebrd branding,
  ProgramData account pictures (Vista usertile2-12, 7 usertile10-44,
  user/guest), Vista's background as imageres.dll IMAGE 5031 and 7's as
  oobe/background.bmp; 98's logon sound and dialog icon. A person's own
  picture pack joins the same pack with the extractor's
  `--user-pictures <folder-or-zip>` (repeatable, lot 12): copied byte
  for byte and pinned in the manifest, never committed. Era names land
  on the era's own slots — `usertileN` on `logon/user-picture-tile-N`,
  "Soccer Ball" on XP's `logon/user-picture-kick`, `user`/`guest` on
  the default/guest picture, `Edited/` copies winning over plain ones;
  everything else becomes `logon/user-picture-custom-<name>`. XP's own
  set from the ISO is the complete 24 + guest (airplane, astronaut,
  beach, butterfly, car, cat, chess, dirt-bike, dog, drip, duck,
  fish, frog, guitar, horses, kick, lift-off, palm-tree, pink-flower,
  red-flower, skater, snowflake, soccer, guest). `--only logon/`
  extracts just these. Vista's background is a progressive JPEG;
  the core decoder reads progressive since lot 12, so the real
  background stands instead of the drawn aurora.
- Ease of Access opens Windows' own settings page (`ms-settings:easeofaccess`);
  Shut down opens our shut-down dialog, never a one-click power-off.

Proof pending on real Windows: welcome timing at a real logon and unlock,
focus return after the curtain, the user list and pictures on a multi-account
PC, Switch User's handover, pack background/sound with hash check, and the
screen at sizes above 1 and on a second monitor (the curtain stands on the
bar's monitor only, like the Alt-Tab box — a documented shortcut).

## Linux generic (`platform/linux/packaging/greeter/`)

On Linux the sign-in screen belongs to the display manager, and the honest
equivalent of a theme is a theme: files the user copies into the greeter's
theme folder themselves (we never write to `/usr`). Status per greeter, in
full in that folder's README:

- **SDDM — supported, theme shipped.** A complete QML theme in the XP, Vista
  and 7 dresses (selectable in the theme), drawn with code-drawn gradients and
  shapes only. SDDM itself talks to PAM; the theme only shows the password
  field SDDM gives it. *Expected* (written against SDDM's documented theme
  API; not yet run under a real SDDM in this lot).
- **LightDM (webkit2 greeter) — supported where that greeter is installed,
  theme shipped** as HTML/CSS/JS using the greeter's documented JS API; PAM
  stays LightDM's. *Expected*, same caveat. The GTK greeter takes GTK themes,
  not a logon layout, so no faithful screen is possible there — *not
  supported*, said plainly.
- **GDM — not supported.** GDM has no user theme mechanism for the login
  screen (its shell theme is a system resource; replacing it modifies system
  files, which we do not do). The README says so and points at SDDM/LightDM.
- **Our own lock curtain** for the running session is specified there too
  (layer-shell overlay on Wayland, override-redirect on X11, clock and user,
  click/key lifts it, real lock via `loginctl lock-session`); it needs a
  small addition to `bevel-linux` itself, which is another front's file in
  this lot, so it is documented and queued rather than half-wired here.

## The screens by era

- **95** — teal desktop, logon dialog, user list, OK/Cancel (Cancel enters,
  as 95's did). No password field is drawn in any look (lot 12): Windows
  itself asks, so our screens do not even paint the box.
- **98** — the same in 98's dress, gradient title.
- **2000** — blue desktop, "Log On to Windows" dialog, and the
  "Press Ctrl+Alt+Del to log on" prompt handing over to the system.
- **XP** — blue Welcome: dark bands, "welcome" left, user tiles right of the
  divider, red "Turn off computer" bottom left.
- **Vista** — dark aurora glass: centred picture in a glass frame, name,
  Switch User / Ease of Access / power bottom right.
- **7** — brighter blue glass with light rays, same layout.

Sizes and colours are provisional (proportions from published screenshots, in
one table in the core) until measured on the reference PCs/VMs, as the
Alt-Tab box's are. Render them with
`cargo run -p bevel-core --example logon_png -- /tmp/logon`.

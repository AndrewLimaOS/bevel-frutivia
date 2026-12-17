# Bevel Frutivia in Frutivia OS — integration note

How the Frutivia flavor of this bar (`--flavor frutivia`, `src/frutivia.rs`)
takes the place of the experimental win4wine installer in Frutivia OS.
This note is the plan; the ISO tree is not touched by it.

## What goes out, what comes in, what stays

- **Out:** the win4wine setup entry (`frutivia-win4wine-setup` and its
  `.desktop`). It ran the real XP/7 `explorer.exe` over a patched Wine,
  needed the user's own Windows ISO, ~40 GB and ~90 minutes of building.
  The classic desktop it promised is now native, light and needs no ISO.
- **In:** `bevel-linux --flavor frutivia` as "Bevel Frutivia — Classic
  Desktop" (`packaging/frutivia/bevel-frutivia.desktop`): aqua glass bar,
  the saturated orb as Start, a true two-column menu (real programs,
  places, Settings, About, power entries that only log for now), the real
  tray, real task buttons, English first with Portuguese complete and
  Panromana/Pangermanika/Pansinika wired for when their words are coined.
  Optional Ocean-soft sound (`--sound`, off by default, `--no-sound`
  always wins) follows the sound-accessibility requirement: short, low,
  gentle, never a surprise.
- **Stays:** Wine + Winetricks for Windows applications, and WinBoat
  optional for a real Windows in a VM. The flavor replaces the classic
  *shell*, not application compatibility and not a real Windows.

## Why the ISO stays clean

The generic flavors paint from the generic art pack (`bevel95.dat`,
Microsoft pictures, not GPL). The Frutivia flavor never installs that
pack: every picture — orb, glass, folder, tray trio — is drawn by code in
`src/frutivia.rs`, and program/window icons are the system's own theme
icons. Since lot 8 the ISO ships the Frutivia-only build
(`cargo build --release -p bevel-linux --no-default-features
--features frutivia-only`): the core's `generic-art` feature is off,
bevel-art is not linked, the generic looks and menus are compiled out,
and the flavor's letters are its own (Noto Sans rasterized under the
SIL OFL, `src/frutivia_letters/`), not the core's stored letters made
from Windows fonts. Measured 2026-12-16: 1,368,936 bytes stripped,
against 22,059,696 for the generic binary that stood in the tree
before, and no generic asset names in its strings. The generic pack
stays a separate download for the generic Windows/Linux flavors. A
Selawik/system-font path is a later step and is recorded as such in the
crate README.

## Per edition

- **Basic / Gaming (KDE Plasma 6, Wayland):** layer-shell panel with
  exclusive zone; foreign-toplevel task buttons where the compositor
  offers them. Offered as an optional classic-desktop session component,
  not a Plasma replacement.
- **Legacy (IceWM, X11):** the same binary as an EWMH strut dock; the
  lightest home, and the one closest to the classic look.
- **Pro:** the same flavor; nothing about the bar is gated by edition.

## Packaging (the ISO tree does this since lot 8)

1. Build `bevel-linux` Frutivia-only (release, `-p bevel-linux
   --no-default-features --features frutivia-only`) and install the binary
   plus `packaging/frutivia/bevel-frutivia.desktop`; the orb icon ships as
   `bevel-frutivia` in the icon theme (original art, from the fork's logo
   family).
2. Remove the win4wine setup entry and its documentation mentions;
   point the Windows-compatibility page at Wine/Winetricks + WinBoat +
   Bevel Frutivia for the classic desktop.
3. First-login/welcome offers the classic desktop as a toggle, off by
   default on Basic/Gaming, matching the "each feature on/off" rule.
4. Sound stays off until the person turns it on in Settings; the Ocean
   click is the only interface sound this flavor makes today.

## Honest limits today

Search in the menu is decorative (typing to filter is a later step);
places/Settings/About/power entries log instead of acting; pinned
programs are the first real programs until pinning is a setting; the
shared languages' labels fall back to English until Athrio coins them.

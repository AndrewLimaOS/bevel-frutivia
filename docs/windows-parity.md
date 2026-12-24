# Windows parity — what each era has, what is missing

Bevel Frutivia's generic Windows flavor aims at the attributes of the
Windows it imitates — shell, window behavior, Control Panel, Internet
Explorer, games and accessories — **without modifying a single system
file**, the original Bevel95 proposal. Everything is drawn over the
host Windows, or is our own program; settings that must change go
through documented APIs or open the host's own settings pages.

Status key: **done** = exists and works · **partial** = exists with
named gaps · **missing** = not built yet. Effort: S = days, M = 1–3
weeks, L = month+ / high risk. Audited 2026-12-16 against the code.

> Structural fact that conditions everything: only three eras are real
> in the core (`Era::{Win95, Win98, Win2000}`). XP, Vista and 7 are bar
> styles (`BarStyle::{Xp, Vista, Seven}`) over the 2000 look, so most
> own programs still draw a 95/98/2000 window under them. Vista's bar
> is Basic; 7 has switchable Aero; the Aero window frame for own
> programs is measured and drawn in the core (`core/src/aero_frame.rs`,
> lot 5) and composed by the window host since lot 6 (see below).
> Fidelity of the
> generic flavors also still depends on the generic art pack, which is
> not GPL — recreating that art is the hidden cost of XP/Vista/7.

## Shell

| Feature | 3.1 | 95 | 98 | 2000 | XP | Vista | 7 |
|---|---|---|---|---|---|---|---|
| Taskbar | — (by design) | done | done | done | done (Luna) | done (Basic) | done (Basic+Aero) |
| Start menu | Program Manager | done | done | done | done, 2 columns | done, 2 columns | done, 2 columns |
| Own desktop | done | done | done | done | done | done | done |
| Tray (third-party icons) | — | done | done | done | done | done | done + overflow |
| Quick Launch / pinned | — | partial | done | done | done | done | pinned |
| Start search | — | — | — | — | — | partial | done |
| Show desktop | — | partial | done | done | done | done | done + Peek |
| Aero Peek / previews | — | — | — | — | — | missing | done (Aero) |
| Jump Lists | — | — | — | — | — | missing | done (Aero) |
| Gadgets / Sidebar | — | — | — | — | — | done | done (loose) |
| Classic Alt-Tab / Flip 3D | Task List | done | done | done | done | done (no Flip 3D) | done (no Flip 3D) |

Known limits: bar only on the bottom edge of the primary monitor;
no calendar flyout on Vista/7; the 7 overflow rule is our own, not
read from the host.

## Window behavior of applications

Only Bevel95's own windows wear the era's frame today (classic
95/98/2000, Luna under XP, the Vista/7 Aero frame composed by the
window host since lot 6, Aero/Basic glass on 7 property sheets).
Third-party windows are never touched: no subclassing, no injected
hooks, no overlay frame. That is deliberate — an overlay frame or a
global hook would be fragile (mixed DPI, UWP captions, fullscreen),
would trip antivirus, and would break the no-system-modification
rule. Third-party apps keep the host Windows frame next to our bar;
this is documented, not hidden.

Reachable without injection, in order: classic Alt-Tab (95–XP) and
Flip 3D (Vista/7) over the existing keyboard hook and DWM thumbnails
(M / M–L); own desktop for Vista/7 reusing the classic desktop code
(M); Sidebar with own gadgets — clock, calendar, CPU/RAM (M). Snap
imitation and third-party frames: not planned (L, fragile).

## Control Panel

Historically there was no own Control Panel window: "Control Panel"
opened the host's. Own faithful applets existed for Add/Remove
Programs (95/98/2000), Display Properties (95/98/2000, XP Desktop
tab), Date/Time (95–2000) and Taskbar Properties; the 7 search
already routed 38 applets to the host's real pages
(`control /name Microsoft.*`, `ms-settings:`).

**This lot (2026-12-16)** adds the missing home for all of it:
`programs/control-panel` with the catalog and window in
`core/src/control_panel.rs` — classic icon grid, XP categories,
Vista/7 list — every applet of every era either opening our own
screen where one exists or the host's **Lot 4 (2026-12-16)** paints the next four faithfully:
`core/src/applet_screens.rs` — Mouse (Buttons, Pointer Options,
Wheel), Keyboard (Speed), Sounds (scheme) and Accessibility
Options / Ease of Access (StickyKeys, FilterKeys, ToggleKeys,
SoundSentry, High Contrast, MouseKeys) — each in its era's dress
and title, applying only per-user values under `HKCU\Control
Panel\...` through a pure, testable write plan, written by the
host only after a confirmation naming every change, with
SystemParametersInfo telling Windows where it listens.
Accessibility flags keep their other bits. What a screen cannot
apply honestly (pointer schemes, hardware, sound devices and
event sounds, Magnifier/Narrator) stays a "Windows settings..."
link to today's real page. Remaining applet screens: System and
Fonts (read-only first), Add/Remove under XP/7 over `appwiz`. User Accounts,
Printers and friends stay as links to the host, like BitLocker and
elevation already are: passwords never pass through this program.

**Lot 9 (2026-12-17)** gives the Panel each era's own face, after
Athrio judged the Vista and 7 renders too alike: 3.1's Program
Manager-style double-ruled icon window (no status bar), 95's plain
Explorer grid, 98/2000 with the web-view pane describing the
selected applet, XP's categories over the blue pane in both views
with the Classic/Category switch in the pane, Vista's Control
Panel Home (tasks pane, Classic View link, search box, breadcrumb
address bar, deeper blue band, no status bar) and 7's home
(search, breadcrumb, "View by: Category / Large icons / Small
icons", details pane). Vista and 7 open on the category home —
not the all-items list — name their categories as they named them
("Appearance and Personalization", 7's "System and Security" and
"User Accounts and Family Safety" against Vista's "Security" and
"User Accounts"), list a few sub-links under each category, and
the search box filters the whole catalogue live; the breadcrumb
walks back home. The applet screens keep their era dress and
titles under the era frame (Luna/Aero composed by the host).
Renders for judging: `core/examples/control_panel_png.rs`.
Still not a running-Windows proof: composition, search focus and
the View-by cycle are core-tested only.

## Internet Explorer

WebView2 (the host's real engine) inside our own frame: IE 4.01 in
the 98 look, IE 5.01 in the 2000 look, the 98 one provisionally
under 95 (the real 95 had IE 3) and now also listed under XP.
Address bar with search, Back/Forward/Stop/Refresh/Home, classic
scroll bars, IE5-style error pages, own start page.

**This lot** adds what the first pass left out: Favorites (folders,
add/organize model, working default links), History (grouped by
day, searchable) and the Links band list — all in our own data
files, logic in `core/src/web/{favorites,history}.rs`, testable
headless. **Lot 4 (2026-12-16)** adds the version each look wears
(`core/src/web/version.rs`: IE 6 under XP with its own menus and
status parts over the Luna frame, IE 7 under Vista and IE 8 under
7), IE 7/8's tab strip and Aero glass frame drawn by code
(`core/src/web/tabs.rs`: Ctrl+T/W/Tab, close boxes, new-tab
button, favorites star; one engine view serves the window, a tab
remembering its address and going there again when brought to the
front — a view per tab is the remaining step), Organize Favorites'
window (`organize.rs`: create folder, rename, delete, move) and
the History window (`history_window.rs`: day headings, search,
open, delete, clear after asking), and the dropdown lists beside
Back/Forward and below the address box (`nav_stack.rs`, in memory
for the window's life). Still missing: IE 3 (95, M), IE 6's
toolbar pictures of its own (it wears the 2000 sheet under Luna
for now), Find/Print/Save via engine commands (S/M each),
Explorer Bars (History is a window, not a bar yet), fullscreen.
IE 6-8 metrics and glass colours are PROVISIONAL until measured
against the media / a real Windows.

## Games

Done and complete in the classic eras: Minesweeper (levels, custom,
best times), Solitaire/Klondike (draw 1/3, scoring, Vegas, victory
cascade), Hearts (three AIs, passing, shoot the moon). Presence:
XP now lists Hearts too; Vista/7 list Minesweeper and Solitaire
again (**this lot**, windows still in an earlier look, provisional).

Recreated since: FreeCell, Mahjong Titans and 3D Pinball (lots
1-2), Spider Solitaire, Chess Titans and Purble Place (lot 7,
below), and InkBall (Vista only). The games lot of 2026-12-19
closed the measured Vista/7 gaps in the core: InkBall playable
(ink strokes, coloured balls/holes, timer, five difficulties);
Minesweeper Vista/7 (18px checker tiles, Advanced, custom Height
9-24 / Width 9-30 / Mines 10-668 at 94%, Minesweeper/Flower
Garden styles, Silver and Blue/Green boards, double right-click
question marks); Chess Titans levels 1-10 (presets 2/5/8), local
human opponent, Resign, per-level statistics, piece/board sets;
Mahjong Titans six named 144-tile layouts at 45x60 with a Choose
Layout screen, three tile sets, five backgrounds, animals matching
among themselves; Purble Place Beginner/Intermediate/Advanced,
Pairs 5x5/6x6/8x8 with Sneak Peek, Shop 3/4/5 features and
colours, measured rank names, Main Menu F3; Pinball named
missions in sequence, Lt Commander in the rank ladder,
multipliers 2/3/5/10x, multiball with jackpot and ball-save;
card games Vista/7 shared appearance (Classic/Hearts/Seasons/
Large Print decks, five backgrounds with Classic Felt #0f913b
default, Change Appearance F7, Statistics F4, Options F5, Hint H
except Hearts) on Solitaire/FreeCell/Spider/Hearts, Spider
Beginner/Intermediate/Advanced vs XP Easy/Medium/Difficult,
Hearts West/North/East. All art drawn by code from the ISO
measurements; a user's local pack may supply real art later.
The REA study of 2026-12-19 (Athrio's authorization; notes in the
prep folder) added measured scoring, now in: Solitaire's deltas
already matched (waste +5, foundation +10, turn +5, back -15,
recycle -100/-20 after 3 passes, Vegas -52/+5/-5, -2 per 10 s,
win bonus (20000/seconds)*35 integer-first); Spider 500 start,
-1 a move, +100 a sequence, floor 0; Hearts 1/13, moon shooter 0
others +26, game at 100 lowest wins (already so); Mahjong match
base 2 + blocking tiles with combo x1/2/4/8/16, tile pitch 40x56
(half-steps 20/28), measured tiles per layer for all six layouts
(Turtle 87/36/16/4/1 etc., row shapes ours); Purble Cakes
+10/-10, +50/-50, +100/-100 with 5/5/6 cakes and 3/3/2 lost,
Pairs match 10, Shop starts at 100 with guess caps Intermediate 7
/ Advanced 13 (Beginner unlimited in the data; colour 10 / feature
5 is our reading of diverging names); InkBall board counts per
difficulty (138/48 ... 45/17, 411+140), a bonus board every fifth
level, drain table 200/400/800/1600 (colour order ours, mapping
unconfirmed); Pinball mission accept 10k/20k/30k and complete
500k..5M by mission in the original's order, jackpot from 20k
growing with points marked to a 5M cap, bonus pool from 10k,
field multiplier levels 1/1/2/3/5/10, score rollover at 1e9.
Chess depth per level was not found; the level-to-depth/noise/
blunder ladder stays our own mapping, named as such in the code.
Still named gaps: the card games' scalable 800x496 canvas and
measured layouts are constants in `core/src/card_games.rs`, not
yet the windows' geometry (windows keep their classic fixed
sizes, backgrounds/decks/menus applied); InkBall Custom difficulty
and the original level set; Chess 3D view, opening book and clock;
Mahjong exact tile multiset/art; Pinball faithful table art,
hyperspace/wormholes, demo mode, 1-4 players; save-game in the
Vista/7 card games. Internet Games depended on dead Microsoft
servers; local-AI versions only if ever (M each, low priority).

## Accessories

Done: Paint (98, XP edition; saves BMP only), Notepad (95/98/2000/
XP), Calculator (Standard + Scientific, per-era engines), Outlook
Express look over a play mailbox (no real mail), Help viewers
(WinHelp + HTML Help for our own books), Explorer/folders (95–XP,
the most mature program; Recycle Bin of our own).

Missing, in value order: Character Map (S), Sticky Notes (7, S/M),
Snipping Tool (Vista/7, M), Photo Viewer (Vista/7, M), Sound
Recorder (M), Magnifier (M), On-Screen Keyboard (M), WordPad
(M basic / L faithful), Media Player with classic skin (M/L),
classic Command Prompt embedding a real console (L). Registry
Editor only ever read-only. Disk Cleanup real-but-careful (M);
Defragmenter at most an honest visualization. Movie Maker last;
DVD Maker skipped.

## Screen savers

None existed. **This lot** recreates the classics in the core
(`core/src/screensaver.rs`, deterministic animation painted into the
framebuffer, own code, no Microsoft assets): Starfield and Flying
Windows (95), 3D Maze (95/98), Mystify (95→7), Beziers (98/2000),
Pipes (95→XP), 3D Text (2000/XP), Ribbons and Bubbles (Vista/7),
Aurora (Vista), Photos slideshow. The Windows host (fullscreen own
window, preview and per-saver settings in Display / Screen Saver,
password and return-to-logon only through Windows' own mechanisms)
is the next step; registering as the user's screen saver is
optional, off by default and documented — system `.scr` files are
never replaced.

## The win7games pack

win7games.com bundles the Windows 7 games — Solitaire, Spider
Solitaire, Minesweeper, FreeCell, Hearts, Chess Titans, Mahjong
Titans, Purble Place, Internet Spades/Checkers/Backgammon — plus
Classic Paint. We never download or embed those Microsoft binaries
or assets. Instead: (a) recreate the games natively in the core in
the 7 style with testable logic and own/recreated art — FreeCell's
engine lands in this lot, Spider/Chess/Mahjong/Purble and the 7
skins of Solitaire/Minesweeper/Hearts are queued by impact, Internet
games become local games against AI since the original servers are
dead; (b) optionally detect a win7games install the user already
made and offer launching those executables from the menu, installing
nothing for them (`core/src/win7games.rs` catalog + detection);
(c) Classic Paint is covered by our recreated classic Paint.

## The rest of win7games.com

The same site (studied 2026-12-16; sections #calc, #wordpad,
#notepad, #sticky, #taskmgr, #msconfig, #aurora, #mspaint) offers
eight non-game downloads, all genuine Microsoft files installed
beside the system: Classic Calculator (pre-UWP), WordPad (removed
from Windows 11), Old Classic Notepad (Windows 10 22H2), Classic
Sticky Notes (pre-Universal), Classic Task Manager in Windows 10
and Windows 7 styles (the 7 one with classic MSConfig), Classic
MSConfig with its Startup tab, the Vista Aurora screen saver, and
Classic Paint (Windows 10 build 14393). No gadgets, themes or
wallpapers there. It is a good map of what users go looking for;
the rule is the same — never download or embed those binaries,
recreate natively or detect a user's own install.

Where we stand: Calculator Standard+Scientific exists, Programmer
mode and unit conversion land in this lot
(`core/src/programmer_calc.rs`); classic Notepad exists (95–XP);
Sticky Notes, Task Manager (7 and 10 styles, reading real
processes through Windows APIs in the host) and MSConfig (Startup
tab writing only the user's own startup entries, with confirmation)
land as core models in this lot (`core/src/sticky_notes.rs`,
`core/src/task_manager.rs`, `core/src/msconfig.rs`); WordPad lands
as an RTF document model (`core/src/wordpad.rs`); Aurora is in the
screen savers above; Classic Paint is our recreated Paint. Windows
for these models are the next step.

## This lot (2026-12-16)

1. Control Panel window + full applet catalog per era
   (`core/src/control_panel.rs`, `programs/control-panel`).
2. IE Favorites + History + Links with working default links
   (`core/src/web/favorites.rs`, `core/src/web/history.rs`).
3. FreeCell rules engine, numbered deals, supermove, undo
   (`core/src/freecell.rs`).
4. Later styles list what their Windows shipped: Hearts and IE/OE
   under XP; Minesweeper, Solitaire, Calculator, Notepad, Paint
   under Vista/7 (`core/src/programs.rs::later_place`).
5. Screen savers recreated in the core (`core/src/screensaver.rs`).
6. win7games catalog + detection of a user's own install
   (`core/src/win7games.rs`); native recreation queued above.
7. Classic-apps models: Sticky Notes, Task Manager (7/10),
   MSConfig, WordPad RTF, Calculator Programmer + unit conversion.
8. 3D Pinball Space Cadet recreated: physics engine (gravity,
   collisions, flippers, plunger, bumpers, tilt, missions state
   machine) and a minimal playable table (`core/src/pinball.rs`);
   full table art, ramps and sound are the fidelity steps after.

Lot 2 (2026-12-16) gave those engines their windows: playable
FreeCell, Mahjong Titans and 3D Pinball hosts; a screen-saver host
(/s fullscreen, /p preview, /c settings, Display page listing per
era, opt-in user registration off by default, never replacing a
system .scr); Sticky Notes persisting, Task Manager (7/10 styles)
reading real processes with confirmed End Task, MSConfig reading
and writing only the current user's Startup with explicit
confirmation, WordPad opening/saving real RTF/txt. Menu places per
era in `core/src/programs.rs`; package lists carry the new exes.
Cross-check unlocked: mingw-w64 extracted under /tmp plus a
cfg(windows) fix in winkit's quiet.rs lets every Win32 crate
`cargo check --target x86_64-pc-windows-gnu` from Linux (GNU, not
MSVC; recipe in the lot-2 report). Core tests: 1625 passed.

Proof is core tests on Linux plus cross-checks where the toolchain
allows; the Win32 hosts still need a real Windows run — open each
new exe, play with mouse/keyboard, check persistence in
%LOCALAPPDATA%, screen saver /s /p /c and opt-in registration
restore, Task Manager End Task on a disposable process, MSConfig
startup write/undo in regedit. Lot 3 (2026-12-16) adds classic Alt-Tab per era (MRU model and
switcher in `core/src/alt_tab.rs`, hook taking only Alt+Tab and the
box keys, `alt_tab = classic|windows` in settings, DWM thumbnails
on Vista/7 with icon fallback; Win+Tab Flip 3D deliberately not
recreated — a flat cascade would be a different thing with its
name, so Win+Tab stays the host's), the Vista/7 own desktop
(era icon sets, snap grid, translucent selection, context menus,
real Desktop items and Recycle Bin state, shell places opening for
real, Personalize opening our Control Panel), and Sidebar/gadgets
(clock, calendar, CPU/RAM meter, photo slideshow, notes; Vista
docked column, 7 loose gadgets, persisted). Core tests: 1662
passed; Windows GNU cross-check of the bar clean. Proof pending on
real Windows: Alt-Tab hook/overlay/thumbnails and activation,
desktop focus/Win+D/menus/snap, gadgets drag/topmost, pack
wallpaper/sound with hash check.

## User asset pack (decision 2026-12-16)

Everything possible without touching system files, including
sounds and wallpapers, from the user's own ISOs — never generic
AI-made art, and never Microsoft assets committed to this public
repo or baked into a public Frutivia ISO. The repo carries the
extractor (`tools/dev/extract-era-assets.py`), manifests and
expected hashes; the user builds a local pack
(`<data>/assets/<era>/manifest.txt` plus files) from media they
supply. ISOs are read-only and intact: SHA-256 verified before
and after extraction against the recorded hashes; extracted
assets are byte-for-byte identical (no recompression,
transcoding, resizing or resampling; decompressing a cabinet/SZDD
container to its original bytes is the only transform), the
manifest pins each file's SHA-256 and the source ISO's, loading
verifies the hash before use, and any format conversion for
playback/display happens only in memory at runtime. Recreated art
is drawn by code from measurements, never AI-generated imagery;
the Frutivia flavor keeps its own identity. Extractor proven
locally on the XP and 98 SE ISOs (list + MSZIP pipeline); XP/98
cabinet members need expand.exe/cabextract. The Vista SP2 x64 and
Windows 7 SP1 x64 ISOs went missing from the work folder on
2026-12-16 and were recovered the same night with SHA-256
identical to the recorded hashes; lot 5 measured them (below).

Release rule (2026-12-16): public GitHub release and Internet
Archive item only when Bevel Frutivia is complete; branch pushes
continue meanwhile. This file is the checklist of what remains:
IE 3, IE 6's own toolbar pictures, a web view per tab, Explorer
Bars, Find/Print/Save, applet screens System/Fonts and Add/Remove
under XP/7, Character Map, Internet games vs local AI, Flip 3D
decision, Vista/7 pack
completion (reader exactness, icons), real-Windows proof of
every host.

Amplification after lot 3 (2026-12-16): the extractor now reads
the real containers — LZX in pure Python (XP, 98), MSZIP/stored/
SZDD/plain inside, Quantum (95) and KWAJ (3.1) via a detected
external tool with an honest message when absent — and was proven
on the XP ISO (75 files) and 98 SE ISO (52 files) extracted to a
scratch pack: ISO SHA-256 identical before/after and matching the
recorded hash, every file hash-verified against the manifest, no
asset committed. Pack wallpaper/navigation sound/cursors load
where wired (hash verified, conversion in memory only); Luna
geometry verified against the XP media's luna.msstyles and pinned
by tests, classic geometry likewise; Vista/7 frames stayed classic
until their ISOs returned (lot 5, below). Login screens per era (`core/src/logon.rs`,
`docs/logon-screens.md`): own welcome/lock curtain on Windows
after the real logon/unlock, system lock for real password,
never collecting a password; Linux greeter themes for SDDM and
LightDM-webkit2 (expected, not yet run under a real greeter),
GDM unsupported by design. Portable Linux build: zig cc targeting
glibc 2.31, proven ceiling GLIBC_2.30, .deb and tarball generated
and inspected, .rpm/PKGBUILD syntax-only; distro/environment
matrix in platform/linux/README.md. Core tests: 1675 passed;
Windows GNU cross-check clean. Still no release/tag/Archive
until complete, per the rule above.

Lot 4 (2026-12-16): IE 6 skin (menus, status parts, Luna frame),
IE 7/8 tabs and Aero frame drawn by code, Organize Favorites and
History windows, Back/Forward and address dropdown lists, and the
Mouse, Keyboard, Sounds and Accessibility applet screens applying
per-user HKCU values only after confirmation (sections above).
Proof pending on real Windows: tab strip and Aero frame over the
engine view, Organize/History windows and their saves, the
dropdown lists, applet screens reading and writing the person's
values with the confirmation, and IE 6-8 metrics against the real
browsers. Still no release/tag/Archive until complete.

Lot 5 (2026-12-16): Vista/7 skins measured from the recovered ISOs.
The extractor now reads Vista/7 itself in pure Python -- the UDF
tree, `sources/install.wim` in place through its UDF extents, the
last (Ultimate) image's metadata dentries and the WIM's LZX
(32 KiB segments, own block header and Huffman trees a segment,
E8 translation undone a segment) -- no wimlib/7z needed. Every
extracted file must match the SHA-1 the WIM records for its
resource; one that does not is skipped and reported, never
written. The Vista/7 pack lists are the dentries' own paths
(41 names an era: default wallpaper, 27 sounds, 13 Aero cursors);
the old UNVERIFIED list was wrong about the logon/logoff file
names and listed Maximize/Question/Asterisk sounds neither era
ships. Proof extractions to a scratch pack, deleted after, ISO
SHA-256 identical before/after and matching the recorded hash:
Windows 7 29 of 41 files verified, Vista 28 of 41 (its img24
wallpaper among the unverified). The reader is exact on most
resources, not all (sampled large resources: 16/20 on the 7 ISO,
9/20 on Vista), so Vista/7 icons are not listed yet --
shell32.dll's resource is among the unverified -- and completing
the reader is named remaining work. No Microsoft asset committed.

Measured in both ISOs' `aero.msstyles` (PE resources; the files
themselves decoded without matching their WIM SHA-1, so only
resource dimensions were taken, no pixel copied): the Window
Basic caption picture 66x58 (two states of 29 rows; Vista IMAGE
813, 7 IMAGE 934), frame sides 8 wide (Vista 820/821, 7 941/942),
bottom 5x6 tiled (Vista 819, 7 940), caption glyphs 13 square in
eight states (Vista 816, 7 937), the DWM atlas STREAM 850 (Vista)
and 971 (7, 1357x780). With the frame thickness and Windows 7's
close button measured earlier on the contributor's VM (border 8,
top 30, close 49x21 at 6 from the right), `core/src/aero_frame.rs`
now draws the Vista and 7 Aero frame for own programs by code:
simulated glass gradient, edge lines, icon, title on its white
glow, minimize/maximize/restore/close with hot and held states,
hit-testing, geometry pinned by tests. PROVISIONAL: Vista's
caption buttons (28/28/45x19) and 7's minimize/maximize widths
(29x21) -- the theme VARIANT resource's ATLASRECT table was
located but not decoded, and no running Vista/7 desktop measured
them in this lot. The window host (`bevel_winkit::kit`) does not
compose the frame yet: its Luna composition displaces the classic
picture only down, and the Aero frame is 5 pixels wider a side,
so the kit needs a horizontal displacement too; until then
Vista/7 own windows keep the classic frame in the host. Proof
pending on real Windows, as for every host. Still no
release/tag/Archive until complete.

Lot 6 (2026-12-16): the Aero frame composed in the window host.
`bevel_winkit::kit`'s composition is generalized from Luna's
vertical displacement to (sideways, down, below) by era frame:
classic (0, 0, 0), Luna (0, taller, 0), Aero (5, 8, 5) fixed,
(4, 7, 4) sizable, (0, 11, 0) maximized -- the classic picture
displaced so its contents land inside the Aero client, the glass
frame, icon, title and minimize/maximize/restore/close (and a
dialog's "?", and a fixed window's disabled Maximize) drawn over
its edges by `aero_frame::compose`, caption presses handed to the
form at its classic caption (dragging, double-click
maximize/restore, the icon's menu, the buttons), resize hit-testing
on the 8-pixel Aero border, maximized/restored displacement
following WM_SIZE without moving the window Windows placed. Wired
where the look asks for it: own programs under the Vista/7 bar
styles (`platform/winkit/src/look.rs`, glass from the person's
window colour made opaque), the bar's own windows and questions,
and Setup over a Vista/7 copy. A form that paints its own era
frame (the 7 property sheets) records no classic frame and is not
composed over. Still provisional: Vista's caption buttons and 7's
minimize/maximize widths (lot 5); the glass is opaque simulated
colour (no capture of what is behind the window, so no Aero
transparency), the composed corners are square (no round-corner
region), the menu bar under the Aero caption is the classic one
displaced, and program contents still draw in the 2000 look's
colours under the frame. Proof pending on real Windows: the whole
composition (painting, caption hit-testing, drag, resize,
maximize/restore, fractional scales, drop-down lists past the
frame), as for every host. Still no release/tag/Archive until
complete.

Also lot 6, on the Linux side (Athrio, 2026-12-16): the menus show
the person's own name from the system -- the real name from
`/etc/passwd`'s GECOS field whole, else the account name, else
`$USER`, else an honest "User" (root shows root; `$BEVEL_LINUX_USER`
overrides for demos/tests) -- in the Frutivia flavor's menu and
the XP/Vista/7 menus alike (`platform/linux/src/demo.rs`,
`resolve_user_name`, unit-tested with injected inputs). Credits
and About keep Andrew Lima as the author.


Lot 7 (2026-12-16): Spider Solitaire, Chess Titans and Purble
Place recreated, each a testable core model plus window and thin
Win32 host in the FreeCell/Mahjong pattern, menu places per era
(Spider XP/Vista/7 Games; Chess and Purble Vista/7 Games; no
classic era lists them), exe icons drawn by code, package lists
carrying spider.exe/chess.exe/purble.exe. No Microsoft binary or
asset; art drawn by code, sounds synthesized soft.

Spider (`core/src/spider.rs`): 1/2/4 suits over two decks, the
classic deal (6,6,6,6,5x6, tops up, 50-card stock in five deals
of ten, no deal onto an empty column), any suit stacks down but
only a same-suit descending run moves together, empty columns
take anything, completed K-to-A same-suit runs leave automatically
(eight win), undo across moves/deals/removals, ranked hints,
classic scoring (500, -1 a move, +100 a run), statistics per
difficulty persisted. Drag and click-click, double-click to the
obvious destination, right-click peek.

Chess Titans (`core/src/chess.rs`): full legal move generation
(castling through check refused, en passant incl. its pin,
four promotions), check/mate/stalemate, threefold repetition,
fifty-move and insufficient-material draws, SAN history, FEN in
and out, perft pinned (20/400/8902). The engine is negamax
alpha-beta with material and piece-square tables, MVV-LVA
ordering, mate scored by distance; Easy/Medium/Hard are depths
1/2/4, Easy with seeded noise and occasional random moves.
Pieces are own 24x24 masks drawn by code (the stored fonts have
no chess glyphs), click-click with legal destinations shown,
promotion picker, flip board, play as either colour, undo takes
back the round, captured trays and material balance. No
quiescence search and no repetition scoring inside the tree yet;
draws are declared at the limit rather than claimed.

Purble Place (`core/src/purble.rs`): all three mini-games.
Comfy Cakes (build the ordered cake across shape/batter/frosting/
filling/decoration, per-layer feedback, timed rounds, levels
adding attributes), Purble Shop (deduce the hidden Purble's
features from the count of matches only, limited guesses per
level), Purble Pairs (memory pairs of own-drawn Purbles and
cakes, three board sizes, tries/time/score). Statistics per game
and level persisted; abandoning mid-game records no loss, by
design for a children's game.

Core tests: 1742 passed (base 1694; 48 new across the three
games), `cargo check -p bevel-linux -p bevel-core` clean. No
mingw on this machine, so no Windows GNU cross-check of the new
hosts this lot; nothing ran on real Windows -- the three hosts,
their persistence files (spider.txt/chess.txt/purble.txt) and the
chess engine's Hard thinking time are proof pending there, as
for every host. Still no release/tag/Archive until complete.

Lot 8 (2026-12-16): Frutivia-only build without generic art. The
core's bevel-art dependency is now optional behind the `generic-art`
feature (default on, so every generic flavor and program builds as
before); with it off, bevel-art is not linked and every art lookup in
the core comes back empty by construction (`core/src/art.rs` keeps the
same types and lookup surface). bevel-linux gains the matching pair:
default `generic`, and `--no-default-features --features
frutivia-only`, which compiles the generic looks, menus and art-pack
install out; the two features refuse to stand together. The Frutivia
flavor also stopped drawing with the core's stored letters (made from
Windows fonts, kept in bevel-art): its letters are its own now,
rasterized from Noto Sans under the SIL OFL
(`platform/linux/src/frutivia_letters/`, generator in
`platform/linux/tools/`), in both builds, so the flavor looks the
same in each. The person's own name in the menu (lot 6) is preserved.

Measured 2026-12-16, release stripped on the same machine: the
generic binary that stood in the Frutivia tree was 22,059,696 bytes
with the generic art embedded; the Frutivia-only binary is 1,368,936
bytes, with no bevel95.dat and no generic asset names in its strings
(`strings` checked) and no symbols after strip. Headless PNG proof:
bar, two-column menu (user's name, Portuguese) and cascade render as
before, with the flavor's own letters. The Frutivia tree now builds
and ships this binary (`scripts/build-bevel-frutivia.sh`, NOTICE and
windows-compat updated); no ISO was generated or published.

Still pending, unchanged: the Legacy 32-bit i386 build of the
Frutivia-only flavor (no i686 target here), a Selawik/system-font
text path, and proof on real Windows for every host. Still no
release/tag/Archive until complete.

Lot 10 (2026-12-17): the era icons themselves, after Athrio's order
that no Windows era wear a generic icon anywhere, "from the clock
and Wi-Fi button of every era to the Windows 7 games interface".
The WIM reader is exact now: three fixes measured against the
WIM's own SHA-1 (the E8 translation size is a fixed 12,000,000, an
uncompressed LZX block discards the rest of its 16-bit word, and a
stored chunk takes no E8 undo), so Vista/7 program files verify
and their icon groups extract. The extractor also stitches a
cabinet member continued into the next cabinet (98's
WIN98_25 -> WIN98_26) and reads 16-bit NE resources (98's
sysdm/netcpl/modem applets), and cuts one frame from a
bitmap-strip resource (batmeter.dll's tray battery).

Icon mapping was measured, not guessed: contact sheets of every
icon group in each carrier, cross-checked against the media's own
INF/registry DefaultIcon values. XP: each applet's own .cpl group,
categories shell32 268-277, tray stobject/netshell (pack 121
names, proof extraction 121/121, ISO hash intact). 98: applets in
WIN98_25.CAB, tray systray.exe (80 names, 80/80); no network tray
picture exists on that medium, so none is listed. Vista/7:
applets, desktop/menu, tray (pnidui Wi-Fi bars white on 7, green
on Vista, wired/limited/disconnected; SndVolSSO volume waves;
batmeter battery frames; 7's Action Center flag) and the games'
own exe icons (Vista 134 names, 7 152; proof extractions 134/134 and 152/152, ISO hashes intact). Category icons on Vista/7
are visual candidates -- their table is hardcoded in shell32, not
in the registry -- and are named as such. 95 stays blocked on a
Quantum tool (none on this machine); 3.1/2000 have no icon pack.

With the era pack present, no surface of that era draws the
code-drawn generic icon: Control Panel grid/categories/small
icons/details/title, tray network/volume/power, Games Explorer
tiles/details/title. The pack loader is shared
(`platform/winkit/src/era_pack.rs`, manifest SHA-256 verified
before decoding, conversion in memory only); without a pack the
code-drawn pictures stand as the documented no-pack mode, never
called faithful. XP's Panel home follows the owner's reference
("Pick a category", ten categories, Switch/See Also pane), 7's
sub-links are green, 95's grid and 98's web view stand as lot 9
drew them.

The tray clock: Vista/7 a single click opens the analog
clock + month calendar flyout (`core/src/clock_flyout.rs`, host
window above the bar, "Change date and time settings..." to
Date/Time Properties); classic eras and XP keep the double-click
to Date/Time Properties. Games Explorer is a program now
(`programs/games-explorer`, listed in Vista/7's Games folder):
Aero frame composed by the host, breadcrumb/search, categories,
grid with pack icons, details pane, double-click launches the
detected classic install or the recreated sibling. No box art
exists in the media (gameux holds none), so tiles wear the
games' own icons.

Still not 100%, named: 95 icons (Quantum tool), Vista/7 category
icons unconfirmed, the hidden-icons arrow (no icon group found;
theme glyph), desktop/Start-menu/Alt-Tab/IE/gadgets/login pack
override beyond what lots 3-6 wired (wallpaper, sounds, cursors,
Alt-Tab default, gadget art, login background), IE 6 toolbar
pictures, and real-Windows proof of every host. No Microsoft
asset committed; proof renders with the owner's pack live outside
the repo. Still no release/tag/Archive until complete.

Lot 11 (2026-12-17): the logon screens recreated faithfully per era,
after Athrio's references and his order that every logon resource of
every era come from the ISO. Measured, not remembered: XP's
logonui.exe UIFILE (field rgb(90,126,220), top panel rgb(0,48,156)
80rp, bottom gradient rgb(57,52,173) to rgb(0,48,156), right panel
384rp, account row 80rp, picture frame 58rp over the 48x48 picture,
password edit 163rp, logo 137x86) drives the Welcome screen: logo and
"To begin, click your user name" left of the divider in ChooseUser,
the italic "welcome" only after sign-in, framed account pictures with
name and detail ("4 programs running"), square red Turn off computer,
the two-line hint. Vista: aurora green-to-teal backdrop, glass strip
along the bottom, centred picture in authui's frame, inert password
field with blue arrow, branding centred on the strip, Ease of Access
bottom left, red power bottom right. 7: blue backdrop with thin light
lines and the green branch, name in capitals under the picture, power
button with its options arrow. The field never takes typing; the
caption says Windows itself asks. Classic dialogs keep their dress,
98's with its pack icon.

The extractor now reads named PE resources (UIFILE, IMAGE) and whole
bitmap resources, and carries every logon resource the media holds,
byte for byte with manifest hashes: XP 41 names (logonui UIFILE,
logo/logo-alt, glow, dividers, picture frames, default picture,
power/undock/go/info buttons, welcome/lock/logoff sounds, 24 account
pictures + guest), Vista 21 (authui UIFILE, picture frames 190/238,
basebrd branding, background as imageres IMAGE 5031, user/guest and
usertile2-12, sounds), 7 45 (same furniture, background
oobe/background.bmp 1024x768, usertile10-44), 98 2 (logon sound,
dialog icon). Proof extractions `--only logon/` to a scratch pack,
deleted after: XP 41/41, 98 2/2, Vista 21/21, 7 45/45, every ISO
SHA-256 identical before/after and matching the recorded hash. A
person's own picture pack joins with `--user-pictures <folder>`
(copied byte for byte as `logon/user-picture-custom-<name>`, pinned
in the manifest); Athrio's HD pack .7z has no 7z tool on this machine,
so it was not opened here -- he extracts it and points the folder.
With the pack present the screens wear the era's own background,
branding/logo, frame and account pictures (host and render example
load them hash-verified); without it, the measured code-drawn
backdrop stands as the documented no-pack mode. SDDM/LightDM themes
updated to the same measured colours. Named limits: 3.1 had no logon
screen; 95's Quantum cabinets still need an external tool; no 2000
medium in the owner's set; Vista's background JPEG is progressive
and the core decoder is baseline-only, so that one picture falls
back to the measured aurora until the decoder learns progressive;
nothing ran on real Windows or under a
real greeter. Still no release/tag/Archive until complete.

Lot 12 (2026-12-17): the whole logon from the ISOs, no password field
on the Windows screens, account pictures per era. Athrio: "não precisa
pôr o campo de senha nas versões Windows" — the drawn inert field and
its blue arrow are gone from every Windows look (classic dialogs and
Vista/7 glass alike; `Hit::Field` and `Layout::field` removed, the
classic titles no longer say Password). Windows itself asks; our
screens do not even paint the box. On Linux the SDDM/LightDM themes
keep the greeter's real, functional field (PAM asks through it) —
nothing fake is drawn over it. The core JPEG decoder learned
progressive (SOF2: spectral selection, successive approximation,
EOBRUN, refinement corrections), so Vista's real logon background
(imageres IMAGE 5031, Adobe progressive 1280x1024) now decodes and
stands on the screen from the pack instead of the measured aurora;
pinned by a generated progressive test picture and checked against
libjpeg on the owner's background (identical channel sum). The
extractor's `--user-pictures` now takes folders or .zip packs,
repeatable, byte for byte: era names land on the era's own slots
(usertileN -> tile-N, "Soccer Ball" -> XP's user-picture-kick,
user/guest -> default/guest), Edited/ copies win, the rest becomes
user-picture-custom-<name>. Athrio's packs (MSN/Windows Live
Messenger + Other Stock Photos for XP, Windows Vista usertile2-12 +
Longhorn, Windows 7 usertile10-44 + Edited) join that way and are
never committed. XP's own 24 account pictures + guest from his ISO
(airplane, astronaut, beach, butterfly, car, cat, chess, dirt-bike,
dog, drip, duck, fish, frog, guitar, horses, kick, lift-off,
palm-tree, pink-flower, red-flower, skater, snowflake, soccer,
guest) are the complete XP set wired to logon/menu, kick first in
the render. Backgrounds: XP's is logonui's own furniture (no single
background file on the medium), Vista's and 7's are real pack
pictures; 98 carries sound + dialog icon only; 95 Quantum and the
missing 2000 medium remain named limits. Nothing ran on real
Windows or under a real greeter. Still no release/tag/Archive
until complete.

Lot 12 continued (2026-12-17, Athrio's same-day additions): the ISO
request, desktop/window consistency audit, OpenGlass-style glass,
and Vista/7 themes.

ISO request ("Faça um pedido ao usuário para que ele coloque as
ISOs"): core model and painting (`iso_request`), one row per era
(3.1/95/98/XP/Vista/7; 2000 has no pack yet), explanation that the
faithful artwork comes from the person's own ISO, read-only,
nothing sent, reduced mode named plainly. Linux generic wires it
as `bevel-linux --setup-isos` (zenity/kdialog picker or typed
path, embedded extractor, packs under the data folder's assets/,
answer remembered; first bar run without a pack prints the
request). The Frutivia flavor never asks. The Windows host window
for the same model is named remaining work, not claimed.

Consistency audit (desktop and windows faithful to each other with
the pack placed): with the era pack present, one visual language
now stands across bar/menu (era icons and dress), desktop
(wallpaper and icons from the pack), windows (Luna/Aero frames,
glass below), Control Panel and Games Explorer (pack icons, lot
10), tray/clock (pack icons, lot 10), Alt+Tab (pack default icon),
gadgets (pack artwork), logon (pack furniture and pictures, lots
11-12) and Personalize themes (below). Still generic with a pack,
named: IE6 toolbar pictures, Vista/7 Control Panel category
grouping (visual candidates), the hidden-icons arrow glyph,
caption buttons' provisional sizes, 95 icons (Quantum), 3.1/2000
packs, and pack override on some menu/desktop icon slots beyond
what lots 3-10 wired.

Glass ("efeito de vidro estilo OpenGlass, sem modificar arquivos
do sistema"): OpenGlass itself hooks the compositor — not used.
Our own equivalent for our own Vista/7 windows (`glass` +
`aero_frame::compose_glass`): the backdrop blurred with the
measured DWM kernel, DWM colourisation formula and balances, the
window-shifted reflection, caption glow; controls in settings.txt
(glass, glass_blur 0-4, glass_reflection 0-200%, glass_color,
glass_intensity, glass_glow 0-3). Honest reach: our own windows
only; a third-party window cannot be re-glassed without injection,
which this program does not do. The Windows host still has to
supply the backdrop (capture or DWM blur-behind for our own
window) — named remaining, not claimed; renders prove the core
engine over a busy backdrop.

Themes ("temas do Windows 7 e Vista a nosso cargo"; the MediaFire
link was reference only — nothing downloaded or embedded): from
the owner's ISOs through the local pack. Windows 7 media carries
aero, architecture, characters, landscapes, nature, scenes (six
wallpapers each, img1-img30, plus Windows/img0) and Ease of Access
basic, classic, hc1, hc2, hcblack, hcwhite; Vista carries aero
and Windows Classic with img1-img36. Regional (MCT) themes exist
only in the component store on this media, not installed — named,
not extracted as if installed. The extractor now carries the
.theme files and every slideshow wallpaper byte for byte
(`themes/…`, `wallpaper/<folder>-imgN`); `personalize` reads a
.theme file into its changes (wallpaper slideshow, window colour,
sound/cursor schemes, screen saver), paints the Personalize
window, and the apply plan touches only this program's surfaces
and, with confirmation, the person's HKCU — never a system file.
Host application of a chosen theme is named remaining work.

1:1 transformation checklist (lot 12, Athrio 2026-12-17 19:07): four
reference videos of complete Windows 11 -> other-era transformations
without WindowBlinds, studied in the browser by sampling playback
(nothing downloaded): XP without WindowBlinds (Open-Shell two-column
XP menu, Luna bar with green Start, XP icons/sounds, Winaero
Tweaker, 3RVX volume, WMP9-Redux, imageres DLL replacement in
SysWOW64; Explorer still gives away Windows 11, logon not shown);
near-1:1 Windows 7 (Aero11 theme, OpenGlass for Aero Glass, 7 bar
and Start menu, Windhawk mods, classic programs, Explorer 7, IE,
tray, sounds, flyouts, gadgets, icons, cursors, classic logon and
Task Manager; network flyout imperfect); Vista on Windows 11 25H2
(Aero11, Open-Shell Vista menu, black bar with orb, Sidebar/
gadgets, classic WMP, Chess/FreeCell/Hearts, Explorer Favorite
Links; modern apps leak through); Windows 7 on 25H2 (NT Modding
Utility, Pane7, Windows 7 Tray Items, Games Explorer, Winaero,
install.wim resources, very faithful Explorer/Computer,
SoundRecorder; tray/network faults admitted). Several of their
methods MODIFY the system — DLL replacement in SysWOW64, DWM
registry hooks, Windhawk injection — outside Bevel95 philosophy
and never used here; our road is our own surfaces plus the ISO
pack. What Athrio asked is the standard: the same 1:1 concern,
under that philosophy — no system file modified, no injection. Surface by surface, our state with the era pack placed,
and the honest limit where one stands:

| Surface | State per era (pack placed) | Reachable without touching the system? |
|---|---|---|
| Taskbar + Start menu | 95/98/2000/XP/Vista/7 painted by core, era icons/tray/clock from pack (lots 3,10) | Yes — our own bar |
| Desktop icons + wallpaper | Era icons, wallpaper and theme slideshows from pack (lots 3,12) | Yes — our own desktop |
| Explorer/folder windows | Own folder windows per era dress; pack icons | Yes — our own windows; Explorer itself untouched |
| Window frames (own programs) | Classic/Luna/Aero frames, real glass engine (lot 12) | Yes — our own windows |
| Window frames (third-party) | Host frame stands | No — would need injection; named limit, never done |
| Common dialogs | Own dialogs in era dress | Ours yes; another program's file dialog is the host's |
| Control Panel / Personalize | Per-era Panel (lot 9), pack icons (lot 10), Personalize + themes (lot 12) | Yes — own windows, HKCU only with confirmation |
| Logon/welcome/lock | Per-era screens, pack furniture/pictures, no password field (lots 11-12) | Welcome/curtain yes; real logon is the host's (no credential provider) |
| Alt+Tab / Flip 3D | Classic Alt+Tab per era; Flip 3D not recreated | Alt+Tab yes (own hook); Flip 3D named gap |
| Sounds | Era sounds from pack, per event | Yes — own playback; system scheme only via HKCU with confirmation |
| Icons everywhere | Pack icons on Panel/tray/Games/menu/desktop slots wired lots 3-10; 95 blocked (Quantum) | Mostly; remaining slots + 95 named |
| Cursors | Era cursor schemes from pack over own surfaces | Own surfaces yes; system-wide scheme is HKCU with confirmation |
| Fonts/letters | Era letters in core painting; pack where the era carries them | Own painting yes; installing fonts into the system, no |
| Animations | Window/menu animation models in core; glass reflection/glow | Own windows yes; DWM's own transitions are the host's |
| Games/accessories | Recreated catalog (lots 1,2,7), Games Explorer (lot 10) | Yes — own programs |
| Screen savers | Recreated set (lot 1), own host | Yes — user setting only, originals untouched |
| Themes | Vista/7 catalog from ISO pack, Personalize (lot 12) | Yes — own surfaces; regional MCT not installed on media |
| Boot screen | Not recreated | No — host firmware/boot path; named limit |
| UAC / secure desktop | Host's own | No — secure desktop is the host's; named limit |

Priority from this checklist for the remaining lots: host wiring
of what the core already proves (glass backdrop on Windows, ISO
request window on Windows, theme application), then the named
generic-with-pack slots (IE6 toolbar, category grouping,
hidden-icons arrow, caption button sizes), then 95 Quantum tooling
and a 2000 medium, then real-Windows and real-greeter proof of
every host. Release/tag/Archive only when complete.

Correction lot (2026-12-19, Athrio's real-Windows test of the
030010e package: "não está tendo a mesma janela do Windows 7 e do
Windows Vista nem a aba", "não está pedindo ISO para extrair",
"o Aero está quebrado", "os jogos não são os mesmos"):

- Cause of the first three was one: Aero was off by default
  (`seven_aero: false`), Vista's bar never had glass at all, own
  Vista/7 windows painted the 2000 look inside an opaque simulated
  frame, and the ISO request window existed only on Linux. Now:
  Aero on by default; Vista's bar stands over the captured glass
  (dark translucent column over it); Vista/7 windows paint Aero
  dialog colours/controls (`WIN7_DIALOGS`/`WINVISTA_DIALOGS` via
  `windows_theme` and the programs' look) inside a frame composed
  with real glass — backdrop captured through Windows' magnifier
  with the window left out (`platform/winkit/src/backdrop.rs`, the
  bar glass's road), blurred/colourised by the core engine with the
  person's `glass_*` controls, opaque frame as the honest fallback
  when the read fails; round top corners cut by region. In the
  bar's own process the magnifier already serves the bar glass's
  thread, so the bar's windows read their backdrop through that
  thread (`backdrop::set_reader` + `glass::window_behind`): the
  first cut started a second magnifier thread there. Opening
  Bevel95 Settings from the bar's right-click menu crashed the
  program on Athrio's PC (2026-12-19); reproduced in the core: a
  sheet under the 7 style starts with a 1x1 one-colour glass, and
  the frame paint sampled it unclamped (`seven::flyout`), so the
  first paint — before the host's first glass read — panicked.
  The sample is clamped now (one colour everywhere until read),
  covered by `settings_paints_in_every_look` (both sheets, every
  era/style/page, 1x1 and full glass, both dialog themes).
  Programs keep their own backdrop thread, which now answers its
  windows' messages like the glass thread does. Only Athrio's PC
  confirms Settings opens and its frame is real glass there.
- ISO request on Windows (`platform/win/src/iso_setup.rs`): at the
  bar's start and after the welcome's OK, whenever some era has no
  pack and the answer is not remembered, the window asks era by
  era with a file picker, builds packs locally with the embedded
  extractor in a worker thread (ISO read only, hashed before/after
  by the extractor), clears the pack caches, and remembers the
  answer (`iso-setup-done`). Python 3 missing is said plainly.
  Eras without a pack run reduced and say so.
- Games studied from Athrio's own ISOs (Ghidra 12.2 headless +
  PE/NE resource parsing; REA 7.2.0 reinstalled but not executed —
  a runtime security warning stopped it, Athrio's word needed;
  notes in the prep folder, no Microsoft binary downloaded or
  embedded, ISO hashes identical before/after). Corrected from the
  media: Hearts is on the 7 ISO and listed again; Pinball is not
  listed in classic looks (XP only); FreeCell is not offered in
  3.1; FreeCell deals run to 1,000,000; Minesweeper's hardest
  level is Advanced under Vista/7; Solitaire's Vista/7 felt is
  Classic Felt (centre #0f913b, radial falloff). The measured
  gaps from the same study were closed in the core in the games
  lot of 2026-12-19 (see Games above); remaining named gaps:
  Internet games on the 7 media (servers dead; local-AI only if
  ever), the card windows' scalable 800x496 geometry, InkBall
  Custom, Chess 3D/book/clock, Pinball table fidelity/demo/
  1-4 players.

Add-ISOs lot (2026-12-21, Athrio: a button to bring ISOs at any
time, in Settings and in the bar's right-click menu; and inserting
an era's ISO must change everything of that era without touching a
system file, every era 3.1 to 7 without exception):

- Entry points: "Add ISOs / Adicionar ISOs..." in the Bevel95 submenu
  of the bar's right-click menu (every era; `BarCommand::AddIsos`),
  a new ISOs page in Bevel95 Settings (per-era pack state, Add/Replace
  button per era opening the request straight into that era's picker),
  and on Linux generic the bar's right-click menu (X11 and Wayland;
  the Frutivia flavor never asks). The request window now keeps a
  Replace button on ready eras; picking again rebuilds only that
  era's pack, existing packs stand. Linux `--setup-isos` likewise
  offers replace on ready eras.
- Live reload: on Windows a built pack repaints the bar, tells the
  programs to re-read their look and refreshes an open Settings'
  ISOs page; on Linux the bar watches the pack manifests on its tick
  and reloads the era. No restart.
- Every era offered: the request lists 3.1, 95, 98, 2000, XP, Vista
  and 7. 95's Quantum cabinets are unstuck: the extractor now stands
  the whole cabinet set beside the tool (cabextract here; expand.exe
  built into Windows there), so members continuing across
  WIN95_*.CAB stitch by name -- proof extraction on the owner's 95
  ISO: 47/47 files, ISO hash intact. Windows 2000 has an extractor
  list and a request row now, but it is NOT measured (no 2000 medium
  in the owner's set): it follows the I386 compressed layout, every
  missing file is reported by name and the rest of the pack still
  builds (a partial pack is success now, reported incomplete).
  3.1's KWAJ files still need expand.exe (Windows) -- on Linux they
  are reported, not guessed.
- Linux generic consumes the pack now (`platform/linux/src/era_pack.rs`,
  same manifest/SHA-256 contract): the era's default application
  picture and the classic Start menu's Settings/Programs pictures
  come from the person's ISO when the pack stands. Remaining Linux
  gaps, named: tray/demo pictures, XP/Vista/7 fixed-entry pictures,
  wallpaper/sounds/cursors (the Linux bar owns no desktop), and
  login themes reading the pack.
- Still generic with a pack, named (unchanged from lot 12's audit
  unless noted): IE6 toolbar pictures, Vista/7 Control Panel
  category grouping (visual candidates), the hidden-icons arrow
  glyph, caption buttons' provisional sizes, menu/desktop icon
  slots beyond lots 3-10 wiring, games' own artwork beyond their
  exe icons (recreated measured, not pack art), 2000's unmeasured
  list, 3.1 KWAJ on Linux. Nothing here modifies a system file:
  every surface is the program's own window over the host.

Hybrid ISO set (2026-12-21, Athrio approved): reference media per era
is now 3.11 for Workgroups, 95 OSR 2.5, 98 SE, 2000 Professional
SP4, XP Professional SP3 VL (the customised "Updated" medium is kept
but is not the reference), Vista Ultimate SP2 x64, 7 Ultimate SP1
x64. Measured against the new media: 2000's list is no longer a
guess -- the link cursor is HAND.AN_ on this medium (not 98's
HAND-R.CU_), and its I386 wallpapers/sounds joined the list; proof
extraction 39/39, ISO SHA-256 identical before/after. 95 OSR 2.5
proof 47/47 with cabextract. Vista Ultimate carries no UDF tree
(ISO9660 only, install.wim one extent), so the extractor now falls
back to the ISO9660 extent when no UDF anchor stands; proof
190/193, ISO intact -- the 3 missing are Control Panel applet icons
whose resource ids (odbcad32 808, OobeFldr 10488, cscui 4814) do
not exist in this Ultimate medium, named rather than guessed.
3.11 is real Workgroups content (WFWSETUP, fax, network drivers;
568 files vs the 3.1 medium's 479) but lacks 256COLOR.BM_ and
CHORD.WA_, which the kept 3.1 medium still supplies.

Real-Windows extraction failures and fix (2026-12-21, Athrio's test of
the `ec3bef8` package: 98/XP packs ready; 3.11, 95 OSR 2.5, Vista
Ultimate and 7 failed). Causes found and fixed:
- 95 "nothing extracted" and 3.11 "exit code: 1": `expand.exe` was
  handed an existing folder as destination; with `-F` (and for a
  single compressed file) the destination must include the file
  name, so every Quantum/KWAJ file failed on Windows. cabextract on
  Linux accepts a folder, which is why local proofs passed. The
  extractor now passes an explicit destination file (with the
  documented `-r` form as a second attempt), captures tool output
  in the console code page, and never lets a tool prompt.
- Vista "no UDF anchor": already fixed in `8128e66` (ISO9660 extent
  fallback) but that commit was not in the tested package; it ships
  now, hardened against malformed UDF trees.
- 7 "exit code: 1": the host showed only the exit code and threw
  the extractor's own words away. The host now prefers 64-bit
  Python (`py -3-64` first), shows the extractor's plain `ERROR:`
  sentence in the window, and writes the full run to
  `iso-build-<era>.log` in the data folder; the extractor also
  decompresses WIM/LZX with far less memory and turns MemoryError
  into a plain sentence. The exact cause on that PC is named as
  unconfirmed until the log speaks.
- Speed: the Quantum cabinet set is written once and reused (was
  copied per member); LZX/MSZIP cabinets go through the native tool
  when present (expand.exe/cabextract/7-Zip) with the internal
  reader as fallback; cabinet folders decompress once and cache.
- Use everything as soon as extracted (Athrio, same day): desktop
  and folder-window icons (Computer, Recycle Bin empty/full,
  folder, drive, network, Control Panel, Printers) now come from
  the pack first, refreshed on pack build, era/style change and
  start, no restart; the era's startup sound plays from the pack.
  Building a Vista/7 pack forces Aero glass on (bar, frames, orb,
  reflections/glow from the measured parameters) and saves it, so
  Vista Aero stands as soon as its ISO is extracted, like 7's.
- Best editions, explicit (Athrio, same day): the ISO request
  window, the Linux setup text, the extractor header, the LEIA-ME
  and the README (EN + PT) all name the tested editions -- 3.11 for
  Workgroups, 95 OSR 2.5, 98 SE, 2000 Pro SP4, XP Pro SP3, Vista
  Ultimate SP2 x64, 7 Ultimate SP1 x64 -- and say other editions
  may build only a partial pack. 3.11 is recognised by `311` in the
  file name and by WFWSETUP.DL_ on the medium.
- Still not pack art, named: My Documents/User Files and Internet
  Explorer desktop icons (resource ids not measured on the media),
  Start-menu fixed entries beyond lots 3-10 wiring, IE toolbar
  pictures (IE6 sheet), games' own artwork beyond exe icons
  (recreated measured), 95 applet/tray/game/logon icon lists (not
  yet listed like 98's), 3.1 icons/cursors (embedded in drivers on
  the medium), Vista caption buttons / 7 min-max widths
  (provisional), hidden-icons arrow glyph, 7 "View by" cycling,
  Linux tray/demo/fixed entries and login themes reading the pack,
  animated .ani cursors (still shapes only). KWAJ decompression
  needs expand.exe, so 3.11's pack builds on Windows; on Linux the
  failure is a plain sentence naming expand.exe.

95 OSR 2.5 still failed on the real PC, selection, classic wallpaper
(2026-12-21, Athrio's test of the `3a7cbc8` package: 6 of 7 eras
"pack ready -- this era is faithful"; only Windows 95 OSR 2.5
failed, first failure wallpaper/default in WIN95_03.CAB):
- Cause, as far as it can be named without that PC: the 95 folders
  continue across the WIN95_*.CAB set (the chain starts at
  PRECOPY2.CAB), and the real expand.exe does not start in the
  middle of such a set the way cabextract does. The extractor now
  tries expand in a cascade -- this cabinet, then the set's first
  cabinet (walking the chain by the header names, siblings beside
  it, working folder = the set's), the member name in the medium's
  upper case, the documented `-r` form -- and, when the whole
  cascade refuses, reads the Quantum folder itself: an internal
  Quantum reader (arithmetic coder over adaptive models, from the
  format's public description) stitching the folder across the set
  with the seam block merged. Proved on the owner's W95_OSR25P.iso
  forced internal (BEVEL_FRUTIVIA_INTERNAL_QUANTUM=1): all 47 pack
  files byte for byte identical to the cabextract build, ISO
  SHA-256 identical before/after. The tool is still tried first
  (far faster; the internal reader took about a minute of CPU here
  for the whole 95 pack), and a refusal is remembered so the
  cascade is not retried per member.
- Go with all the chosen ISOs or only a chosen quantity, even one
  (Athrio, same test): each row of the ISO window has a tick box;
  the primary button names the count ("Continue with N selected
  ISO(s) / Continuar com N ISO(s) selecionada(s)", "Build N
  selected ISO(s)" while ISOs wait), and a separate "Without any
  ISO / Sem nenhuma ISO" button stands beside it -- the window no
  longer says "Continue without ISOs" while packs stand ready.
  Unticking a ready era switches its pack off (a `disabled` marker
  every loader honours; nothing deleted, ticking brings it back),
  an unticked chosen ISO is not built, and Settings' ISOs page and
  the Linux `--setup-isos` text say the same choice plainly.
- Classic wallpaper in every era (Athrio, same day: "Tem que ter o
  papel de parede clássico em todas as eras"): `wallpaper/default`
  is in every era's extraction list and catalog, 3.11 to 7 without
  exception -- Arcade (ARCADE.BM_), Clouds (WIN95_03.CAB!clouds.bmp
  / WIN98_22.CAB!clouds.bmp, the same 307,514 bytes), the Windows
  2000 logo (WINNT256.BM_), Bliss (BLISS.JP_), Vista's aurora
  (img24.jpg), 7's img0.jpg -- proved extracted from the reference
  ISOs (3.11's KWAJ needs expand.exe, so its proof is the owner's
  real-PC pack; the rest proved here, ISO hashes intact). On the
  era's own desktop it is applied from the pack at the start when
  the person has chosen nothing, and whenever they chose that
  classic wallpaper; a chosen (None) and a person's own picture
  always win, and no system file or setting is touched. The 2000
  catalog in the core now mirrors the measured extractor list
  (39 names, wallpapers included; it had lagged at 19).

Choosing ISOs changed nothing; the active era applies
(2026-12-22, Athrio: "O seletor de ISOs nao esta fazendo mudar tudo
do Windows ao clicar em escolher as ISOs, nada"): root cause was
that Continue only wrote the `disabled` markers and closed the
window, and a built pack only repainted whatever era already stood
-- the selection never wore the chosen era. Now the request names
an ACTIVE era on its row (gold frame, "ACTIVE / ATIVA"): the last
ISO picked, the last era ticked, or the row clicked to activate;
with several ticked and none picked, the newest ticked era applies,
named on its row. Continue hands the active era to the bar, which
switches the whole look at once (bar, Start menu, windows, tray,
Alt-Tab and gadgets follow the look), switches the classic desktop
on with the era's classic wallpaper from its pack, turns Aero on
for Vista/7, plays the era's startup sound, tells every program to
read the look again, and saves the look in settings.txt so the next
start wears it too. The same application fires as soon as the
builds settle (before Continue), from the bar's right-click Add
ISOs and from Settings' ISOs page (picking there makes that era
active); choosing an era whose pack already stands applies it too,
even if it already stood. "Without any ISO" reloads the standing
era reduced at once. No system file is touched. On Linux the
running bar reloads the active era's pack live; wearing a different
look still takes starting the bar with `--era <slug>`, which
`--setup-isos` now names -- live look switching there is not faked.
Only the owner's PC proves the visible takeover (bar/desktop/Aero
changing on Continue) and the SmartScreen behaviour.

Essential window buttons on the ISO selector (2026-12-22, Athrio:
"Tinha que ter os botoes de janela essenciais para o seletor de
ISOs, como fechar, minimizar e maximizar"): the selector was the
one own window with no frame at all -- a full-bleed picture, no
caption buttons, fixed size, always on top with no task button
(Settings and the other sheets already wore their era dialog frame
with "?" and "X"; program windows already had the full caption).
It is now a resizable program window wearing the sizable era frame:
Minimize, Maximize/Restore and Close in the caption -- classic
buttons in the classic looks, Luna under XP, Aero glass under
Vista/7 (the host composes those over the classic frame, as for
every program window) -- with a task button, drag-resize, caption
drag and double-click to maximize/restore. Minimize goes to the
taskbar and asking for Add ISOs again brings it back; Maximize
fills the work area and the picture follows (rows grow taller,
buttons stay at the bottom, nothing breaks from the 760x624
minimum to maximized); Close is Cancel -- no selection applied, no
pack switched off, the bar left as it stands, the answer remembered
as Esc/Alt+F4 already did. A look change while it stands open
(the active era applying as its pack lands) re-dresses the frame
keeping place, size and maximized state. Only the owner's PC
proves the buttons on the real Windows taskbar/Aero.

Vista and 7 Explorer, Vista Aero (2026-12-22, Athrio's real test:
"Ainda nao esta tendo a opcao de Aero e nem esta funcional o Aero
no Vista. E ele so abre no Explorer do 2000 quando selecionado no
Vista... O Windows 7 ainda abre o Explorer do 11. Corrija o Vista
e o 7 para ficarem identicos as ISOs extraidas... Faca como o
explorer7 no Windows 7 (e um pouco no Vista, so que com icones e
comportamento do Vista) so que sem ter que mudar os arquivos do
sistema"). explorer7 was studied read-only: it extracts the real
Windows 7 explorer.exe from the user's install.wim, patches its
imports and hooks it into the modern shell -- binary patching and
injection, outside this project's rule, so no code or asset was
taken from it; what is recreated is the window it produces, drawn
by our own Explorer (`core/src/folder/later.rs`): navigation bar
(round Back, Forward, breadcrumb address box, Search box that
filters the folder by name), command bar (Organize, Views), the
navigation pane (Vista: Favorite Links and Folders; 7: Favorites,
Libraries, Computer, Network -- each place goes to its known
folder in the same window), the file list and the details pane.
Icons are the extracted era pack's when mounted. Routing: Vista
and 7 folder windows, desktop folders, Start places and Win+E all
open our Explorer (`own_folder_windows` true for both); Windows
11's Explorer is never opened under 7 (only as the named fallback
if folders.exe cannot start). Vista Settings now shows the Aero
option (box, colour, Transparency; Thicker lines stays 7's) and
Vista's sheets wear Vista's Aero glass frame with its "?" and X
(45x19 close, measured geometry in `aero_frame`; the close width
is still provisional), not the code-drawn classic caption.
Approximations, named: the breadcrumb shows the place rather than
every ancestor segment as a button; Organize opens the folder's
menu rather than Vista/7's exact Organize menu; the details pane
shows place, selection and count, not every property; caption
button widths for Vista are provisional; a third-party window
still cannot be re-glassed without injection. Only the owner's PC
proves the Explorer opening under both styles and the glass.
Measured on the reference ISOs (read-only, WIM SHA-1 checked, ISO
SHA-256 unchanged): details pane 90rp Vista / 53rp in 7's library
layouts, navigation pane 170rp both, Vista command bar teal
gradient rgb(4,80,130)->(29,121,134) with white text vs 7's theme
ground, 7 library pane 54rp (not yet drawn), navigation-bar
geometry is code in browseui (Vista) / explorerframe (7) and stays
an approximation until a VM capture. The pack does not yet carry
the folder window's own pieces (back/forward bitmaps, Libraries/
Favorites/drive icons); the extractor selectors exist, the entries
are the next step.

## Real Explorer from the person's ISO (2026-12-22, Athrio's correction)

Athrio corrected the lot above the same evening: no recreated
Explorer for Vista/7 -- "Explorer real extraído da minha ISO, igual
ao explorer7". explorer7 (world-windows-federation/explorer7,
GPL-3.0, same licence family as this project) was studied
read-only: a wrapper DLL (wrp64.dll, ~5,900 lines of C++ plus
MinHook) beside the real Windows 7 explorer.exe extracted from the
user's install.wim (explorer.exe, en-US/explorer.exe.mui,
System32/en-US/shell32.dll.mui), the local copy's
SHLWAPI/OLE32/EXPLORERFRAME imports renamed to wrp64.dll, a theme
folder (aero.msstyles) beside it, registry options under
HKCU Explorer\Advanced, and the real Explorer run as the whole
shell (taskbar, Start menu, tray) with compatibility hooks for
shell classes, theme, tray and start menu on modern Windows;
official Windows 11 support ended 2026-02-21 upstream.

What Bevel Frutivia does, without copying explorer7 code (Bevel
keeps its own bar/Start and asks only for a folder window): the
extractor also pulls that set, plus the Aero theme and its mui,
from the person's Vista Ultimate SP2 x64 / 7 Ultimate SP1 x64 ISO
into `<era>/explorer-real/`, original byte for byte
(`explorer-original.exe`, manifest with SHA-256), and writes the
copy that runs with only the import-directory names renamed to
wrp64.dll (Vista: BROWSEUI too; regular and delay-load imports).
Our own wrp64.dll (`platform/win/explorer-wrapper/`, C, export
forwards generated from both explorer.exe import tables measured
on the reference ISOs, ordinal stubs jumping to the same ordinal
in the real system DLL) is copied beside it at launch. Folder
windows, desktop folders, Start places and Win+E under Vista/7
ask the real Explorer first (`/separate,/root,<place>`;
Computer/Network/Control Panel by CLSID); no shell replacement,
no registry, no system file changed. If it dies in its first
seconds the recreated folder window opens and the log names it --
never Windows 11's or 2000's Explorer in silence.

The forwarding-only wrapper fell back in both eras in the owner's
2026-12-23 real test, with a log that could not say why, so the
wrapper now carries the folder-window compatibility behaviour,
written here after studying explorer7 read-only (behaviour
ported, no code copied; GUIDs and byte patterns credited in the
source under the same GPL-3.0 family), and the watcher diagnoses
instead of guessing:

- **Log**: wrp64.dll writes `wrp64.log` beside itself (attach,
  host version/build, era, command line, every hook installed or
  failed, every unresolved ordinal by name, every failed
  CoCreateInstance with CLSID/IID). The bar's watcher polls the
  first six seconds, and on an early exit logs the exit code in
  hex with its NTSTATUS meaning (0 = delegated to the running
  host shell and left clean, 0xC0000135 DLL not found, 0xC0000139
  entry point not found, 0xC0000142 DLL init failed, 0xC0000005
  crash), the tail of wrp64.log from that launch, and a named
  probable cause, before the recreated window opens.
- **DUI70**: the extractor now also renames DUI70.dll to
  wrp64.dll when every name explorer.exe imports from it is one
  the wrapper carries (`InitProcessPriv` reimplemented, because
  Vista/7 call it with four arguments and the host DUI70 takes
  five -- the old pack handed the host a garbage fifth argument;
  `UnInitProcessPriv`/`InitThread`/`UnInitThread` forwarded).
  When an edition imports more of DUI70 the rename is skipped and
  the manifest's `@dui70-imports` line names what it imports,
  rather than trading the garbage argument for 0xC0000139. A pack
  extracted before this rename must be re-extracted from the ISO;
  the launch log says so when the manifest lacks DUI70.
- **shunimpl**: its DllMain is neutralised by byte pattern
  (explorer7: what lets old Explorer work on builds past 9200),
  retried until the module appears, logged either way.
- **CoCreateInstance** is our export, not a forward:
  RegTreeOptions old IID answered with the new IID behind a
  forwarding wrapper (StartPanel settings kept apart as
  StartPanel7), UserAssist 7 IID answered with the 10 IID, AuthUI
  logon-sound 7 IID with the 10 IID, PersonalStartMenu
  IShellItemFilter supplied locally (include-all; explorer7's
  exclusion list is Start-menu-only and Bevel never asks this
  Explorer for a Start menu). A SysTray creation is logged: it
  means the old Explorer tried to become the shell.
- **Changed-signature ordinals** are ours, not forwards:
  EXPLORERFRAME 110/111 (WinListInit/Uninit), SHLWAPI 176
  (IUnknown_QueryService refusing ICommDlgBrowser), 559
  (SHGetSignature answered E_NOTIMPL), 571
  (SHInvokeCommandWithFlagsAndSite with the extra host argument).
  An ordinal the host no longer exports is logged by name and
  answered E_NOTIMPL; the old stubs jumped to NULL.
- **Version answers**: explorer.exe's own IAT entries for
  GetVersion/GetVersionExA/W and RtlGetVersion report the era
  (Vista 6.0.6002 SP2, 7 6.1.7601 SP1; era from `WRP64_ERA`, set
  by the bar, or the pack path). Other modules still see the host
  version, and explorer7 does not spoof at all, so
  `WRP64_VERSION_SPOOF=0` disables it -- the first knob to flip
  if the folder window misbehaves in a new way.
- **Theme**: `theme/aero.msstyles` beside the DLL is loaded
  through uxtheme's inactive-theme loader (ordinals 7/92/16,
  after the animation-map pattern patch that lets Vista/7
  msstyles load on modern uxtheme) and the OpenThemeData/Ex/
  ForDpi IAT entries of the modules a folder window draws
  through (explorer, explorerframe, browseui, shell32, dui70,
  shlwapi, comctl32) point at it, falling back to the host theme
  per missing class. No HKCU theme value is touched. explorer7
  inline-hooks uxtheme process-wide with MinHook; a module
  outside our list keeps the host theme, and the DWM frame is
  the host's either way -- named limits.
- **SeparateProcess** is deliberately not flipped in HKCU, even
  temporarily: `/separate` is its per-invocation equivalent, and
  flipping the host Explorer's value around a spawn would race
  the person's own folder windows. A clean exit code 0 in the
  log is the evidence that delegation, not a crash, is what
  happened, and that is the case this decision would revisit.

Build the wrapper from `platform/win/explorer-wrapper/` with
mingw-w64: `x86_64-w64-mingw32-gcc -O2 -Wall -Wextra -shared -o
wrp64.dll wrp64.c wrp64_ordinals.c wrp64.def -luser32 -lgdi32`
(exports checked with `x86_64-w64-mingw32-objdump -p wrp64.dll`:
78 explicit ordinals, 87 named exports, 85 forwarders,
CoCreateInstance and InitProcessPriv our own code). No Microsoft
binary or asset enters the repo or the package; extraction stays
local from the person's ISO.

Named limits, honestly: none of this is proven until the owner's
PC runs it -- whether the patterns still match his Windows 11
build (upstream ended official Windows 11 support 2026-02-21),
whether Vista's BROWSEUI ordinals 118/135 still mean what Vista
expects, whether the folder window stays up past six seconds
instead of delegating, and how the Aero theme sits inside a host
DWM frame. The next failure, if there is one, now arrives with
an exit code, a wrapper log tail and a named cause instead of a
silent fallback.

## Era sounds replacing the host sounds (2026-12-22, Athrio)

"E eu quero os sons funcionais de cada era 'substituindo' os sons
originais do Windows hospedeiro." Applying an era with a mounted
pack now also points the host's own sound events (HKCU
AppEvents\Schemes\Apps\<app>\<event>\.Current, the person's scheme
only, no system file, no volume touched) at the era's extracted
files: asterisk/exclamation/error in every era; 95 startup as
logon; 98/2000 logon/logoff/recycle/navigation; XP/Vista/7 the
full set their media carries (default, notification, device
connect/disconnect/fail, battery low/critical, menu command,
minimize/restore, print complete, blocked popup; UAC only
Vista/7, XP has no such file). Events with no era file keep the
host sound and are named in the log (SystemQuestion everywhere:
no era medium in the set carries a question file; 3.1/95 have no
recycle/navigation files). Reversible exactly: the previous
scheme is backed up once to host-sounds-backup.txt in the data
folder and restored byte for byte when the Settings > Theme >
"Era sounds replace Windows sounds" box is unticked (default
ticked, `host_sounds = yes`) or "Without any ISO" is applied.
Only the owner's PC proves hearing the host events change.

## Real tray components, not recreated (2026-12-23, Athrio)

"Eu nao quero coisa recriada na bandeja. Eu quero extraido da ISO e
portado para o Windows 11 sem mudar os arquivos." And, same day,
"Ainda esta rodando a janela recriada no Vista e 7" -- the real
Explorer was still falling back. Both fronts landed together:

- **Tray, real**: the extractor now also pulls `<era>/tray-real/`
  from the person's ISO (originals byte for byte, running copies
  with SHLWAPI/OLE32/DUI70-gated imports renamed to wrp64.dll on
  Vista/7, manifest with SHA-256, ISO intact, nothing Microsoft in
  repo/package). Volume = SndVol.exe (Vista/7, `-f` flyout, plain
  mixer) / sndvol32.exe (XP, `/t`); network = van.dll RunVANW with
  pnidui.dll beside it (Vista/7) / ncpa.cpl with netshell+wzcdlg
  (XP); battery = powercfg.cpl, the era Power Options applet in all
  three eras, batmeter/powercpl beside it. DLL-hosted components run
  through the host rundll32 (SysWOW64 for XP) with the extracted
  folder first on the child's PATH; no system file changed, nothing
  registered. XP is x86 under WOW64 and wrp64.dll is x64, so XP
  copies keep host imports except BatMeter.dll renamed to the
  extracted batmetr.dll -- named in the manifest. The recreated
  panels remain only as the named fallback, with a visible warning
  naming the cause; never Windows 11's flyout in silence. Era volume
  ding on adjust stands.
- **Stale packs**: a Vista/7 pack without the DUI70 rename, or an
  XP/Vista/7 pack without tray-real, is detected at bar start and
  re-mounted automatically from the remembered ISO path
  (`iso-path-<era>.txt`, written on every successful build); when
  the ISO is not remembered, Add ISOs opens naming the reason.
  Fallback recreated is never silent: a warning box names the
  probable cause and asks for DIAGNOSTICO.bat's output, which now
  captures wrp64.log, the manifests and the renamed-imports lines.
- **Wrapper deepened** against explorer7 (GPL-3.0, read-only,
  behaviour/GUIDs/patterns ported in our C with attribution):
  BROWSEUI no longer loads inside DllMain (loader lock -- a classic
  0xC0000142/deadlock cause in both eras; ordinals resolve lazily),
  an own x64 inline theme hook beside the IAT (12 modules, delay
  imports too, `WRP64_INLINE_THEME=0` disables), pattern patches
  for GetClassIdForShellTarget, CanApplyOwnerDrawToMenu,
  SHIsFileExplorerInTabletMode and StartDocked pin, explorer.exe
  IAT fixes (SHCoCreateInstance/ShellURL, ILIsEqual, @902 search,
  AUMID, @200/@201 log-only shell-attempt naming), shell32 IAT
  (SPI_GETSCREENREADER, ResolveDelayLoadedAPI routing), more
  CoCreateInstance class fixes (Auto/CustomDestList,
  IShellTaskScheduler), own CoRegister/RevokeClassObject and
  SHOpenRegStream2W (log+forward; explorer7's redirect body was
  not legible as plain text and was not guessed), and an unhandled
  exception filter logging code/address/module. Start-menu/tray/
  logoff-only hooks of explorer7 are named not ported: Bevel keeps
  its own bar and Start menu.

Named limits, honestly: whether SndVol/van/powercfg and the real
Explorer stay up on the owner's Windows 11 is only his PC's proof.
If one falls, the warning box and DIAGNOSTICO output distinguish
delegation (exit 0, shell-attempt lines), crash (exception filter)
and missing import/ordinal (exit code + wrp64.log tail).

Caption buttons from the ISO (Athrio, 2026-12-23, screenshot of the
Welcome window in the Windows 7 look): "Todas as janelas adaptadas de
cada era do Windows 7 e Vista estão com os botões essenciais de janela
recriados por você, e não estão extraidos nem usando nada da ISO."
The VARIANT NORMAL property table is now decoded (32-byte records:
name/type/class/part/state, CMAP class ids) and the extractor cuts
the caption art from the person's own aero.msstyles into
`<era>/caption/`, pinned in the manifest: DWMWindow parts 3-10
(button/close, active/inactive, alone/end), 11/16 (glows), 12/17/21/
25/29 (close/help/maximize/minimize/restore glyphs 96 DPI) and
33/41/1/56 (frame edges) cropped from the STREAM atlas by ATLASRECT
(Vista STREAM 850, 7 STREAM 971), plus the Basic Window parts'
IMAGE pictures (caption, frame sides/bottom, min/max/close/restore/
help buttons and glyphs). Crops are 32-bit BMPs, pixels untouched.
Measured in the reference themes: 7 button picture 31x22, close
51x22 (bounds 29x21 / 49x21, padding clipped -- the provisional
widths confirmed); Vista button 28x20, close 46x20 (bounds 26x19 /
44x19, corrected from the provisional 28/45x19). Every adapted
Vista/7 window paints its buttons from the pack when it stands
(Welcome, Settings sheets incl. Vista's "?", ISO selector, Control
Panel, recreated Explorer fallback, own programs -- the kit's Aero
composition and aero_controls::frame both consult the loaded pack),
states normal/hot/pressed/disabled, inactive set behind, maximized
restore glyph, glow while hot. Without the pack the code-drawn
buttons stand as the documented reduced mode. A Vista/7 pack
predating caption extraction is stale and re-mounts automatically
from the remembered ISO, like the Explorer/tray packs. Named
limits: the glass itself is still the backdrop blur/colourisation
(frame edge pictures stand over it); only the owner's PC confirms
the buttons on his Windows.

Explorer frontier (Athrio, 2026-12-23): his fallback warning read
"died after the wrapper attached but before its first
CoCreateInstance". Two order fixes and a granular frontier log:
theme load (uxtheme LoaderLoadTheme) and theme IAT hooks no longer
run inside DllMain under the loader lock -- ensure_hooks loads them
outside it; InitProcessPriv now calls the host DUI70 (five
arguments) before ensure_hooks, as explorer7 forwards first. Every
early step logs begin/done (attach steps, ensure_hooks substeps,
theme GetThemeDefaults/LoaderLoadTheme, InitProcessPriv entry/host
return, WinListInit entry), so if it falls again the last wrp64.log
line is the exact frontier for DIAGNOSTICO.

Findable log (Athrio, 2026-12-23): he tested caption-iso-explorer
(5d7cd29), got the same fallback warning, and could not find
wrp64.log; the wrp64.dll he sent back is byte-identical to the
package's (293,202 B, SHA-256 948fb47e...), so he ran the new
build. The warning's own classification ("died after the wrapper
attached") proves the wrapper loaded and its log existed -- inside
the pack folder, where nobody looks. Now the bar creates
`wrp64-<era>.log` in its data folder (beside bevel95.exe portable,
%LOCALAPPDATA%\Bevel95 installed) before every real-component
launch, passes it as WRP64_LOG, the wrapper writes every line to
both logs with FlushFileBuffers per line, the bar appends its exit
verdict to the same file, and the fallback warning shows the full
path. DIAGNOSTICO.bat (now in platform/win/) writes one file,
BevelFrutivia-DIAGNOSTICO.txt on the Desktop, and opens its folder
with it selected. Crash logging also moved first: a vectored
exception handler plus the unhandled filter install at attach,
before any other hook step, logging fatal code/module/offset --
Explorer replacing the unhandled filter no longer silences the
fall. Updated probable cause: wrapper loaded, died nonzero before
first CoCreateInstance; the next fall's last frontier line plus
the fatal-exception line name the exact step.

DLL init failed (Athrio's DIAGNOSTICO, 2026-12-24): host build
26300, package log-achavel (91358ec). The findable log worked:
wrp64 attached, exception filter installed, shunimpl pattern patch
landed, version hook installed -- then exit 0xC0000142
(STATUS_DLL_INIT_FAILED) after 250 ms, before the first
CoCreateInstance, no FATAL EXCEPTION. A DllMain returned FALSE
after ours, during static initialisation. The known refuser is
shunimpl.dll: it refuses to load unless the global atom
"FailObsoleteShellAPIs" exists (the atom XP compatibility mode
adds; with it, the retired functions merely return errors). The
pattern patch only helps if it lands before shunimpl's DllMain
runs and the pattern still matches that function on the host
build -- on 26300 at least one of those failed. Fix: the bar adds
the atom before every real Explorer/tray spawn and keeps it for
the session (it must stand before any static DllMain in the child
runs, which no code inside the child can guarantee); the wrapper
adds it again at attach and in ensure_hooks. The patch stays as
the second line, and its log line now says whether the atom was
present. Diagnosis deepened for a repeat: attach logs every
module already mapped (PEB loader list, no LoadLibrary under the
loader lock -- nothing is LoadLibrary'd in DllMain any more) and
registers LdrRegisterDllNotification, naming each later DLL
load/unload; the watcher's verdict for 0xC0000142 names
STATUS_DLL_INIT_FAILED, the shunimpl/atom mechanism and the last
dll-load line (or the mapped-at-attach suspect set). The three
ordinals unresolved on his host are implemented with their real
signatures instead of the E_NOTIMPL stub: BROWSEUI @118
UEMRegisterNotify (void no-op; Vista's explorer imports it, the
7's does not), @135 GetInfoTip (HRESULT E_NOTIMPL, out buffer
untouched), SHLWAPI @171 SHIsSameObject (BOOL, implemented via
IID_IUnknown identity -- E_NOTIMPL there read as TRUE). Export
names/ordinals unchanged (78 explicit ordinals, 87 named, 82
forwarders; @118/@135/@171 now our code). Named limit: only his
PC confirms the atom is the whole story on build 26300; if it
falls again, the mapped list plus dll-load lines name the DLL.

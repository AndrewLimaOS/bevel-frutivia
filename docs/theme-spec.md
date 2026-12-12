# Theme spec: every number, and where it came from

All sizes are in 1× pixels (Windows 95 pixels). The code version of this table is
[`core/src/theme.rs`](../core/src/theme.rs) (`WIN95`, `WIN98` and `WIN2000`). The tables
below give 95 and 2000; Windows 98 is 95 except for what [its own section](#windows-98) lists.

**Jump to:** [Sources](#sources) · [Colors](#colors) · [Bevels](#bevels) · [Bar](#the-bar) ·
[Start button](#start-button) · [Task buttons](#task-buttons) ·
[**Notification area and clock**](#notification-area-and-clock) ·
[Text](#text) · [Start menu](#start-menu) · [Cascading menus](#cascading-menus) ·
[Windows' own menus](#windows-own-menus) · [Submenu placement](#submenu-placement) ·
[**Window menu, scroll arrows**](#window-menu-and-scroll-arrows) ·
[Dialogs](#dialogs) · [**Program windows**](#program-windows) ·
[**Taskbar Properties**](#taskbar-properties) ·
[Pictures](#pictures-banner-icons-flag) · [**Windows 98**](#windows-98) ·
[**Reference screenshots**](#reference-screenshots) ·
[**Discrepancies**](#discrepancies) · [**Flagged for your eyes**](#flagged-for-your-eyes)

## Sources

| Name used below | What | Version read |
|---|---|---|
| **Screenshot** | Real Windows 95, 98 and 2000 screenshots, measured pixel by pixel. Each one is listed under [Reference screenshots](#reference-screenshots) (S1–S17, D1–D10). These win over everything else. | downloaded 2026-11-06 and 2026-11-07 |
| **RetroBar** | [dremin/RetroBar](https://github.com/dremin/RetroBar) (Apache-2.0): `RetroBar/Themes/System.xaml` (base theme), `Themes/Windows 95-98.xaml`, `Themes/Windows 2000.xaml`, `Controls/TaskList.xaml.cs`, `Converters/TaskButtonWidthConverter.cs`, `Resources/start9x.png` (the flag, since 2026-11-18 cut from the Reference PCs instead and found identical) | commit `d7e14690` (2026-11-01) |
| **98.css** | [jdan/98.css](https://github.com/jdan/98.css) (MIT): `style.css` | commit `b1d7a907` (2025-09-07) |
| **WPF** | RetroBar's exact text settings rendered with WPF on this PC, to see which pixel rows its labels land on (RetroBar places text through font metrics, not pixel numbers). See [the appendix](#appendix-the-wpf-text-measurement). | Windows 11 26200 |
| **GDI** | The real fonts measured on this PC: `MS Sans Serif` is the bitmap font `SSERIFE.FON` (96 DPI); `Tahoma` is TrueType. Both drawn without anti-aliasing. | Windows 11 26200 |
| **v86** | Real Windows run in the [v86 emulator](https://copy.sh/v86/) in the browser, its screen read pixel for pixel (exact values, not screenshots of screenshots): "Windows 95" (it has Internet Explorer 4's taskbar, 1px taller than standard; 256 colors), Windows 98 (first edition; 16 colors, so `#DFDFDF` shows as light gray) and Windows 2000 (full color). For what no screenshot shows: the window menu, the scroll arrows, shortcut texts, the check mark, the Taskbar Properties window, the Start menu with small icons. The window menu and scroll arrow numbers are locked in tests (`menus_measure_like_windows` in core/tests/golden.rs, layout.rs's tests). The Taskbar Properties window and the small-icon Start menus were saved as exact PNG files (the emulator's canvas, through the browser) and are compared by `cargo compare-refs` like the screenshots: put them in `v86/` in the reference folder (they are Microsoft's pictures, so they stay out of the repository too). | read 2026-11-07 |
| **Reference PC** | Real Windows installed from the owner's discs and run in QEMU (`tools/vm.ps1`; see decisions.md, "Reference PCs"): Windows 95 "C" (OSR 2.5, the plain 95 shell), Windows 98 first edition and Windows 2000 Professional SP4, all at 800×600 True Color, captured as exact PNGs (including the mouse pointer, which is masked). For the notification area: icons, the clock at different times of day, tooltips, and the speaker, volume control and speaker menu of all three (each PC with a Sound Blaster 16 added). For task buttons: Notepad, a folder, My Computer, My Documents, the Recycle Bin and Control Panel, raised and pressed. Compared by `cargo compare-refs` from `vm/` in the reference folder (Microsoft's pictures: kept out of the repository). | captured 2026-11-08 |
| **derived** | Computed from the values above. | |
| **PROVISIONAL** | In no source. My best guess, to be checked against a real screenshot. | |

**How the screenshots are used.** `cargo compare-refs` (see [core/tests/reference.rs](../core/tests/reference.rs))
draws the same state as each screenshot with our code and compares them pixel for pixel; only
the apps' own icons, a mouse pointer and a tooltip are left out. **All 42 cases match with 0
differing pixels**: the three taskbars; the Windows 95 Start menu alone and with Programs >
Accessories > Multimedia open; the Windows 98 Start menu alone, with Favorites > Channels open
and with Programs > Accessories > Communications open; the Windows 2000 Start menu alone and
with Programs > Accessories open; Windows 95's taskbar, desktop and Start-button right-click
menus; the eight dialogs; and from the v86 emulator, 19 states of the Taskbar Properties
window (Windows 95 and 98: each check box's effect on the preview and the second page; Windows
2000: the same, the focused tab and the Advanced page) and the Start menus of Windows 98 and
2000 with small icons. **From the reference PCs, 69 more**: the notification area of Windows 95
(no icons; the speaker, normal and muted), 98 (one, two and three icons, the speaker among
them) and 2000 (no icons; the speaker, normal and muted) at different times of day, Windows
98's tooltips (the clock's date, an icon's), the volume control of Windows 2000 in six states
and of Windows 95 in five (opened from the Run box and from the speaker; half, full and no
volume; muted; focus on the slider or on Mute) and of Windows 98 in two (from the speaker; then
muted), the speaker menus of Windows 95 and 98, each where its Windows opened it, and the
taskbars of all three with Notepad and folder windows open (20 states: five or six windows
opened one after another, each pressed as it opened, then none pressed; see [Classic icons for
today's windows](#classic-icons-for-todays-windows)), and the Start menu's Settings and Find
(Search) submenus of all three with their icons (23 states: opened by the pointer, then each
entry selected; see [Cascading menus](#cascading-menus)). Later additions (Date/Time
Properties, Start > Documents, [program windows](#program-windows) and their menus) brought
the count to **190 cases, all with 0 differing pixels** (2026-11-09).

## Colors

The names in `code` are RetroBar's resource keys. All of them were confirmed by the screenshots.

| Color | WIN95 | WIN2000 | Source | 98.css says |
|---|---|---|---|---|
| Face (bar and buttons) | `#C0C0C0` | `#D4D0C8` | RetroBar `ButtonFace`; Screenshot | `--surface: #c0c0c0` (agrees) |
| Light (inner top/left of raised buttons; top row of the bar; menus' outer top/left) | `#DFDFDF` | `#D4D0C8` | RetroBar `ButtonLight`; Screenshot S1–S4 (settles the old flagged item 2) | `--button-face: #dfdfdf` (agrees) |
| Highlight (outer top/left; second row of the bar) | `#FFFFFF` | `#FFFFFF` | RetroBar `ButtonHighlight`; **Reference PC** (`vm/<pc>-truecolor-tasks-1`: the bar's second row, the Start button's outer top and left) | `--button-highlight: #ffffff` (agrees) |
| Inner highlight (line across the top inside the active button) | `#FFFFFF` | `#FFFFFF` | RetroBar `ButtonInnerHighlight`; Screenshot S2, S11 | n/a |
| Shadow (inner bottom/right) | `#808080` | `#808080` | RetroBar `ButtonShadow`; **Reference PC** (the Start button's inner bottom and right, `vm/<pc>-truecolor-tasks-1`) | `--button-shadow: #808080` (agrees) |
| Dark shadow (outer bottom/right) | `#000000` | `#404040` | RetroBar `ButtonDarkShadow`; Screenshot | `--window-frame: #0a0a0a` (**differs**) |
| Text | `#000000` | `#000000` | RetroBar `ButtonForeground`; **Reference PC** (the "Start" label, `vm/<pc>-truecolor-tasks-1`) | `--text-color: #222222` (**differs**) |
| Flashing button face; menu selection | `#000080` | `#0A246A` | RetroBar `ButtonFlashingFace`; Screenshot (menu selections) | `--dialog-blue: #000080` (agrees) |
| Flashing button text; selected menu text | `#FFFFFF` | `#FFFFFF` | RetroBar `ButtonFlashingForeground`; **Reference PC** for the selected menu text (Start > Documents selected, `vm/<pc>-truecolor-documents-0`); no capture shows a flashing button | title text `white` (agrees) |
| Clock text | `#000000` | `#000000` | RetroBar `ClockForeground`; **Reference PC** (the clock, `vm/<pc>-truecolor-tasks-1`) | n/a |
| Desktop (Bevel95's own desktop) | `#008080` (Windows 98 too) | `#3A6EA5` | the Reference PCs' desktops as first installed (compare-refs cases `vm-*-desktop-color`) | n/a |
| Start menu banner | a picture: `#808080` with light gray lettering | a picture: dithered black-to-blue gradient, white lettering | Screenshot (see [Pictures](#pictures-banner-icons-flag)) | n/a |

## Bevels

Buttons and menus have a 2px bevel: an outer ring and an inner ring. In every ring the bottom
and right lines own the bottom-left and top-right corner pixels (all screenshots agree;
RetroBar and 98.css do the same).

| Bevel | Outer top/left | Outer bottom/right | Inner top/left | Inner bottom/right | Source |
|---|---|---|---|---|---|
| Raised (Start, task buttons) | Highlight | Dark shadow | Light | Shadow | RetroBar; Screenshot S2, S11 |
| Pressed (Start while its menu is open, the active task) | Dark shadow | Highlight | Shadow | Light | RetroBar; Screenshot S2, S4 |
| Menu window (Start menu, every menu) | Light | Dark shadow | Highlight | Shadow | Screenshot S1–S4, S7 |
| Clock well (1px only) | Shadow | Highlight | n/a | n/a | RetroBar `Tray`; Screenshot S2 |

## The bar

| Value | WIN95 | WIN2000 | Source |
|---|---|---|---|
| Height | 28 | 28 | RetroBar `TaskbarHeight`; Screenshot S2, S11 |
| Top edge | row 0 Light, row 1 Highlight | same | RetroBar; Screenshot |
| Gap above and below the button row | 2 | 2 | RetroBar; Screenshot |
| Button row (Start, tasks, clock well) | y = 4, height 22 | same | derived; Screenshot |

## Start button

| Value | WIN95 | WIN2000 | Source |
|---|---|---|---|
| Gap from the screen's left edge | 2 | 2 | RetroBar; Screenshot |
| Padding inside the bevel (left/right, top/bottom) | 2, 1 | 2, 1 | **Reference PC**: the flag at (6, 579) in every capture of the three, the button at (2, 576) (first RetroBar) |
| Flag | 16×16 | 16×16 | **Reference PC**: cut from the Start buttons, at (6, 579) on the 800×600 screens, in [`core/src/flag.rs`](../core/src/flag.rs) (first RetroBar's `start9x.png`); matches S2 and S11 pixel for pixel |
| Gap between flag and label | 2 | 2 | RetroBar; Screenshot |
| Label | "Start", **bold** | "Start", **bold** | RetroBar; Screenshot |
| Space after the label | 1 | 0 | RetroBar; Screenshot |
| Pressed: contents move | 1 right, 1 down | same | RetroBar; Screenshot S4, S10 |
| **Pressed while the Start menu is open: dotted focus rectangle** | **yes**, 3px in from every edge; every other pixel of its outline (the first one after each corner) swapped with its partner in the 16-color palette, which turns face into black and black into face | **no** | Screenshot S1, S3, S4 (95), S13 (98) and S10 (2000, none) |
| **Resulting size** | **54 × 22** at x = 2 | **55 × 22** at x = 2 | derived; Screenshot S2 (95: x 2–55), S11 (2000: x 2–56) |

## Task buttons

| Value | WIN95 | WIN2000 | Source |
|---|---|---|---|
| Gap between Start and the first button | 4 | 4 | RetroBar; Screenshot S2 |
| Width while there is room | 160 | 160 | RetroBar; Screenshot S2, S11 |
| Gap after each button | 3 | 3 | RetroBar; Screenshot |
| Narrowest before scrolling | **22**: just the icon | 22 | **v86** (Windows 98: 14 icon-only buttons of 22 on a 640 screen; RetroBar says 45: [D10](#discrepancies)) |
| Shrinking | Each slot (button + gap) is 163 while there is room, else every slot gets the same rounded-down share; the pixels left over stay empty at the end. Below 25 per slot: [scroll arrows](#window-menu-and-scroll-arrows). | same | **v86** (Windows 98 and 95: 9 buttons of 94 in 846; RetroBar spreads the leftover pixels: [D11](#discrepancies)) |
| Padding inside the bevel | 2, 1 | 2, 1 | RetroBar; Screenshot |
| Icon, then gap | 16, **2** | 16, **2** | **Screenshot S2, S11** (RetroBar says 3: [D5](#discrepancies)) |
| A window without an icon | its title starts where the icon would be | same | Screenshot S11 ("NetMeeting") |
| Space after the label | 1 | 1 | RetroBar |
| Long titles | cut and end in `...`; a pressed button's bold MS Sans Serif label is measured as GDI measures it, its 1px overhang included, so it is cut one letter sooner ("Untitled - Note..." where the letters alone would allow "Untitled - Notep...") | same (Tahoma's bold has no overhang) | Windows 95's DrawText (see flagged item 5); **Reference PC** (98 taskbar, 4 and 5 windows) |
| **Active** button | pressed bevel; inside it a 2×2 checkerboard (Highlight where x+y is odd, Face elsewhere, counted from the inside top-left of the **first** button: Windows lines the pattern up with its task window, so a pressed button an odd number of pixels further right has it the other way round); a 1px Inner-highlight line across the top; contents 1px lower, not sideways; **bold** label | same | RetroBar; Screenshot S2 and S11 confirm the phase for the first button and the 1px-down-only move (settles old flagged items 3 and 4); **Reference PC** (95, 98 and 2000 taskbars with the second and fourth buttons pressed) shows it follows the first button |
| **Flashing** button | raised bevel, face = flashing face, text = flashing text, regular weight | same | RetroBar `TaskButtonFlashing` |
| First button | x = 60 | x = 61 | derived; Screenshot S2 (95) |
| **Dragged** button (Bevel95's own: no Windows before 7 dragged task buttons) | its look from before the press (raised, or the Active look for the window in front, its checkerboard moving with it); the pressed point stays under the pointer, 1x pixel for 1x pixel; it stops at the row's ends; drawn over the others; it takes the place its middle is over (the line between two places is the middle of the gap between them) | same | ours (PROVISIONAL), `tasks::drag_step` |
| Windows 7's dragged slot | held: it moves once the pointer goes more than 12 pixels sideways at 150% (8 at 100%); then it follows the pointer from where it is, a pinned slot and a running one alike; **it goes past the last slot, along the band's empty part, to the band's end** (its right edge 11 pixels before the language button at 150%; our rule: the end of the slots' room), never left of the first slot nor over Start or the notification area; the pointer off the bar (above it, even 150 pixels) or past the ends, it keeps following along the bar only, no Jump List; let go past the last slot it settles in the last place; drawn over the others | — | Windows 7 at 150%, 2026-12-08 and 2026-12-10, `tasks::drag_step_to`, `bar::seven_drag_end` |
| Sliding buttons | a neighbour whose place changes, the dragged button at its release, every button after Esc: **100 ms**, quick at first and gentle at the end (quadratic ease-out: three quarters of the way at half the time), whole 1x pixels | same | ours (PROVISIONAL), `tasks::SLIDE_MS` |
| Repaint while dragging or sliding | the task area only: at each move of the pointer and at each of the screen's frames (the frame clock, `frame.rs`: DWM's frames, at least 12 ms apart; a 15 ms timer came every 15.5 ms on average, 30 at worst, out of step with the screen), stopped at rest | same | ours, `frame.rs` |

## Notification area and clock

The sunken well on the right: the programs' notification icons, then the clock. Windows 98's
numbers apply to 95 (its well without icons matches them); 2000 has its own.

| Value | WIN95 (and 98) | WIN2000 | Source |
|---|---|---|---|
| Gap to the screen's right edge and to the last task slot | 2 | 2 | RetroBar; Screenshot S2 |
| Border | 1px sunken | same | RetroBar; Screenshot |
| Padding inside the border | 2 | 2 | **Reference PC**: the first icon starts 3 right of the well's left edge in 95 and 98 (1 border + 2), 4 in 2000 (and the 1 in below), `vm/<pc>-truecolor-tray-volume` (first RetroBar) |
| **The clock's part** | **as wide as the widest time of day + 10** (46 + 10 = 56 for "12:00 AM"), the current time **centered** in it, rounded left: it keeps its width all day | **widest + 19** (46 + 19 = 65), centered | **Reference PC**: three times of day each (95: "12:33 AM"; 98: "12:05 AM", "3:15 PM", "7:27 AM"; 2000: "12:22 AM", "8:19 AM", "8:20 AM"); Screenshot S2, S11, S14. Explains the old "9 / 8" and "13 / 13" margins, which only held for those screenshots' times ([D6](#discrepancies)) |
| Where the clock's part starts without icons | 1 in from the padding | flush with the padding | Reference PC; Screenshot S2 |
| Notification icons | 16×16, centered vertically (7 below the bar's top) | same | Screenshot S11, S14 |
| First icon | flush with the padding | 1 in | Reference PC; Screenshot S11, S14 |
| From one icon to the next | **17** | **22** (PROVISIONAL: only one icon seen) | Reference PC (98, two icons) |
| The clock's part after the last icon's step | 2 | 0 | Reference PC; Screenshot S11, S14 |
| Without a clock (Show Clock off) | the icons and the step after the last; no icons and no clock: no well | same | PROVISIONAL |
| New icons | join the **right** end, next to the clock | same (PROVISIONAL) | Reference PC (98: the display settings icon, switched on after Task Scheduler's, came right of it) |
| **Size for "1:49 PM"** without icons | **63 × 22** at x = 575 on a 640px screen | | Screenshot S2 |

**Tooltips** (the clock's date, an icon's text), the same in every look: a 1px Window Frame
border (`#000000`), Info Background (`#FFFFE1`) inside, Info Text (`#000000`) in the bar's font;
the text 2px in from the border at the sides and 1px at the top and bottom, so one line is
17 tall and its text width + 6 wide (Screenshot S10 and S13, whose wrapped lines count their
trailing space; Reference PC). **Where**: at the pointer's x, normally 20 below it; with no room
below (always, over the bar) its bottom edge sits on the top edge of what it describes (an
icon's top; for the clock, 2 rows below the well's top), and it is moved left to end 1px inside
the screen's right edge. Moving the pointer within the clock does not move it (Reference PC,
98). It appears after a double-click time's rest (a fifth of that when another just showed)
and goes after ten.

**The speaker** (Windows' volume icon, shown in its place): one 16×16 picture in 95, 98 and
2000, and the muted one with a red "no" sign (Reference PCs; identical to Screenshot S11; in 95
and 98 its light gray pixels look like the bar's gray). Its tooltip: "Volume". Its right-click
menu, the same in all three: **Open Volume Controls** (bold) and Adjust Audio Properties. Where
the menu opens: Windows 95 puts it on the screen's bottom edge, over the taskbar, as if clicked
at the pointer's x there (its right edge at the pointer near the screen's right edge); Windows
98 and 2000 open it at the pointer, flipped up and left (Reference PCs).

**The volume control** ("sndvol32 /t"), measured on Windows 2000, 95 and 98 (Reference PCs),
from its top-left corner:

| Value | All three | Source |
|---|---|---|
| Window | 81 × 136, raised window edge (outer light and dark shadow, inner white and shadow) | Reference PC |
| Font | **MS Sans Serif** 8pt, regular, even in 2000 (the old dialog font "MS Shell Dlg", not Tahoma) | Reference PC: "M" 9 wide, its underline too |
| "Volume" | centered across the window, its text cell 10 down | Reference PC |
| Wedge | 11 × 66 at (11, 34): white top edge and slope (one column right every 6 rows), shadow right edge | Reference PC |
| Slider | focus outline (30 × 81) at (27, 27); groove 4 × 65 at (37, 35), sunken; thumb 21 × 11 at x 29, raised; the thumb's top travels 54 rows, top = loudest | Reference PC: Home, half, End |
| Mute | 13 × 13 sunken box at (9, 117), white inside, standard check mark 3 in; label at (27, 117), access key M | Reference PC |
| Focus rectangles | slider: dots one pixel after the corner, inverting (white XOR); Mute: dots on the corner, XORed with the face color (black on gray; they gray out the access key's underline where they cross it) | Reference PC |
| Keyboard cues | opened with the mouse: no focus rectangle and no underline until a key is pressed (2000); 95 and 98 always show them | Reference PCs |
| Where it opens | 2000: at the pointer, flipped up and/or left to stay on the screen. 95 and 98: on the screen's bottom edge (over the taskbar), right of the pointer if it fits there, else left of it | Reference PCs: 2000's corner at the pointer; 95's right edge at the pointer (733), 98's left edge at it (710) |

95 and 98 show the same window in their colors, and while it is open their taskbar shows a
**"Volume Control" button** (2000's does not; Bevel95 shows none yet). Esc does not close 98's
(Bevel95's closes in every look, and so does a click on the bar, which never takes the focus).
Behavior that no picture fixes: an arrow key moves 2%, a page (a click beside the thumb, Page
Up/Down) 20%, a wheel notch 6%; Windows 2000's own slider moved more finely.

### Network and battery icons (Bevel95's own, from each Windows' files)

Windows 11 hands out neither icon, so the bar shows its own (`core::status`), leftmost in the
well. Every picture and word below was read out of the Windows files on the reference PCs'
disks (`tools/dev/icons.ps1`, the files in `private/reference/refs/files`; 95's Dial-Up Networking from its
CD, as it was not installed). None of these Windows knew Wi-Fi: the connection icon stands for
whatever connection the PC uses.

| Item | 95 | 98 | 2000 |
|---|---|---|---|
| Connection pictures | RNAAPP.EXE 110 (idle), 111, 112, 113 (both screens lit), 114 (red X) | RNAAPP.EXE 110 to 114 (different pixels from 95's) | NETSHELL.DLL 193 (idle), 192, 191, 190 (both lit), 195 (one computer, red X: "Network cable unplugged") |
| Connection tooltip | "Connected to %s" (RNAAPP string 204) | same | name, then "Speed: %s", "Sent: %s packets", "Received: %s packets" (NETSHELL 2202 to 2206) on separate lines; offline on a cable "Network cable unplugged" (2207) |
| Connection menu | **Status**, Disconnect (RNAAPP menu 100; Disconnect grayed: Bevel95 does not hang up) | same | **Status**, Open Network and Dial-up Connections (NETSHELL menu 15100) |
| Battery pictures | SYSTRAY.EXE 306 (plug), 200 (charging), 300/301/302 (high, medium, low), 304 (unknown) | POWERCFG.CPL 200 (plug), 202 8-bit (plug and battery: charging); batteries from BATMETER.DLL's 16-pixel strip (bitmap 301) | as 98, but charging is STOBJECT.DLL 200 (95's picture) |
| Battery tooltip | "85% remaining", "85% (charging)", "AC power", "Battery remaining: unknown" (SYSTRAY strings) | "1:30 hours (85%) remaining", "15 min (20%) remaining", "85% remaining", " (charging)", "On AC power", "Unknown remaining" (SYSTRAY 1034 to 1050) | the same words (STOBJECT 158 to 163) |
| Battery menu | Adjust Power Properties, Open Battery Meter (95's three check items left out) | Adjust Power Properties, Open Power Meter | same |

What they do: a click on the connection opens Windows 11's own Wi-Fi list
(`ms-availablenetworks:`), a double-click and Status its network status page, Open Network and
Dial-up Connections the Network Connections folder; a double-click on the battery and Open Power
Meter open Windows' battery page, Adjust Power Properties the Power Options panel. The battery
icon shows only on a PC with a battery. High above 66%, medium above 33% (Windows' own battery
flags use these limits).

Bevel95's own choices, PROVISIONAL (no picture or text settles them):
- **Which screen means what**: the back computer lights while sending, the front one while
  receiving (the resource order idle, back, front, both suggests send before receive).
- **When the screens light**: the originals lit at every packet; today's PCs exchange a few
  packets almost every quarter second in the background, so a screen lights only for 16 or more
  packets in 200 ms (`status::ACTIVITY`).
- **"Not connected"** (95 and 98 offline): the dial-up icon simply went away then; Bevel95 keeps
  it (red X) so the Wi-Fi list is always one click away.
- **The 98/2000 batteries' place in their square**: they come from a strip, not from icons;
  centered (3 pixels in). The plug in the same strip is exactly POWERCFG.CPL's icon.
- The connection's name: Windows 11's ("Wi-Fi", "Ethernet"), with the Wi-Fi network's name in
  brackets, where 2000 said "Local Area Connection".

**The battery's percentage beside its icon** (Bevel95's own option, off unless switched on in
Bevel95 Settings' Taskbar page; no classic Windows had it). All numbers are Bevel95's own,
PROVISIONAL, the same in the three looks (`layout::NUMBER_EXTRA`, `NUMBER_PAD`):

| Value | 95, 98 and 2000 |
|---|---|
| Text | the percentage with the sign ("87%", "100%" on AC power); none while Windows does not know it, and none without a battery icon |
| Font, color, baseline | the clock's (`colors.clock_text`, `text.clock_baseline`), in True Color and 16 Colors alike |
| The number's part | as wide as "100%" + 10 (95 and 98: 26 + 10 = 36; 2000: 29 + 10 = 39), so the area keeps its width as the number changes |
| Where the part starts | the icons' gap (95/98: 2, 2000: 0) after the battery icon's step |
| The number in its part | 5 in from the part's left edge, left-aligned |
| What comes after the part | the next icon starts at the part's end; everything right of it, and the clock, keeps its place: the well grows to the left by the gap and the part (95/98: 38, 2000: 39) |
| Pointer and clicks | the part and the gap before it belong to the battery icon (its tooltip, click, double-click, right-click) |

## Quick Launch

Measured on the Reference PCs' True Color captures (`vm/<pc>-truecolor-tasks-<n>`,
`-ql-default-0`, `-ql-kbd-focus-<icon>`, `-ql-pressed-<icon>`, `-ql-hover-<icon>-tooltip`;
the 256- and 16-color captures give the same geometry) and GUIdebook's S14 and S11. 800×600,
the bar from y 572; L = the x of the etched line after Start. Code: `core::quick_launch`
(`layout`), `paint::paint_quick_launch`, `tooltip::place_quick_launch`.

| What | 98 (and the 95 look, by 98's rule) | 2000 |
|---|---|---|
| L (the line after Start) | 58: Start's right edge (`start.right()`) + 2 | 60: + 3 (Start is one wider) |
| Etched lines | shadow column at x, highlight at x+1, the buttons' rows (y 576..597) | same |
| Grip | L+4, 3×18 from y 578: highlight top row and left column, shadow bottom row and right column, face inside | same |
| Buttons | 23×22, x = L+11+23k, y 576..597, touching; the 16×16 icon at +3,+3 | same |
| Under the pointer (or keyboard focus) | a 1px raised edge: highlight top and left, shadow bottom and right (corners as `Framebuffer::frame`) | same |
| Held down | the edge inverted, the icon at +4,+4 | same |
| After the last button | 4 face columns, the second line at L+15+23n, its grip 4 after it | same |
| First task button | L+26+23n (176 with 98's four icons, 155 with 2000's three) | same |
| Task area's right end | 7 before the well (the line 4 before it: x 696/697 with the well at 700) | 6 before the well, no line |
| Tooltip | at the pointer's x, its bottom row on the button's top row - 1 (y 559..575) | one pixel left of the pointer, its bottom row 16 below the bar's top (572..588); 2000's Internet Explorer has a second line (its shortcut's description), growing upward to 559 |
| Tooltip words | "Launch Internet Explorer Browser", "Launch Outlook Express", "Show Desktop" (the shortcuts' file names); Windows Explorer's (Bevel95's own) "Windows Explorer"; the person's shortcuts their file name without the extension | the same, Internet Explorer's with "Finds and displays information and Web sites on the Internet." |

The pictures: True Color cut from the captures (98 cells x 72, 95, 118; 2000 x 74, 97, 120; y
579), 16 colors the files' 4-bit images (0 pixels differ from the 256- and 16-color captures).
Comparison cases `vm-<pc>-quick-launch-<n>` (the whole bar from x 0 to the well, with the windows
of `tasks-<n>`; 98's View Channels cell masked: Bevel95 leaves it out), `-hot-<icon>`,
`-pressed-<icon>` (the pointer masked), `win98-taskbar-quick-launch`, `win2000-taskbar-quick-launch`.

Not measured, Bevel95's own: Windows Explorer's place (after the look's own icons); the 95 look's
band (95 had none: 98's rule on 95's bar).

**Narrower and wider** (brief 70; `vm/<pc>-truecolor-qlsize-*`, private/probes/quick-launch/resize.md;
"line" = the x of the etched line that ends the band; code `quick_launch::layout_shape`,
`paint::overflow_control`):

| What | 98 (and the 95 look) | 2000 |
|---|---|---|
| Narrowest, 4 icons or fewer | all its icons (line = L+15+23n) | same |
| Narrowest, more icons | line = L+131: 4 whole icons, the 5th cut at line-17 | line = L+119: 4 whole icons, 4 face columns, the "»" |
| Icons that do not fit | drawn cut at the edge; seen from L+11 (L+23 with the left arrow) to line-17 (line-5 without the right arrow) | left out: an icon shows only if its button ends at line-17 or before |
| Overflow control | right arrow 12×22 at line-16..line-5; left arrow at L+11..L+22 while scrolled | "»" 12×22 at line-12..line-1 |
| Glyph | ▸ / ◂ black 3×5, 8 rows down, the right one 5 in, the left one 4 in | "»" black 8×5, 2 in and 5 rows down |
| Under the pointer | 1-pixel ring: highlight top and left, shadow right and bottom | same |
| Held down | ring dark shadow (black) top and left, light (DFDFDF) right and bottom; glyph +1,+1; held at the end: grayed (etched, no ring) until the release | ring shadow top and left, highlight right and bottom, glyph +1,+1; also while its list is open |
| Scrolling | one press: the icons move so that icon n starts at L+23 (23n-12), the last press only as far as the last icon ending at line-5; ◂ back one icon | — |
| The drag | the end follows the pointer from the first pixel (98's threshold not measured) | a move under 4 pixels does nothing, then the whole move counts |
| Icons arriving | the band keeps its width | the band grows to its narrowest (L+119), no further |
| The list | — | above the "»", its left edge at the chevron's, its bottom row the row above the chevron; Windows 2000's cascading menu: 3-pixel frame, 20-pixel rows, picture at +5, name at +30, navy under the pointer; as wide as the longest name of all the band's icons + 54 (216 with "Launch Internet Explorer Browser") |

Comparison cases (all exact, the PCs' own programs' cells and the pointer masked):
`vm-win98-ql-size-kept-width-arrow`, `-right-arrow-hot`, `-scrolled-to-end`, `-narrowest`,
`-widened`, `-widened-8`; `vm-win2000-ql-size-chevron`, `-chevron-hot`, `-list`, `-list-row-hot`,
`-line-271`, `-kept-wider`. The bar's menu, the Toolbars
submenu, the band's menu and the icon's menu are as captured (`captures.md`, 2 and 3); 2000's band
menu with Adjust Date/Time and Task Manager... as its capture shows. The menu on an icon is
shortened to Open, Delete (and Properties for the person's shortcuts) in this first pass.
PROVISIONAL: the words "Show Quick Launch" in Bevel95 Settings.

**Quick Launch off** (98 and 2000; `ql-off-0`, `-off-1`, `-off-6`): the line after Start and its
grip stay, the task buttons start at L+11 (98 x 69, 2000 x 71); the task area ends as with the
band (98: 7 before the well and its line 4 before it; 2000: 6 before it). Six windows: 98 buttons
98 wide on a step of 101, 2000 101 on 104. The 95 look's bar has no bands. Cases
`vm-<pc>-quick-launch-off-<n>`.

## Text

| Value | WIN95 | WIN2000 | Source |
|---|---|---|---|
| Font | MS Sans Serif (the bitmap font) | Tahoma | CONTRIBUTING.md; RetroBar |
| Size | 11px per em (8pt at 96 DPI) | 11px | RetroBar; every screenshot's text matches GDI's glyphs exactly |
| Cell height, baseline | 13, 11 | 13, 11 | GDI |
| Bold | GDI's simulated bold of the bitmap font, exactly what Windows 95 did | Tahoma Bold | GDI; Screenshot |
| One glyph differs from today's font | none | Windows 2000's Tahoma bends the tail of `y` one row higher (row 11: `.#...`); the bar uses that shape | Screenshot S12 ("Accessibility", "System Tools", "Synchronize"); applied in [`core/src/text.rs`](../core/src/text.rs) |
| Labels (Start, tasks): baseline row in the 16px content box | 12 | 12 | Screenshot S2, S11 |
| Clock: baseline row in the 16px content box | **13** (1px lower than the labels) | 13 | **Screenshot** S1, S2 (95), S11 (2000) ([D7](#discrepancies)) |
| Characters outside Windows-1252 | Windows' best-fit character in code page 1252 where it has one (452 of U+0100..U+FFFF: U+0141 as `L`, U+2011 as `-`, U+202F as a no-break space), else `?`. Bevel95's own: the round dots U+25CF, U+2B24, U+26AB as the bullet U+2022; invisible marks (U+200B..U+200F, U+202A..U+202E, U+2060..U+2064, U+FE00..U+FE0F, U+FEFF) nothing, 0 wide | same | what Windows 95 showed (it read titles through that conversion); table from WideCharToMultiByte(1252, 0) by `tools/dev/bestfit.ps1`, [`core/src/best_fit.rs`](../core/src/best_fit.rs) |

## Start menu

Measured on Screenshot S1, S3 and S4 (95) and S10 and S12 (2000). The code is
`start_menu` in [`core/src/theme.rs`](../core/src/theme.rs) (`large`) and `MenuStyle::Start` in
[`core/src/paint.rs`](../core/src/paint.rs).

| Value | WIN95 | WIN2000 |
|---|---|---|
| Frame | 3: the menu bevel above, then 1px of face | same |
| Banner | 21px wide, from the frame down to the frame; its picture sits at the bottom, the rest is the picture's top color | same, other picture |
| Items | 32 tall, from the banner's right edge to the frame | same |
| Icon (32×32) | 6px into the item, top of the item | **2px** into the item |
| Label | 6px after the icon (44 into the item); its 13-row cell centered, **an odd spare row below** | **9px** after the icon (43 into the item); **an odd spare row above** |
| Selection | the whole item, selection color; label and arrow white | same |
| Submenu arrow | 4×7 triangle; its right edge 6px from the item's; top (item height − 9) / 2 | right edge **5px** from the item's; top (item height − **7**) / 2 |
| Separator | 9 tall; shadow line on row 2, highlight on row 3; full item width | **8** tall; lines on rows 3 and 4; **2px** short at both ends. The one under Windows Update is 1 row taller (an extra row above the line). |
| Access keys | always underlined | underlined only when the menu was opened from the keyboard (or once a key is used) |
| Width | 3 + 21 + 44 + longest label + **31** + 3 | 3 + 21 + 43 + longest label + **25** + 3 |
| Position | left edge = the Start button's; bottom edge directly on top of the button (over the bar's top 4 rows) | same |
| Entries | Programs, Documents, Settings, Find, Help, Run..., ―, Shut Down... | Windows Update, ―, Programs, Documents, Settings, Search, Help, Run..., ―, Log Off *name*..., Shut Down... |

## Cascading menus

The menus that open from the Start menu (Programs and its folders, Documents, Settings,
Find/Search), with 16×16 icons. A task button's list of windows uses the same look. Measured
on Screenshot S3 (95) and S12 (2000); Settings and Find on the Reference PCs (which have no
network, so Find has no "Computer..."), 23 compare-refs cases (`vm-<era>-settings-*`,
`-find-*`, `-search-*`), icons included.

| Value | WIN95 | WIN2000 |
|---|---|---|
| Frame | 3 | 3 |
| Items | **22** tall | **20** tall |
| Selection | the item minus **1 row at the top and bottom** (20 rows), selection color | the whole item |
| Icon (16×16) | 6px into the item, centered (3 rows down) | 2px into the item, centered (2 rows down) |
| Label | 6px after the icon (28 into the item); cell centered, spare row below | 9px after the icon (27 into the item); spare row above |
| Submenu arrow | as in the Start menu | as in the Start menu |
| Width | 3 + 28 + longest label + **25** + 3, the label measured as its raw text: an access key's "&" counts as a letter (6px), so Settings and Find are 6px wider than their labels need | 3 + 27 + longest label + **21** + 3 |
| Settings | Control Panel, Printers, Taskbar... | Control Panel, ―, Network and Dial-up Connections, Printers, Taskbar & Start Menu... |
| Find (2000: Search) | Files or Folders... | For Files or Folders..., On the **I**nternet... (For People... left out: no counterpart today) |
| Longest label | 300px (longer window titles end in "...") | same (our choice: no screenshot has one) |
| Too many entries for the screen | more columns to the right, each as wide as the widest entry | same (PROVISIONAL: no screenshot shows it) |
| Empty folder | one grayed "(Empty)" entry | same (PROVISIONAL: from memory) |
| Folder icon | the classic "program group" icon | the 2000 one |

**Documents** (read on the Reference PCs after opening zebra, apple and mango, in that order,
from Explorer; five compare-refs cases `<era>-documents*`, 0 differing pixels, the documents'
own icons masked): at most the 15 most recent documents, named as Explorer names them (known
extensions hidden by default). Windows 95: by name, ignoring case; no other entry. Windows 98:
"My Documents", a line, then the documents in the order they were first opened (oldest
first); with none, nothing under the line. Windows 2000: "My Documents", a line, then by name;
with none, a grayed "(Empty)"; the menu has one face row more under its last entry than
2000's other menus. "My Documents"' icon is the shell's own (`icons::my_documents`), a few
colors off the window's picture. Documents opened from the Run box did not appear on 98 (only
those opened from Explorer); Bevel95 lists what Windows 11 records, less its app links (screen
clips, Game Bar), Control Panel pages and folders, which these Windows never listed.

### A menu longer than the screen (brief 91)

Measured on the Reference PCs (`private/probes/start-long/survey.md`, part 1; captures
`<pc>-truecolor-startlong-*`). Lengths are 1× pixels of the look's screen.

| | Windows 95 | Windows 98 | Windows 2000 |
|---|---|---|---|
| Too many entries | further columns | one scrolling column | further columns; scrolls with "Scroll the Programs menu" on (Favorites always) |
| Rows (cascade rows 22 / 20 / 20) | as many as fit the screen: 27 at 600, 21 at 480 | the screen's whole height, y 0..h | 29 at 600, 23 at 480 |
| Between columns | a pixel of the face, the etched pair (808080, FFFFFF) from the inner top to the inner bottom, a pixel of the face (50 entries at 800x600: entries x 163..289, line 291, entries from 294; compared exactly) | | the same pair (lines at 384 and 517 with 59 entries) |
| Column width | each its own widest entry (as a one-column menu's width) | | 130, 129, 126 measured with 59 entries: no rule found; Bevel95 gives each the menu's widest (PROVISIONAL) |
| Wider than the screen | moved to the screen's left edge; where even that does not fit: scrolls (the owner's decision; the PC ran off) | | never moved; where it would run off: scrolls (PROVISIONAL) |
| Strips | (when it scrolls: 98's) | 12 rows inside the frame; up arrow 1, 3, 5 wide from 3 rows under the inner top; down arrow 5, 3, 1 ending 3 rows above the inner bottom; arrow x = inner left + (inner width − 6) / 2; under the pointer sunken (000000 top and left, DFDFDF bottom and right), no arrow; a strip only where there is more | flat always, the arrow stays; the down arrow ends 2 rows above the inner bottom |
| At the end | | the bottom strip goes, the last entry reaches the inner bottom (no padding) | the same |
| Pace | | first step 150 ms (measured 100..200), then one entry every 300 ms | 20 px every 60 ms, the last a part step |
| Scrolled rows | | rows are not moved by the top strip: it covers the part of a row under it | the same |
| Where entries end (brief 92) | | at the inner bottom, the frame's 3 rows under it | one row lower: entries reach the row just above the 2 px bottom border (the flat strip's last row; found by the cases at the end, which were 1 row off) |
| The Start menu itself too tall (brief 92) | PROVISIONAL: scrolls as 98's does (no PC measured) | scrolls within the room above the Start button and ends on top of it, the button showing (brief 94); the **banner stays fixed** and only the entries' part moves; the strips span the entries' part only (capture `win98-truecolor-startdrag-800x600-startmenu-with-dropped-msdosprompt-on-top-scrolls.png`: menu at (2, 229), 168×347; banner x 5..25; bottom strip x 26..166, y 561..572; arrow x 93..97, rows 567..569) | PROVISIONAL: as 98's |

Compared exactly: Windows 98's 37 entries at 800x600 scrolled to the top, Windows 95's 50 entries
at 800x600 in two columns (`own-win98-long-programs-37`, `own-win95-long-programs-50`; the
pictures masked, and 95's pointer). Since brief 92 also: 98's end states (the long Programs
menu scrolled to the end), 95 at 640x480 with 80 entries (three columns), 2000 with "Scroll
the Programs menu" on (top and end), and 98's Start menu scrolling (`own-win98-start-scrolls`;
the PC's Start button masked). 2000's columns are not compared: two ideas for its widths were
tried and neither matched (see the column-width row).

## Windows' own menus

Text menus as Windows itself draws them: the bar's right-click menu with its Bevel95 submenu (and
in it the Theme and Size submenus), and a task button's right-click menu. Windows 95 measured on Screenshot S6, S7 and S8
(the taskbar's, the desktop's and the Start button's right-click menus) and on **v86** (the
window menu of Windows 95 and 98, Windows 98 Notepad's Edit menu); Windows 98 measured the same.
**Windows 2000** measured on the **Reference PC** (its taskbar's right-click menu and the
speaker's): labels, items, arrows, separators. Its texts are not compared pixel for pixel,
because that Windows 2000's Tahoma differs from today's in a few letters' widths
([D16](#discrepancies)); what depends on them is PROVISIONAL.

| Value | WIN95 (and 98) | WIN2000 |
|---|---|---|
| Frame | 3 | 3 |
| Items | **17** tall | 17 (Reference PC) |
| Label | 21px into the item; text cell 1 row below the item's top | **17**; 1 row below (Reference PC) |
| Space after the longest label | 21 (holds the arrow) | 21 (PROVISIONAL: fits the taskbar menu with today's Tahoma) |
| Shortcut text ("Alt+F4", after a tab in the label) | starts **8** after the longest label; **19** follow the widest shortcut text, measured in the regular font even when drawn bold (v86: Windows 95's window menu 21 + 43 + 8 + 30 + 19 = 121 wide; 98 Notepad's Edit menu 21 + 55 + 8 + 28 + 19 = 131) | same |
| Default entry | **bold**, label and shortcut text; widths measured in its own font (Screenshot S8: "Open"; v86: "Close") | same |
| Access-key underline under bold text | **1px longer** than the character: GDI's overhang for the bold it makes up from MS Sans Serif (Screenshot S8, v86); Tahoma has a real bold, so none (today's GDI no longer adds it either: [GDI test](../platform/winkit/src/font.rs)) | none |
| Bold label's width | the same overhang counts: a menu whose widest label is bold is **1px wider** (Reference PCs: Windows 95's and 98's speaker menus, 174 wide) | none (real bold) |
| Selection | the whole item | same |
| Grayed-out entry | **etched**: a white copy 1px down-right under the gray, the label's underline and a picture too (Reference PCs in True Color: Minesweeper's window menu on 95, Calculator's Edit > Paste and window menu on 98). With 16 or 256 colors Windows drew them plain gray (v86: Windows 98 Notepad's Cut, Copy, Paste, Delete), which is what Bevel95 drew before | etched (Reference PC: Cascade Windows, Tile...) |
| Grayed-out and highlighted | gray on the selection color (v86: "Restore" in the window menu); the arrow keys highlight grayed entries too | same |
| Submenu arrow | right edge 6px from the item's; top (17 − 9) / 2 = 4 | same (Reference PC: Toolbars) |
| Separator | 9 tall; lines on rows 3 and 4; full width in 95 (Reference PC: Minesweeper's Game menu); in **98, 1 short of each end** (Reference PC: Calculator's window menu) | lines **1 short of each end** (Reference PC) |
| Window menu's shortcut column (with pictures) | as if labels came 17 after 21 (v86, 98) | kept at 17 + 21 = 38 (PROVISIONAL) |
| Access keys | always underlined | only when opened from the keyboard |
| Check mark | 7×7, its left edge 6px into the item, centered vertically (v86: Windows 98 Notepad's "Word Wrap"; Reference PC: Minesweeper's Game menu on 95) | **4px** into the item (Reference PC: Minesweeper's Game menu) |
| Option bullet | 5×5, centered in the first 21px (PROVISIONAL shape) | same |
| Position | at the click, flipped up and/or left to stay on the screen | |

### A text field's menu (brief 95)

The edit box's right-click menu, as Windows' own popup menu draws it (survey part 3; compared
exactly: the six `own-win*-field-menu-*` cases).

| | Windows 95 | Windows 98 | Windows 2000 |
|---|---|---|---|
| Entries | as 98 (PROVISIONAL: no capture) | &Undo, —, Cu&t, &Copy, &Paste, &Delete, —, Select &All | the same |
| Size (Run box, part selected) | | 92 × 126 | 87 × 126 |
| Grey | | Undo: nothing to undo; Cut, Copy, Delete: nothing selected; Paste: no text on the clipboard; Select All: everything selected | the same; once the grey Undo had no dotted access-key underline (masked, not understood) |
| Access keys | always | always | by the keyboard only (Shift+F10); none by the mouse |
| Place | | at the pointer | the same; Shift+F10: at the field's middle (x + (w+1)/2, y + h/2), upward when there is no room below (the Run box's: 191, 355 to 277, 480) |
| Selection in the field | | the menu's highlight colors behind the selected letters | the same |

## Window menu and scroll arrows

**Right-click on a task button** (Windows' own menu style, above). For a button with one window:
that window's own menu, as Windows 95, 98 and 2000 show it (v86); for a button with several
windows (grouping came with Windows XP): XP's group menu, drawn the same way.

| Value | WIN95 | WIN98 | WIN2000 |
|---|---|---|---|
| Entries | &Restore, &Move, &Size, Mi&nimize, Ma&ximize, separator, &Close Alt+F4 | same | same |
| Grayed out (Windows' own rule) | Restore unless minimized or maximized; Move when maximized; Size unless a normal window with a sizing border; Minimize/Maximize without that box or when already so; Close for windows that forbid it | same | same |
| Bold (default) | Restore for a minimized window, else Close (as RetroBar and Windows XP) | same | same |
| Pictures | **none** (v86) | Restore, Minimize, Maximize, Close glyphs (v86): Restore 10×9 at (4, 4), Minimize 7×2 at (5, 11), Maximize 10×10 at (4, 3), Close 9×9 at (5, 4), from the item's top-left; in the label's color, gray when grayed out | as 98 (PROVISIONAL) |
| Labels in a menu with pictures | — | start **17** into the item, but the shortcut column leaves room as if they started 17 after the usual 21 (v86: 144 wide, "Alt+F4" 89 into the item) | as 98 (PROVISIONAL) |
| Group menu | &Cascade, Tile &Horizontally, Tile &Vertically, separator, Mi&nimize Group, separator, &Close Group (PROVISIONAL: Windows XP's entries from memory) | same | same |

**Scroll arrows**, when the buttons do not fit even at 22 wide (Windows 98, v86):

| Value | All looks | Source |
|---|---|---|
| Where | flush with the right end of the task area (98: 4px before the tray's etched line, which our bar does not have) | v86 (98 and 95) |
| Size | 16 wide; the row's height split in two: up 11, down 11 (rows of 23, as in the emulated 95: 11 and 12) | v86 |
| Buttons per row | as many 25px slots as fit before the arrows; rows are paged, the first always full | v86 (98: 14 of 22 on 640; 95: 33 on 1024) |
| Look | Windows' scroll-arrow button (DrawFrameControl): outer light and dark shadow, inner white and shadow (not a push button, whose white is outside); a 3×2 black triangle: up tip at (7, 4), base (6–8, 5); down base (6–8, 5), tip (7, 6) | v86 (98); Windows 11's DrawFrameControl draws the same at 16×11 |
| Grayed at the first or last row | no: Windows 98 drew both arrows black on the first row | v86 |
| Pushed | sunken (shadow and white outside, dark shadow and light inside), arrow 1px down-right | DrawFrameControl (PROVISIONAL: not seen on 98) |
| Clicking | acts as the button goes down, like Windows' up-down control; another window coming to the front shows its button's row | PROVISIONAL (not seen on 98) |

## Submenu placement

| Value | WIN95 | WIN2000 | Source |
|---|---|---|---|
| Horizontal | 6px over the parent menu's right edge (both 3px frames overlap) | same | Screenshot S3, S6, S12 (every cascade) |
| Vertical | the submenu's first item level with the entry (its frame 3px above) | same | Screenshot |
| No room below | opens upward (bottom level with the entry's bottom); if that does not fit either, moves up to end at the screen's bottom edge | moves up just enough, ending 1px above the screen's bottom edge | Screenshot S6 (95, "New"), S3 (95, Accessories), S12 (2000, Accessories) |
| No room to the right | opens to the left, overlapping the same 6px | same | PROVISIONAL |

## Dialogs

Run, Shut Down Windows and (Windows 2000) Log Off Windows, measured on the dialog
screenshots D1–D5 below; all five match them with 0 differing pixels (Windows 98's dialogs
are in [its own section](#windows-98)). The code is [`core/src/dialog.rs`](../core/src/dialog.rs).

| Value | WIN95 | WIN2000 |
|---|---|---|
| Frame | 3: Light/Dark, Highlight/Shadow, then 1px face (the menu bevel) | same colors of 2000 |
| Title bar | 18 tall at (3, 3), solid `#000080` | Gradient `#0A246A` → `#A6CAF0` up to the "?" button or 2px before a lone "X", with the end color under the buttons. Bevel95 uses 32 fractional bits for the per-column step to match the captured colors |
| Title | bold, white, 2px in from the bar's corner | Tahoma Bold |
| Title buttons | 16×14 raised, 5px from the top; "X" 21px from the dialog's right edge, "?" 18px left of it; glyphs in black | same |
| Push buttons | 75 or 78 × 23, raised; the default one has a 1px black frame around it; label centered (spare pixel to the right, text cell 1 row above center); disabled: the label etched (white 1px down-right under gray); focus: dotted rectangle 4px inside | same |
| Pushed button | a 1px shadow frame, label 1px down-right (PROVISIONAL: no screenshot) | same |
| Text field (Run) | sunken 2px (Shadow/Highlight, Dark/Light), white; text and the 1×13 caret 1px in | text 4px in |
| Drop-down button | 16×17 inside the field's right end, window bevel, 7×4 arrow 4px in and 6px down | same |
| Option buttons (95 Shut Down) | 12×12 pictures (on/off), label 17px right; the focus rectangle runs 1px around the label (2px more below) | (none) |
| Choice list (2000 Shut Down) | (none) | the chosen entry in the selection color while it has the focus, text 1px in; the open list is PROVISIONAL (white, 1px black frame, 13-row entries) |
| Underlines and focus rectangles | always | only after the keyboard is used |
| Run | 347×163; icon (14, 40); text (57, 40); "Open:" (14, 85); field (57, 82, 275×21); OK, Cancel, Browse... at y = 124, x = 96, 177, 258 | 347×179; same, buttons at y = 136 |
| Shut Down | 347×222; text (60, 40); options at (61, 65 + 21·i); Yes, No, Help at y = 183, x = 87, 171, 255 (78 wide) | 417×269; banner (3, 22, 411×77); icon (23, 110); question and explanation at x = 69; list (69, 132, 260×21); OK, Cancel, Help at y = 232, x = 167, 248, 329 |
| Log Off | (Windows 95 logs off from Shut Down) | 288×123; icon (23, 40); text (77, 46); Yes, No at y = 84, x = 77 and 152 (65 wide) |
| Position | Run: lower left, 12px from the screen's edge and above the bar (PROVISIONAL); Shut Down and Log Off: centered on the screen (Toasty Tech) | same |
| Shut Down dims the screen | every other 1× pixel black (where x + y is odd), the bar included | same |

## Program windows

A program's own window: frame, title bar with the program's picture and the Minimize, Maximize
and Close buttons, and the menu bar. Measured on the **Reference PCs** in True Color: the real
Minesweeper on Windows 95, 98 and 2000 and Calculator on Windows 98 (measured first: 98's
Games were installed later the same day), each in front, behind another window, with a menu
title chosen by the keyboard and with a menu open. The geometry is the same in all three;
colors and the way a title shows differ. The window chrome and menu comparisons include
the 146×129 Windows 2000 system menu, which matches with 0 differing pixels. The code is
[`core/src/window.rs`](../core/src/window.rs); the dialogs' frames and title bars use it too.

| Value | WIN95 | WIN98 | WIN2000 |
|---|---|---|---|
| Frame | 3: Light/Dark shadow, Highlight/Shadow, 1px face | same | same, 2000's colors |
| Title bar | 18 rows at (3, 3); one face row below it | same | same |
| Menu bar | 18 rows at y = 22, from x = 3; one face row below; the contents start at (3, 41). A window is its contents + (6, 44) | same | same |
| Program's picture | 16×16 at the title bar's corner + (2, 1) | same | same |
| Title | bold, 20px after the title bar's left end (2px after the picture's part), 2 rows down | same | Tahoma Bold |
| Buttons | 16×14, 5 rows from the window's top: Close 21 from the right edge, Maximize 18 left of it, Minimize against Maximize. Raised like the dialogs' "X" | same | same |
| Glyphs (from the button's corner) | Minimize 6×2 at (4, 9); Maximize a 9×9 box with a 2-row top at (3, 2); Close the dialogs' "X" | same | same |
| Maximize of a window that cannot grow | grayed out: gray glyph over a white copy 1px down-right | same | same |
| Title bar, in front | `#000080`, title white | gradient `#000080` → `#1084D0`, starting after the picture's part (18px) and ending 2px before Minimize ([the rule](#windows-98)) | Gradient `#0A246A` → `#A6CAF0` over the same span, using the dialog painter's per-column step |
| Title bar, behind | `#808080`, title `#C0C0C0` | gradient `#808080` → `#B5B5B5`, title `#C0C0C0` | gradient `#808080` → `#C0C0C0`, title `#D4D0C8` |
| Menu titles | side by side from x = 3, each its label + 12 wide (6 each side), 18 tall; label cell 2 rows down | same | same |
| Title chosen (Alt, arrows) or its menu open | filled with the selection color, text white | sunken 1px frame (Shadow/Highlight), text 1px down-right | as 98 |
| Pointer on a title | nothing | nothing | raised 1px frame (Highlight/Shadow) |
| Titles of a window behind | black | `#808080` | `#808080` |
| Access keys underlined | always | always | only after Alt is used |
| Drop-down menu | [Windows' own menu](#windows-own-menus); its corner at (title's left edge, 40): right under the bar | same | same |
| Window menu (Alt+Space, the picture) | Corner at (3, 21), under the title bar's left end | Same | Same position. The 146×129 menu uses 20px rows for items with system bitmaps, 17px plain rows and a 9px separator |
| Buttons held down | sunken, glyph 1px down-right (PROVISIONAL: not captured) | same | same |

## Minesweeper

In Explorer, Minesweeper uses the 16×16 and 32×32 mine from Windows 95's WINMINE.
Bevel95 uses its own silver beveled B at those sizes and the viewer uses Windows 95's Help
icon. For these three executables, the 48×48 frame
enlarges the 16×16 pixels threefold. The 64×64 and 256×256 frames enlarge the 32×32
artwork by two and eight respectively.

The True Color captures in `private/reference/refs/vm/{win95,win98,win2000}-truecolor-mine-*.png`
show the board at 1×. The client begins at (3, 41) inside the window. In the table,
W and H count squares. All other measurements are in pixels.

| Measurement | Windows 95 and 98 | Windows 2000 |
|---|---|---|
| Whole window after a level change | (16W + 30) × (16H + 111) | (16W + 26) × (16H + 107) |
| Beginner window | 160×239 at launch, 158×239 when switching back to Beginner, both with an 8×8 field | 170×251 with a 9×9 field |
| Intermediate / Expert window | 286×367 / 510×367 | 282×363 / 506×363 |
| Board surround | Light gray with a white top and left edge and a dark gray bottom and right edge | Light gray even though the surrounding window uses the Windows 2000 face color |
| Counter panel | At client (9, 9), (16W + 6) × 37, with a 2px sunken bevel | Same |
| Counter wells | 41×25 at client (16, 15) and (16W − 35, 15). Three 13×23 digits fill each black display | Same |
| Face button | 26×26 centered in the panel, including its 1px border | Same footprint |
| Field frame | At client (9, 52), (16W + 6) × (16H + 6), with a 3px sunken bevel | Same |
| First square | 16×16 at client (12, 55), or window (15, 96) | Same |
| Raised square | 1px white top and left, gray and black bottom and right | 2px white top and left, 2px gray bottom and right, diagonal corners |
| Custom Field dialog | 237×136, opens at window (27, 67) | 201×163 at window (3, 41) |
| Scores dialog | **Best Times**, 330×179 at window (27, 67), with the group labeled **Fastest Mine Sweepers** | **Fastest Mine Sweepers**, 261×147 at window (3, 87) |

The shared sizes are Intermediate (16×16 with 40 mines) and Expert (30×16 with 99).
The captures also show a held square, an open number, a flag, a question mark, a loss,
the Game and Help menus, and the Custom Field and scores dialogs. The geometry and mouse
hit testing use the same rectangles. See [board.rs](../core/src/minefield/board.rs).

The tile, counter and face strips come from each edition's WINMINE bitmap resources
410/411, 420/421 and 430/431. Windows 95 and 98 share their color strips. Windows 2000
has different color faces and tiles. All three share the digits and monochrome artwork.
The Color menu switches the board to the matching monochrome strips.

The Custom Field and scores dialogs match the six reference windows pixel for pixel.
Windows 2000 uses MS Sans Serif 8pt for their controls and Tahoma Bold for the titles.
The new-record name prompt has a **Congratulations** title on Windows 95 and 98 and
opens without a title bar on Windows 2000.

The reference suite matches 55 game, menu and dialog captures with zero differing pixels
in the compared regions. The game checks replay held squares, opened
squares, flags, question marks and losses. They omit guest mouse pointers, registration
text and Windows 95/98 resource-heap values. Each About memory line is checked using the
guest's measured value.

## Solitaire

Measurements are at 1× in the True Color reference guests. The dealt hands and the
opening card back can differ from game to game.

| Measurement | Windows 95 and 98 | Windows 2000 |
|---|---|---|
| Initial window | 597×434 | 593×430 |
| Card face | 71×96 | 71×96 |
| Initial play area including the 17px status bar | 585×384 | 585×384 |
| Options | 342×217 | 207×189 |
| Select Card Back | 351×259 | 273×207 |

In the initial layout the deck starts at (11, 5) within the play area. The seven
columns begin at y = 107 and are 82 pixels apart. In a column, the next covered card
starts 3 pixels below the last one and the next face-up card starts 15 pixels below.
In Draw Three, each card in a packet starts 14 pixels to the right and 1 pixel down.
The four suit stacks line up with the rightmost four columns.

The native opening window matched in all three looks at 1× after substituting the
seeded deal's card faces and back into each reference screenshot using the original
CARDS.DLL artwork. The first draw matched throughout the window above the changing
status strip. A 2× capture also reproduced the 1× pixels in 2×2 blocks.

The Deck picker has two rows of six backs. All 36 thumbnails in the three native
dialog windows matched the reference guests. The Options dialog calls the Vegas balance
setting **Keep score** in Windows 95/98 and **Cumulative Score** in Windows 2000.
The 95/98 Help menu has **Help Topics** and **About Solitaire**. Windows 2000 shows
**Contents**, **Search for Help on...**, **How to Use Help** and **About Solitaire**.
The complete Windows 95 opening topic picker matched all 434×428 pixels. Windows
98's 525×450 Solitaire Help opening window matched the guest across its title,
toolbar, Contents tree, splitter and frame. The authored welcome text differed in
5,116 pixels and its scrollbar in another 127 pixels.
The Windows 2000 opening comparison differed in 2,736 article-text pixels. The frame,
toolbar and navigation matched across the full 550×450 window.

The 52 Solitaire reference comparisons cover 36 game and dialog views, four Windows
98 keyboard states, three Help opening windows, two Windows 95 articles and seven
sheets of original artwork. Those sheets include all 52 faces in normal and selected
colors, the 12 backs, three empty-pile markers and 14 animation frames. The four
comparisons with authored Help text account for differences in words and wrapping.

## Calculator

Measured at 1× on the three Reference PCs in True Color (`private/probes/calc/measurements.txt`,
the captures `private/reference/refs/vm/<pc>-truecolor-calc-*.png`). Positions are in the client area, which
starts at (3, 41) in the window, under the menu bar.

| Standard view | Windows 95 | Windows 98 | Windows 2000 |
|---|---|---|---|
| Window (client) | 276×272 (270×228) | 260×252 (254×208) | 260×252 (254×208) |
| Display (sunken 2 px, white) | (11, 20) 249×26 | (8, 0) 239×26 | (8, 0) 239×26 |
| Display text ends | 8 left of the display's edge | 2 left | 2 left, after a space (numbers only) |
| Memory box ("M" pen) | (11, 52) 36×26 (+13, +7) | (12, 39) 27×26 (+10, +6) | as 98 |
| Buttons | 36×28; columns 11, 63, 103, 143, 183, 223; rows 86, 120, 154, 188 | 36×29; columns 8, 54, 93, 132, 171, 210; rows 73, 106, 138, 171 | as 98 |
| Top row | Back 104, CE 157, C 210; 49×28 at y 52 | Backspace 54 (63 wide), CE 120 (62), C 185 (62); 29 tall at y 37 | as 98 |
| Captions | bold 10-point, cut from the capture (bevel-art's `calculator.rs`, looked up by `captions95.rs`) | MS Sans Serif 8, centered | MS Sans Serif 8 (not Tahoma), centered |
| Raised edges (outer, inner) | white / 3D light, shadow / black | 3D light / white, shadow / black | as 98 in 2000's colors |
| Pushed in | black / shadow, 3D light / white; caption 1 right, 2 down | shadow / black, 3D light / white; caption still | as 98 |

Caption colors: 95 digits, +/- and . blue (0000FF), / * - + = red, sqrt % 1/x navy (000080),
MC MR MS M+ red, Back CE C maroon (800000). 98 and 2000: digits, +/-, ., sqrt, %, 1/x blue, the
rest red. Windows 95 draws an etched line (808080 over FFFFFF) across the client at y 5 and 6.
Windows 98 paints face color over the bottom-left 4×5 pixels of M+ until a button is first
pushed (by the mouse or a key's flash): the rule that fits all of 98's captures.
No button ever shows a focus rectangle. A key flashes its button pushed in (about 150 ms after
the key it is down, by 250 ms up); the display changes as it comes up (Bevel95: 4 ticks of
50 ms).

Menus: the option bullet of 98's and 2000's View menu is 6×6 (`.####.` over four full rows),
centered in the check column; Windows 2000's Calculator underlines the access key of a grayed-out
entry with every other pixel (Edit > Paste with an empty clipboard; the window menu and Solitaire's
menus underline solid). View: 95 **Scientific**, **Standard**
(check mark); 98 **Standard**, **Scientific** (bullet); 2000 adds a separator and **D&igit
grouping** (its access key is the i). About Calculator is the shell's About box 33 right of and 74
below the window's corner; 95's credit wraps onto two lines (Developed for Microsoft / by Kraig
Brockschmidt), 98 and 2000 pass none.

The 64 Calculator comparisons (`BEVEL95_CASE=calculator`) all match to 0 pixels; masked are
the guests' mouse pointers (11×19, 2000's 17×25), Windows 95's key-flash capture's 8 button
(caught mid-repaint), and About's registration and resource lines as in Minesweeper's.

| Scientific view | Windows 95 | Windows 98 | Windows 2000 |
|---|---|---|---|
| Window (client) | 501×340 (495×296) | 480×309 (474×265) | as 98 |
| Display | (246, 16) 237×26; text 5 from its edge, 1 row lower than Standard | (216, 0) 249×26 | (8, 0) 458×26 |
| Groups (etched, no title) | bases (11, 55) 259×28, angles (276, 55) 207×28, Inv/Hyp (11, 88) 127×27 | (8, 29) 242×27, (251, 29) 215×27, (8, 61) 123×27 | (8, 29) 212×27, (221, 29) 245×27, (8, 61) 126×27 |
| Option buttons (circle, label pen +17) | y 63: Hex 21, Dec 82, Oct 144, Bin 202; Deg 286, Rad 352, Grad 421 (Dword Word Byte the same) | y 35: 13, 75, 136, 195; Degrees 258, Radians 324, Gradients 393 | y 35: 13, 63, 112, 162; Degrees 226, Radians 307, Grads 388; Qword 226, Dword 286, Word 346, Byte 406 |
| Check boxes (label pen +18) | y 95: Inv 21, Hyp 81 | y 68: 12, 74 | as 98 |
| Parentheses box, memory box | (143, 88) 36×27, (195, 88) 36×27 ("M" pen +12, +6) | (140, 62) 27×26, (189, 62) 27×26 | as 98 |
| Buttons | 36×28; columns 11, 63, 103, 143, 195, 247, 287, 327, 367, 407, 447; rows 122, 156, 190, 224, 258; Back/CE/C 49 wide at 328, 381, 434, y 88 | 36×29; columns 8, 57, 96, 135, 185, 234, 273, 312, 351, 390, 429; rows 98, 130, 163, 195, 228; Backspace/CE/C 65 wide at 266, 333, 401, y 62 | as 98 |

The columns: Sta Ave Sum s Dat | F-E dms sin cos tan | ( Exp x^y x^3 x^2 | ) ln log n! 1/x | MC
MR MS M+ PI (pi) | 7 4 1 0 A | 8 5 2 +/- B | 9 6 3 . C | / * - + D | Mod Or Lsh = E | And Xor Not
Int F. Colors: 95 Sta–Dat, PI, A–F navy, F-E…1/x purple (800080), Mod…Int red; 98 and 2000 F-E…1/x
magenta (FF00FF), Sta–Dat, pi, A–F blue, Mod…Int red, a grayed caption 808080 without etching. The
"(=n" text is centered in its box (pen y +6). 95's Scientific captions are cut from its capture like
the Standard ones. While an error shows, 95 and 98 draw the option buttons and check boxes switched
off (face inside, the dot in shadow, labels etched). Windows 98 paints over Dat's bottom-left corner
as over M+'s.

Statistics Box: 225×165 at screen (120, 130); list (8, 27) 210×56 (sunken 2 px, 13-pixel lines,
text pen +2, 95 +5; the chosen line in the menu highlight), RET LOAD CD CAD 42×23 at x 9, 63, 117,
171, y 116 (RET framed as the default), "n=N" centered at y 146 (one pixel left of center). Its
picture: 95 and 98 one, 2000 another (`stats.rs`); 2000 has "?" beside the X.

## Help viewer

Windows 95 uses a WinHelp topic picker with Contents, Index and Find. Choosing a topic opens
a separate article view. Windows 98 and 2000 use the HTML Help layout, with a toolbar across
the top, navigation tabs on the left and a topic on the right. Bevel95 draws both interfaces
from the app-supplied catalog. Its game articles have authored text, so their line breaks
and scrolling can differ from the original documents.

| Edition | Minesweeper Help opens to | Game topics |
|---|---|---|
| Windows 95 | WinHelp's topic picker | How to play Minesweeper, Strategy and Tips |
| Windows 98 | Welcome to Help, with a flat contents list | The object of Minesweeper, Playing Minesweeper, Strategies and tips |
| Windows 2000 | Minesweeper overview, with a Minesweeper book in the contents tree | Overview, Play Minesweeper, Customize the playing field, Strategies and tips |

On Windows 2000, **Search for Help on...** opens the keyword index. **Using Help** opens
a separate authored book about navigating the viewer. Windows 98's **About this Help book**
link describes the Bevel95 guide. Web Help uses locally written support topics for the
old online destinations.

At 1× the Windows 95 picker is 434×428. The two games use the same WinHelp article
window definition. Its default width is 360/1024 of the screen width, with a minimum of
200 pixels at 1×. The viewer wraps the text at that width and grows down from the
window's top, leaving five pixels above the bottom of the work area. When more height
is needed, the viewer adds a vertical scrollbar and wraps the text in the remaining width.

On the 800×600 reference desktop, original Solitaire opened **How to play Solitaire**
at 281×426 and its scoring article at 281×218. Narrowing the original window to 200 pixels
made the instructions overflow. The top stayed at y = 59 and the window grew to 508 pixels,
with the taskbar starting at y = 572. At the original 281-pixel width, Bevel95's authored
Solitaire topics fit at 377 and 407 pixels respectively. Minesweeper's two articles fit
at 362 and 343 pixels, matching the original window heights.

The Windows 98 and 2000 viewers open at 525×450 and
550×450 respectively. Their navigation splitters start at x = 224 and x = 254. The shared
viewer uses a 7px splitter for Windows 98 and a 4px splitter for Windows 2000.

Calculator's books (`*-truecolor-calc-help-*`) showed three more things. Only the first
Contents entry opens at the start (98's two top-level books: the first open and chosen, the
second closed). A row wider than the tree brings a 16-pixel horizontal scroll bar across the
bottom of the tree's inside (98: arrows at x 0 and 193 of the 209-pixel inside, 2000: 0 and
208 of 224); the scrolled extent is the widest shown row's selection mark (indent 19 per
level from 19, the label plus 4), 241 on 98 and 306 on 2000; the thumb is the page's share
of the track rounded as MulDiv does, 153 of 177 and 141 of 192; its checker starts one pixel
later than the vertical bars'; the left arrow's tip is at x 5 of the button, the right arrow's
back at x 6, both 7 tall centered at y 7. WinHelp's picker with a book chosen reads "Click a
book, and then click Open. Or click another tab, such as Index." and its first button
**Open** (Print stays enabled).

The Find dialog is 357×119 in both HTML Help editions. Windows 98 waits in Find until it
closes. Windows 2000 lets the reader use the viewer with Find open. From Contents, Print
opens a scope chooser measuring 294×162 on Windows 98 and 305×175 on Windows 2000.
On Windows 2000 an index entry with more than one matching page opens a 477×236
**Topics Found** chooser. Its entire window matched the guest capture in a native test.

The Minesweeper reference suite covers 36 Help states across the three editions (4 Windows 95,
16 Windows 98 and 16 Windows 2000) in addition to the 55 game, menu and dialog captures.
The Help comparisons report changed article-text pixels separately. They compare
the paper around the text, the frame, toolbar, tabs, lists and divider against captures.
For HTML Help it checks the article heading and the first three words of its
authored opening paragraph against the expected glyphs at the measured text positions.

Live 1× captures from the game's Help menu matched the full Windows 95 Contents picker.
The Index comparison differed by the 13 pixels of its blinking insertion caret. The initial
Windows 98 and 2000 windows matched outside the article and its scrollbar. The Windows 2000
scrollbar also matched. Its Web Help directory matched across the entire 550×450 window.
In both looks, Hide and Show keep the right edge of the window fixed.

## Taskbar Properties

Read from Windows 95 (with Internet Explorer 4), 98 and 2000 in the [v86 emulator](#sources);
all 19 captured states match with 0 differing pixels (`cargo compare-refs`, cases
`*-properties-*`). Windows 95 with Internet Explorer 4 and Windows 98 show **the very same
window**, pixel for pixel (only the mouse pointer differs); Windows 95's own 1995 version was
not found anywhere, so WIN95 shows this one (flagged item 19). The code is
[`core/src/properties.rs`](../core/src/properties.rs).

| Value | WIN95 / WIN98 | WIN2000 |
|---|---|---|
| Window | 344×400, frame and title bar as the dialogs above, "?" and "X"; title "Taskbar Properties" | same size; "Taskbar and Start Menu Properties" |
| Where it opens | 2px from the screen's left edge, its bottom 4px above the bar | same |
| Tabs | from x 11 on a row at y 31, 18 tall; each as wide as its label + 6 on each side, label at x + 6, y + 3; raised (Highlight/Dark outside, Light/Shadow inside, top corners cut off by one pixel); the chosen tab 2px larger on every side, running into the page; labels "Taskbar Options", "Start Menu Programs" | labels "General", "Advanced" (Tahoma) |
| Focused tab | dots 1px inside the tab's usual place, on pixels where x + y is odd (Windows 2000; assumed for 95 and 98) | same |
| Page | frame (9, 49, 326×312), raised like a button (Highlight/Dark outside, Light/Shadow inside) | same |
| OK, Cancel, Apply | 75×23 at y 367, x 98, 179, 260; Apply grayed until something changes (and stays enabled after a change is undone, as in Windows); "&Apply" | same |
| Grayed Apply | etched (as the dialogs' grayed buttons in full color); the emulator, in 16 and 256 colors, draws it flat gray ([D13](#discrepancies)) | etched |
| Check boxes | 13×13: Shadow/Highlight outside, Dark/Light inside, white within (gray while held down: PROVISIONAL); Windows 95's 7×7 check mark 3px in; label 18px right, its text cell level with the box's top; focus dots 1px around the label (2px more below) | same |
| Taskbar Options check boxes | (34, 226), (34, 257), (34, 288), (34, 319): "Always on &top", "A&uto hide", "Show &small icons in Start menu", "Show &clock" | (34, 226), (34, 252), (34, 276), (34, 301), (34, 325); the fifth, "Use &Personalized Menus", is grayed out (Bevel95 does not do it) |
| Preview | a 1px sunken frame (34, 74, 276×132), teal inside, put together from five pictures cut from the emulator: the sample window (62×117 at the frame's inside + (212, 0)), the Start menu with large or small icons (152×99 or 115×99 at + (2, 0)), the taskbar with or without its clock (269×29 at + (2, 100)). The taskbar is drawn over the window when it is always on top, under it when not; Auto hide replaces the taskbar with its top 4 rows (white, then face; Shadow and black on the right) under a dotted cyan outline of where it was | the same, with Windows 2000's own five pictures |
| Group boxes (Start Menu Programs) | etched frames (24, 68, 296×135) "Customize Start menu" and (24, 215, 296×101) "Documents menu"; label 9px in, its text cell 6 rows above the line, the line left out from 2px before the label to 1px after it | one group (25, 68, 296×181) |
| Start Menu Programs page | icons (43, 92) and (43, 238); texts at x 91, y 92 and 227; "&Add..." (48, 166, 78×23), "&Remove..." (132, 166, 80×23), "A&dvanced..." (217, 166, 78×23), "&Clear" (217, 280, 78×23) | icons (42, 79) and (42, 186); texts at (85, 79) and (87, 186), "Web sites,  click Clear." with two spaces; buttons 80×23 at x 229: "A&dd..." y 80, "&Remove..." 105, "Ad&vanced..." 131, "Re-&sort" 157, "&Clear" 217 |
| Start Menu Settings (2000) | (none) | label "Start Menu Se&ttings" at (24, 256); a sunken white list (24, 272, 297×73) of 16-row entries, flat 13×13 check boxes (2px black frame) 2px in, labels 21px in; a 16px scroll bar (arrow buttons as the menus' bevel, 7×4 arrows; track a checkerboard of white and face; thumb as long as Windows' MulDiv gives: 19 for 4 of 8 rows). Display Favorites and Display Logoff work; the other six are grayed out. The selection while the list has the focus: PROVISIONAL |
| Bevel95 Settings (ours: a second window of the same kind, titled "Bevel95 Settings", with the tabs "General", "Taskbar", "Desktop" and "Programs"; the Taskbar page is a group "Windows key" (24, 68, 296×68; option buttons at (36, 84 + 21·i), "Opens &Find" ("Opens Sea&rch" in the 2000 look) and "Opens the Start &menu") and 8 below it a group "Buttons" (24, 144, 296×69; the check box "&Group similar taskbar buttons" at (36, 161), one line of text at (36, 183)); the Desktop page is one group (24, 68, 296×88) with its check box at (36, 85) and three lines of text from (36, 107); the Programs page is one group "The Programs menu shows" (24, 68, 296×283) with three option buttons at (36, 84 + 21·i) and a tree in a sunken frame (36, 147, 272×196): 12 rows, a 16px scroll bar at its right while more rows show than fit; the tree itself is Windows' own, see "Trees") | "General": groups "Look" (24, 68, 296×89; option buttons at (36, 84 + 21·i)), "Size" (24, 165, 296×68; since 2026-11-21 two drop-down lists of Windows 2000 Shut Down's kind, 21 tall: "Si&ze:" at (36, 183) with its field (64, 179, 58×21), "&Drawn as:" at (132, 183) with its field (180, 179, 128×21), usable only at a size between whole numbers; an open list under its field, as wide as the field or its widest entry, rows 13 tall; a line of text at (36, 206); ours, PROVISIONAL, not measured: a grayed field is face-colored with etched text), "Startup" (24, 241, 296×47; the check box at (36, 258)), "Clock" (24, 296, 296×55; two lines of text from (36, 311), its button 23 tall at y 312, 12 in from the group's right edge), built from the parts above. It opens one 22px cascade step right of and above Taskbar Properties' place (PROVISIONAL) | same |

What each option does in Bevel95:

| Option | Effect |
|---|---|
| Always on top | on: the bar is a topmost window. Off: other windows can cover it; maximized windows still stop above it (Windows XP's behavior as remembered: PROVISIONAL); the Windows key brings it to the front |
| Auto hide | the bar gives its strip back (windows can use the whole screen) and slides down until 2 rows show (Windows 2000 in the emulator: its top edge, 2px). It slides up while the pointer is on that strip (or a menu of the bar is open, or the Windows key is pressed) and slides away 0.5 s after the pointer leaves, in steps of a sixth of its height every 15 ms (PROVISIONAL timings) |
| Show small icons in Start menu | the Start menu with 16×16 icons and no banner (below) |
| Show clock | off: no clock and no well (Windows leaves an empty notification area out) |
| Add... | Windows' own Create Shortcut wizard (`rundll32 appwiz.cpl,NewLinkHere`), into your Start menu's Programs folder |
| Remove..., Advanced... | your Start menu's Programs and Start Menu folders in File Explorer (Windows 95's Remove dialog is not rebuilt) |
| Re-sort | nothing: the Programs menu is always sorted here |
| Clear | `SHAddToRecentDocs` with nothing, Windows' documented way to empty the recent documents list: the Documents menu, and on Windows 11 also File Explorer's Recent files |
| Display Favorites, Display Logoff (2000) | add Favorites under Programs, show "Log Off <user>..." |

The Start menu with small icons, from the emulator (cases `win98-start-menu-small`,
`win2000-start-menu-small`, 0 differing pixels):

| Value | WIN95 | WIN98 | WIN2000 |
|---|---|---|---|
| Banner | none | none | none |
| Rows | 22 (PROVISIONAL: as its cascading menus; the emulator's 95 has Internet Explorer 4's menus) | 20 | 20 |
| Icon | 16×16, 6px in (PROVISIONAL) | 2px in | 2px in |
| Label | 6px after the icon (PROVISIONAL) | 9px after the icon (its cascading menus use 5 and 2) | 9px after the icon |
| Right of the longest label | 25 (PROVISIONAL; the Reference PC's menu is 6 wider: `vm/own-pictures/win95-truecolor-start-small`, private/todo.md) | 21 | 21 |
| Submenu arrow | 6px from the edge (PROVISIONAL; the Reference PC: its right end 9px from the edge) | 5px | 5px |
| Under the last entry | 0 | 0 (the large menu has 1) | 0 |
| First separator | as the large menu | as the large menu | 1 extra row above it, as the large menu |
| Icons | the Reference PC's (`vm/own-pictures/win95-truecolor-start-small`: rows 22, icons 6px in and labels as here, exact) | its 16-color versions | its own, all from the Reference PC (`vm/own-pictures/win2000-truecolor-start-small`) |

## Trees

Windows' tree view, read on the Reference PCs (2026-11-11) from the tree of the Programs menu
in "Remove Shortcuts/Folders" (Taskbar Properties > Start Menu Programs > **Remove...**; in
Windows 2000: Advanced > **Remove...**): captures `vm/win95-truecolor-remove-tree-1..2.png`,
`vm/win98-truecolor-remove-tree-1..3.png`, `vm/win2000-truecolor-remove-tree-1..2.png`. In all
three the tree's inside begins at (55, 294) of the screen. `core::tree` draws it; Bevel95
Settings' list of programs is such a tree with a check box added to each row. Positions are
from the tree's left edge and a row's top.

| Value | WIN95 | WIN98 | WIN2000 |
|---|---|---|---|
| Row | 16 tall | same | same |
| Step for each folder a row is in | 19 | same | same |
| Outermost row | no lines, no box ("Start Menu"); its picture at 0. (First read as having lines and a box: that capture, `remove-tree-2`, was scrolled by one row) | same | same |
| Plus/minus box | 9×9, frame `#808080`, inside white, sign `#000000` (5 long; the plus 5 tall); its middle 8 right of the row's lines cell (under the picture of the folder above) and 8 down | same | same |
| Lines | dots `#808080` on every other pixel. Down: on even rows, from the row's top to its middle, on to its bottom if a row of the same level follows; through the rows of an open folder for each level that goes on below. Across: at the row's middle, from the line 10 to the right (6 dots; the box covers the first three) | same | same |
| Picture | 16×16, right after the lines (19 further in than the box's cell) | same | same |
| Label | begins 19 after the picture's left edge; text 2 further, 1 down | same | same |
| Selected, with the focus | label filled with the highlight color (text width + 4, the row's height), text in the highlight's text color; around it a frame of single pixels, alternately black and white XOR the highlight color (`#FFFF7F` on `#000080`, `#F5DB95` on `#0A246A`): black where screen x + y is even | same | same |
| Selected, without the focus (only in a tree that keeps its selection in sight then: that of Remove Shortcuts/Folders does) | the same rectangle filled with the face color `#C0C0C0`, text in the usual text color, no frame (`vm/*-truecolor-remove-focus-1.png`) | same | same, its face color `#D4D0C8` |
| Folder picture | its Programs menu's program group | a 16-color one (frame `#808000`, body `#C0C0C0`) that its menus do not use | 98's, pixel for pixel |
| "Start Menu" picture | a yellow closed folder (dithered `#FFFF00` and `#C0C0C0`, frame `#808080`) | a gray closed folder (frame `#808000`, body `#C0C0C0`) | 98's, pixel for pixel |
| Shortcut arrow (on every program's picture in the tree of the Start menu) | 7×7 in the picture's lower left corner (rows 9 to 15): a white square with a black arrow, its left and top edge `#808080`, its right and bottom edge black | same | same |
| Check box (ours in a tree of programs; each from a list the Windows had) | 11×11: frame `#808080` of 1, inside white, the check mark 2 in (Add/Remove Programs, Windows Setup: `vm/win95-truecolor-windows-setup-list.png`); 3 in and 3 down in its place of 16 (PROVISIONAL) | 13×13: black frame of 2, inside white, the mark 3 in; 2 in and 2 down in its place of 16 (the tree of Folder Options, View: `vm/win98-truecolor-folder-options-view.png`) | as 98 (its Start Menu Settings list) |
| Half-ticked box | inside `#C0C0C0`, mark black (Windows Setup's "shaded" box; 98's is the same) | the flat box with a gray inside (PROVISIONAL, by analogy) | as 98 |

compare-refs, 0 differing pixels each: the trees inside the 16 whole-window cases of the next
section, and the check boxes in `vm-win98-tree-check-boxes` and `vm-win95-list-check-boxes`.

### Remove Shortcuts/Folders

The window the trees were read from, the same in Windows 95, 98 and 2000 but for each look's
colors, font and pictures. `core::remove` draws it. On the Reference PCs it stands at (35, 218)
of the screen, Taskbar Properties at (2, 168). Positions are in the window.

| Value | All three |
|---|---|
| Window | 324×350; title "Remove Shortcuts/Folders" with the "?" and close buttons; 33 right of and 50 below Taskbar Properties' top-left corner |
| Text | "To remove an item from the Start menu, select the item and" / "click Remove." at (18, 38), the second line 13 lower; the T is the tree's access key |
| Tree | sunken frame (18, 74, 288×224), inside 284×220: 13 rows in full and 12px of a 14th. It begins with "Start Menu", under it "Programs" (open, and selected when the window opens), the folders closed |
| Scroll bar | 16 wide at the inside's right edge, once more than 13 rows show; a page is 13 rows |
| Remove | (150, 308) 75×23, "Remove" with R underlined; grayed out while "Start Menu" or "Programs" is selected |
| Close | (231, 308) 75×23 |
| Framed button | Close while the tree has the focus; else the button that has the focus (with its focus rectangle) |

Captures: `vm/<pc>-truecolor-remove-tree-*.png` (as opened; folders opened with Down and Right)
and `vm/<pc>-truecolor-remove-focus-0..2.png` (Accessories selected, then Tab, then Tab again).
16 compare-refs cases of the whole window, 0 differing pixels each: `vm-<pc>-remove-opened`,
`-accessories` (and 98's `-games`), `-focus-tree`, `-focus-remove`, `-focus-close`. Masked: each
PC's own program pictures, without the shortcut arrow on them.

## Find (programs)

Quick Search since 2026-11-16. Bevel95's own window (decisions.md, "Find (programs)"): no classic Windows had it, so every
value here is ours and PROVISIONAL, chosen in the manner of the dialogs above and built from
their parts. The code is [`core/src/find.rs`](../core/src/find.rs).

| Value | WIN95 / WIN98 | WIN2000 |
|---|---|---|
| Window | 330×264, the dialogs' frame and title bar with the look's small Find picture (as a program's window has its picture) and "X" only; title "Quick Search" (until 2026-11-16 "Find: Programs") | the same title (until 2026-11-16 "Search: Programs"), the small Search picture |
| Where it opens | as Run: 12 right of the screen's left edge, its bottom 12 above the bar | same |
| "&Named:" | at (9, 33) (4 below the field's top; Run's "Open:" sits 3 below) | same |
| Field | Run's: (58, 29, 263×21), sunken, white; text 1 in from its inside, caret as Run's | text 4 in, as Run's |
| List | sunken frame (9, 57, 312×181), 7 below the field, as wide as the field reaches; inside white | same |
| Header | 17 rows at the top of the list's inside; two raised cells (Highlight/Dark outside, Light/Shadow inside, face within): "Name" 150 wide, "In Folder" the rest; labels 6 in, centered in height. Since 2026-11-18 the line between them can be dragged (it takes the mouse 8 left to 7 right of In Folder's first pixel, with the header's double-bar pointer, and shows an inverted 1-pixel line from the header's top to the list's bottom while dragged, as a folder window's Details); Name never narrower than 38 (its picture's 22 and 16), In Folder never narrower than 40; a double-click fits Name to the longest name found plus 22 before and 6 after; the width is remembered (`quick-search.txt`) | same |
| Rows | 10 rows of 16 under the header; the picture 2 in, the name 22 in (cut with "..." 6 before the column's end), the folder 6 into its column; the selected name on the menus' highlight color with 2 to its left and right | same |
| Scroll bar | `core::scroll`'s, 16 wide at the right of the list's inside over its whole height (header included) once more than 10 programs are found; the header and rows then end at it | same |
| Status bar | the bottom 20 rows inside the frame (3, 241, 324×20): 2 rows of face, then one panel with a 1px sunken edge (Shadow, Highlight), its text 3 in, centered in height: "N item(s) found" (until 2026-11-16 "N program(s) found"; "Looking for programs..." until the first reading) | same |
## Pictures: banner, icons, flag

| Picture | Where it comes from |
|---|---|
| "Windows95", "Windows98", "Windows 2000 Professional" banners (21×122, 21×105, 21×225) | the Reference PCs' Start menus (`vm/win95-truecolor-documents-0`, `win98-truecolor-accessories`, `win2000-truecolor-documents-0`, and every capture with the Start menu open), pixel for pixel; the same as bitmap 157 of each PC's EXPLORER.EXE. First cut from Screenshots S4 and S1, S13 and S15, S12 and S10; found identical on 2026-11-18. [`core/src/banner.rs`](../core/src/banner.rs) |
| Start menu icons (32×32), 95, 98 and 2000 | the same Reference PC captures (first Screenshots S3, S4, S10, S12, S13; found identical on 2026-11-18), but 98's and 2000's Log Off, still from S13 and S10 (the PCs' Start menus have no Log Off). [`core/src/icons.rs`](../core/src/icons.rs) |
| Program group icons (16×16), 95, 98 and 2000 | Reference PC: 95's and 2000's from `vm/<pc>-truecolor-explorer-programs-menu`; 98's is the 16-color image of icon 20 in its SHELL32.DLL (first Screenshots S3, S12, S15) |
| Start menu icons with small icons (16×16), 95, 98 and 2000 | 95's and 2000's: the Reference PCs' Start menus with small icons (`vm/own-pictures/<pc>-truecolor-start-small`, 2026-11-18); 98's: the 16-color images of the same icons in its files. First the v86 emulator's Start menus with small icons ([Taskbar Properties](#taskbar-properties)) |
| Taskbar Properties: the preview's five pieces per design, the pictures of its second page | as raw RGB in [`art/assets/`](../art/assets/) (`ie4-*`: Windows 95 with Internet Explorer 4 and 98; `w2k-*`: Windows 2000). The Start menus large and small, the taskbar, Customize and Documents: the Reference PCs' EXPLORER.EXE (bitmaps 150, 149, 151; icons 107, 108), 2000's with its 3-D grays drawn as D4D0C8; the window, the taskbar without clock and 2000's Clear: found identical in the PCs' Taskbar Properties (`vm/own-pictures`, 2026-11-18); `w95-*`: plain Windows 95's own Start menus and taskbars, from its PC. The preview's Start button is Windows' own picture, not the real button: in Windows 2000 it has more space between the flag and "Start" (seen side by side on the 2000 PC, owner's question 2026-11-09) |
| Dialog icons (Run, the computer of Shut Down, the key of Log Off) | Reference PC: `vm/<pc>-truecolor-runlist-after-esc`, `vm/<pc>-truecolor-shutdown`; the key is the middle 32×32 of the 48×48 256-color image of icon 45 in 2000's SHELL32.DLL (first Screenshots D1–D5) |
| Windows 2000 Shut Down banner (411×77, 145 colors) | Reference PC, `vm/win2000-truecolor-shutdown` (first Screenshot D4), as raw RGB in [`art/assets/`](../art/assets/) |
| Which pixels are see-through | where a capture shows the icon both selected and not: the pixels that change with the selection color; a file's icon says it itself. Otherwise (the pictures still from screenshots): the background color reachable from the icon's edge |
| Start flag | the Reference PCs' Start buttons: identical in every True Color capture of all three (first taken from RetroBar's `start9x.png`) |
| Program and document icons | today's Windows icons, read from the shell (they are yours, like the task buttons'), without the shortcut arrow Windows 95's menu never showed |
| Settings and Find (Search) icons (16×16), 95, 98 and 2000 | the Reference PCs' menus, each entry captured selected and not ([`tools/dev/cutmenu.ps1`](../tools/dev/cutmenu.ps1)): 0 mismatches for all. Control Panel's is its window's picture there too; 98's Taskbar and Files or Folders are 95's, pixel for pixel |
| Task-button icons of Notepad and Explorer's windows (16×16), 95, 98 and 2000 | the reference PCs' taskbars: see [Classic icons for today's windows](#classic-icons-for-todays-windows) |

## Classic icons for today's windows

At the owner's request, Notepad's and Explorer's windows show the old pictures on their task
buttons instead of today's ([`core/src/window_icons.rs`](../core/src/window_icons.rs)). Which
window gets which:

| Today's window | Picture | 95 | 98, 2000 |
|---|---|---|---|
| Notepad (any notepad.exe) | Notepad | the spiral notepad | the blue notepad (2000's is 98's, pixel for pixel) |
| Explorer: Documents (by its display name or full path) | My Documents | the folder window's (95 had no My Documents) | My Documents |
| Explorer: This PC, Home | My Computer | its own | its own |
| Explorer: Recycle Bin | Recycle Bin, empty | its own | its own |
| Explorer: Control Panel and its pages (titles without " - File Explorer") | Control Panel | its own | its own |
| Explorer: any other folder (Downloads included) | the folder window's: an **open** folder | 16 colors | 98's 0x9F/0xCF palette, 2000's 0x9C/0xCE one |
| A button with several Explorer windows | the folder window's | | |

How they were taken: on each reference PC, My Computer, the Recycle Bin, Notepad, Control Panel,
a folder (`C:\WINDOWS`, `C:\WINDOWS\TEMP`, `C:\WINNT\Temp`) and, on 98 and 2000, My Documents
were opened one after another, the taskbar captured after each (the newest window's button
pressed) and once more with none pressed. Each icon was cut from its raised button (face gray
reachable from the edge = see-through) and checked against its pressed button, where every
see-through pixel shows the checkerboard and every other pixel is unchanged: 0 mismatches for
all 17. The 20 captures are compare-refs cases (`vm-<era>-tasks-<n>`), whole buttons, labels
included.

What the captures also showed: the pressed buttons' checkerboard follows the first button (see
[Task buttons](#task-buttons)); pressed bold labels are cut one letter sooner (same table); 98's
and 2000's Quick Launch band ends a few pixels before the notification area, so their task areas
are 517 and 566 pixels wide in these captures (the only widths that give the buttons the
measured widths with 4, 5 and 6 windows), and the cases draw our bar with those task areas
(drawn without Quick Launch; the same captures with the band are compared whole in [Quick Launch](#quick-launch)); Windows 2000 SP4's Tahoma fits one letter more before "..." in the
91-pixel buttons ("My Docume...", "Untitled - N..." against today's "My Docum...", "Untitled -
..."), so those two label ends are masked: see [D16](#discrepancies) and [flagged
item](#flagged-for-your-eyes) 25.

## Date/Time Properties

Read from the reference PCs (True Color captures `private/reference/refs/vm/<era>-truecolor-datetime-*.png`,
`-cal<day>`, `-hands-*`, `-sweep-m*`; three compare-refs cases, 0 differing pixels outside the
hands). The same window in all three looks, 404×341; 95 and 98 identical, 2000 with its colors,
Tahoma and four differences (below). Windows placed it at its default spot for a new window
(98: 0,0; 95: 44,44 then 66,66; 2000: 110,110 then 132,132); Bevel95 puts it at 44,44.

| What | Value |
| --- | --- |
| Page frame, buttons, tabs | page (9,49) 386×253; OK/Cancel/Apply 75×23 at x 158/239/320, y 308; tabs as the Properties window's, but the chosen tab's text stays 1px lower (95/98; 2000 as the Properties window) and the chosen tab also covers the page frame's inner line |
| Groups | Date (19,60) 183×197, Time (211,60) 170×197, labels "&Date", "&Time" |
| Month | drop-down list (30,79) 75×21, button (87,81) 16×17; focused: highlight (34,83) 51×13 with the dotted rectangle around it (dots light where (x+y) on the screen is odd, the rest black) |
| Year | field (115,79) 63×21, text 1px in (2000: 4px); arrows (178,79) and (178,89), 16×10 each, 3×2 arrows |
| Calendar | (30,111) 162×130; inside split in 7 columns (left = 32 + col×158/7); rows 18 high; weekday band 18 rows of ButtonShadow with ButtonFace letters 5px into each column; days centered in their column; the chosen day's box is as wide as two digits (starting where two digits would start) and ends with the day's digits; focused, its edge becomes the dotted rectangle |
| Clock face | 12 hour marks 4×4 (lit edge 00FFFF, face 008080, shadow 000000) and 48 minute dimples 3×3 (shadow top left, highlight bottom right), positions in `core::datetime` |
| Hands | measured on 181 captures of Windows 98 (`private/reference/refs/vm/hands98`: every minute position at 6 o'clock, every hour position with the minute hand far from it, every second at 11:48). Each of the hour and minute hands is three copies of one teal shape: a ButtonShadow copy 2px down and right, a white copy 2px up and left, then the teal shape; the minute hand is drawn first, the hour hand over it. Minute hand about 48 long and 3 wide on each side at the middle, hour hand about 40.75 and 4, both with a tail of about 10. The hour hand moves every 12 minutes. Second hand: a 1px line that inverts what is under it, from the pixel right and below the middle (always drawn) to an end point left out, taken from a table of 60 measured end points (Windows' rounding is irregular, no formula fits); where the ideal line runs exactly between two pixels, the step is taken early when the line goes up and late when it goes down. That second hand is exact on all 60 captures. **PROVISIONAL**: the hour and minute shapes are a fitted model (`core::datetime`, `MINUTE_HAND`, `HOUR_HAND`), about 135 pixels per capture still differ along their edges (95: 170, 98: 84, 2000: 121 on the three compare-refs captures, so the three Windows draw the same hands). Windows' own fill rule was not found: a horizontal hand is not symmetric about its axis and its middle row reaches the tip, which no triangle filled at pixel centers does |
| Time | field (256,222) 77×20 (2000: (252,222) 86×20); arrows 16×9 one pixel right of it; each part in a slot two digits wide 6px apart, the colon's dot 2px after a slot, AM/PM 2px after the seconds; a number ends 1px short of its slot's end but never starts before it (two digits fill the slot) |
| Time, keyboard (98) | read on the 98 PC, eight compare-refs cases (`win98-time-*`, 0 differing pixels). Alt+T or Tab into the field chooses the hour; Tab and Shift+Tab go through hour, minutes, seconds, AM/PM before leaving it; Left and Right do nothing. A chosen number is highlighted only as wide as its digits; a chosen AM/PM from the seconds' slot to 1px before the field's inner edge, with a dotted rectangle (every other pixel inverted, by screen position) and no caret. A typed digit replaces the number, a second one is added only if the result is still a time (hour 1–12, else 0–59), a third is ignored; a typed hour keeps AM or PM, except 12 which is always noon (12 PM). After a digit or an arrow the number shows unpadded, not highlighted. A 2px caret inverts the last two columns of the chosen number's slot, over the full text height, blinking. The year field ignores typed digits (only its arrows change it). The face follows the typed time within a second (Bevel95: at once). 95 and 2000 not checked yet: they get 98's behavior (flagged) |
| Bottom line | "Current time zone:" at (19,272); the zone's name at x 110 (2000: 115) |
| Title bar (98) | the shading's span ends 5px past the title buttons' edge (this window's capture is the first at a known position) |

### Time Zone page

Read on all three reference PCs (`private/reference/refs/vm/<era>-truecolor-timezone-*.png`: the page, the
list dropped down page by page, a zone without daylight saving time, the box with the focus,
2000's map at nine zones); 26 compare-refs cases `<era>-timezone-*`, 0 differing pixels. The page
is laid out alike in all three looks, with each look's colors and font.

| What | Value |
| --- | --- |
| Zone field | drop-down list (21,58) 362×21, button (365,60) 16×17; with the focus the entry is highlighted at (25,62) 338×13 with the dotted rectangle around it, as the month's |
| Dropped list | (21,79) 362×197: a 1px black frame, 15 rows of 13px from (22,80), each entry 2px in, the chosen one highlighted with the dotted rectangle over it (every other pixel inverted); a 16px scroll bar (thumb as Windows' MulDiv rounds it). Opens with the chosen entry as its first row. Keys move the choice at once, also while it is open; Esc keeps the moved choice (95, 98 seen) |
| Lists | Windows 95 OSR 2.5: 52 entries; 98 first edition: 62; 2000 SP4: 74, each with its own wording. Each entry stands for a zone of today's Windows (`core::timezone`); where the places' offset changed since, the entry follows today's time of the place it names (flagged: Midway/Samoa keeps -11 as UTC-11; 98's Colombo is today's Sri Lanka +5:30; 2000's Almaty/Novosibirsk is Novosibirsk +7) |
| Map | (22,85) 360×188 sunken frame, inside 356×184 in two colors: sea 00007F, land 007F00 (`art/assets/w98-world.bits`, 1 bit per pixel). 95's differs from 98's in 40 pixels (`w95-world.bits`). 95 and 98 never move it; 2000 shows 98's map turned: column x shows column (x + 338 + trunc(offset_minutes × 356 / 1440)) mod 356 of it, the offset from the entry's own label (measured at nine zones) |
| Daylight saving box | check box (21,278), label "Automatically adjust clock for &daylight saving changes" 18px right of it. For a zone without daylight saving time: grayed out with its check kept (95, 98), left out (2000) |
| Tabs (95, 98) | with Time Zone chosen, both tab labels sit 1px below the tabs' usual top (with Date & Time chosen: 2 and 3); the chosen tab covers the page frame's inner line from its own left edge (2000: 2px further right, as for the first tab) |

### Run's list

Read on all three reference PCs on 2026-11-13 (`private/reference/refs/vm/<era>-truecolor-runlist-*.png`: Run
opened from Start, commands typed so the list held 6 to 26 entries, the list dropped by F4,
Alt+Down and the button); 11 compare-refs cases `<era>-runlist-*`, 0 differing pixels (the
field's inside is masked: Windows shows the command selected there). The list is the Time Zone
page's (`core::droplist`), placed at the field.

| What | Value |
| --- | --- |
| Place | as wide as the field (275), its frame directly under the field (window y 103), or directly above it (its bottom on the field's top, y 82) when it would reach past the **screen's** bottom edge (not the taskbar's top: 98 moved up showed it over its taskbar). The Run box itself sat at (5,405) on 95 and 98 and (5,389) on 2000, 4px above the taskbar, so there its list opened above once it had 7 or more (95, 98) or 8 or more (2000) rows |
| Rows | one per command up to **10** (95, 98) or **23** (2000), 13px each, 2px frame in all (`dialog::run_list_rows`) |
| Scroll bar | 16px, always shown: with more commands than rows as the Time Zone list's (thumb by the same MulDiv rule: 98, 15 in 10 rows: 65px; 2000, 26 in 23: 236px); with all of them shown grayed out, no thumb, both arrows grayed (the arrow in ButtonShadow over a ButtonHighlight copy 1px down and right) |
| Highlight | Highlight color, white text, no dotted rectangle (the field has the focus) |
| Opening | the first command that **starts with** the field's text, letters of either case alike, is highlighted and becomes the first row as far as the list allows (field "c:\\" opened on "c:\\windows" above "c:\\"); with an empty field or no match nothing is highlighted and the list starts at its first command. The field keeps its text |
| Button | opens and closes the list as it goes down, drawn pushed in only while held (raised while the list is open). F4, Alt+Down and Alt+Up open and close it |
| Keys while open | Up/Down move the highlight (from none: the first command), the field shows that command, the list scrolls only to keep it in view; Enter and Esc close only the list (Run stays open, nothing runs) |
| Keys while closed | Up/Down step through the commands from the one shown, without opening the list |
| Mouse while open | the row under the pointer is highlighted, the field unchanged; a click on a row puts it in the field and closes the list; a click anywhere else in the Run box (even on Cancel) only closes the list |
| Typing while open | goes into the field; nothing is highlighted, and the list scrolls to the first command starting with the text (95; 2000 with no match went back to its first command) |
| Wheel | open list: scrolls, highlight unchanged (98, 2000). Closed: 2000 steps to the next command; 95 had no wheel at all |
| Not built | 98's and 2000's list slides open (an animation); 98 completes typed text inline and 2000 shows a separate suggestion list under the field (Internet Explorer's AutoComplete); Windows put the last command, selected, in the field when Run opened |

## Windows 98

Windows 98 kept Windows 95's bar, colors, font, bevels, task buttons, clock and its own
menus; its Start menu and dialogs are new (they came with Internet Explorer 4, which 2000
also built on). Measured on S13–S16 and D6, D9, D10; all seven comparisons match with 0
differing pixels. "First edition": Windows 98 Second Edition changed the Start menu (see
[D8](#discrepancies)). The code is `WIN98` in [`core/src/theme.rs`](../core/src/theme.rs).

| Value | WIN98 | Source |
|---|---|---|
| Start menu items | **36** tall; icon **5px** into the item, centered (2 rows down); label **2px** after the icon (39 into the item), cell centered with an odd spare row **above** | S13, S15, S16 |
| Start menu width | 3 + 21 + 39 + longest label + **20** + 3 (168 for "Windows Update") | S13, S15, S16 |
| Cascading menu items | **20** tall, the whole item selected; icon 5px in; label 2px after it (23 into the item) | S13, S15 |
| Cascading menu width | 3 + 23 + longest label + **16** + 3, but only + **3** when no entry has a submenu (no room kept for arrows) | S13 (Favorites 124, Channels 142), S15 (Programs, Accessories, Communications 153) |
| Below the last entry | **1 extra row** of face color inside the frame, in the Start menu (the banner runs through it) and every cascade | S13, S15, S16 |
| Submenu arrow | right edge **4px** from the item's; top (item height − 7) / 2 | S15 |
| Separator | 8 tall; lines on rows 3 and 4; 2px short at both ends; both separators alike | S13, S15 |
| Banner | "Windows98", white letters on a dark-to-light blue dithered 16-color picture (21×105), `#000080` above it | S13 and S15, identical |
| Submenu placement | **5px** over the parent's right edge; first item level with the entry | S13, S15 |
| No room below a submenu | moves up just enough (PROVISIONAL: as 2000, whose Start menu is the same code) | |
| Entries | Windows Update, ―, Programs, Favorites, Documents, Settings, Find, Help, Run..., ―, Log Off *name*..., Shut Down... (access keys: F**a**vorites, **L**og Off; always underlined, as in 95) | S13, S15 |
| Favorites | your Favorites folder (folders first, then links), folders with 98's plain yellow folder icon | S13 |
| Settings, Find submenus | Control Panel, Printers, Taskbar & Start Menu..., Folder Options..., ―, Windows Update... (no access key) / Files or Folders..., On the Internet... (98's Active Desktop above the separator and its People are left out: no counterpart today) | Reference PC (no network, so no Find > Computer...) |
| Icon squares | every Start menu icon (32×32 and 16×16) is drawn on a square of **`#BFBFBF`**, **`#00007F`** when selected: one step off the menu's colors (`icon_cell` in theme.rs) | Reference PC, and S13 (earlier comparisons left icons out, so it went unseen) |
| Task button titles | cut short with "..." only where they would pass the bevel's inner edge (3px later than 95's rule) | S14 ("Drive Converter (FAT32)" fills its 121px button) |
| Title bars | gradient `#000080` → `#1084D0`, up to the "?" button or 2px before a lone "X" or the Minimize button; see below | D6, D9, D10, Reference PC |
| Run | as 95 (347×163, same positions and icon), text "Type the name of a program, folder, document, or Internet / resource, and Windows will open it for you." | D9 |
| Shut Down | 323×192; computer icon (14, 40); "What do you want the computer to do?" (60, 40); options S**t**and by, **S**hut down, **R**estart, Restart in **M**S-DOS mode at (61, y) with y = 65, 84, 104, 123 (12 dialog units, rounded); OK, Cancel, Help at y = 158, x = 62, 146, 230 (78 wide); starts on Shut down | D10 |
| Log Off | as 2000's (288×123, same key picture), in 98's colors and font | D6 |

**Windows 98's title bar gradient.** Unlike 2000's GDI gradient, it steps every 2 pixels in
8.8 fixed point, over a width rounded up to a multiple of 16 and centered on the part that
shows. With *visible* = the columns from the gradient's left end (the caption's, or 18 further
right when the window has an icon) to its right end: `width = visible rounded up to 16`,
`origin = left − (width − visible) / 2`, and column *x* gets
`from + ((at · (((to − from) << 8) / width)) >> 8)` with `at = (x − origin)` rounded down to an
even number. It depends only on the window, not on where the window is on the screen. Found by
fitting six windows of the Reference PC at known places (dialogs with "?" and "X", with "X"
alone, a program's window in front and behind) and it reproduces D6, D9 and D10 exactly as
well. The rule before this one (2026-11-07) rounded to multiples of 8 *screen* pixels and
needed the window's position; it fit D6 and D10 but was a shade off on D9 and on every
Reference PC window. One exception: a message box's gradient runs right up to its grayed "X"
(Reference PC: Run's "cannot find" box); drawn for Solitaire's "Deal Again?" and the desktop's
extension warning (`window::paint_frame`, a disabled lone "X").

**Pictures.** The 32×32 Start menu icons were first cut from S13, the only full-color 98
screenshot; since 2026-11-18 they are the Reference PC's (`vm/win98-truecolor-accessories` and
20 more captures), found identical, but Log Off (still S13's: the PC's Start menu has none).
Windows Update is the same picture as 2000's, so 2000's is used. The Programs folder icon was
cut from a 16-color screenshot (S15), so 98's is the 16-color one: the 16-color image of icon
20 in the Reference PC's SHELL32.DLL; in True Color the PC draws the 256-color image, which
differs (not changed). The Run icon is 95's; the Log Off key is 2000's (its four holes now see-through).

## Desktop icons
Read off the Reference PCs' desktops at 800x600 True Color (`private/reference/refs/vm/<era>-truecolor-desk-*`),
the same in all three looks unless said:
- Grid: one icon every 75 pixels down and across, in columns from the top left of the work
  area (800x572: 7 per column).
- Picture: 32x32, 21 pixels from the cell's left, 2 from its top.
- Label box: 38 pixels below the cell's top; as wide as the widest line + 4 and 13 pixels per
  line + 2; centered under the picture ((75 - width) / 2, rounded down); each line centered in
  it; the text's line box starts at the box's top (MS Sans Serif's letters 2 pixels lower,
  Tahoma's 3).
- Wrapping: at spaces, lines at most 71 pixels wide (98: "My Documents" 71 fits, "brown fox
  jum..." 74 does not; 2000: Tahoma's "My Documents" 70 fits, "Connect to the" 72 does not).
  A longer word: "..." at the end (95, 98, and 2000 when not in full); 2000 in full breaks it
  between letters.
- Lines: 95 always all; 98 and 2000 two, the second being the rest of the name shortened with
  "..." to 71, except on the focus icon while the desktop has the keyboard.
- Text: white; unselected on the desktop color. Selected (desktop in front): the selection
  color behind it (000080; 2000 0A246A) and white text; the picture selected (95: the average
  with 000080 per channel, rounded down; 98 and 2000: their own captured pictures).
- Focus frame: on the label box, every pixel of its edge whose screen x + y is odd, inverted
  (FF7F7F on teal, FFFF7F on navy, F5DB95 on 2000's blue). 2000 only after a key.
- Another window in front: no selection and no focus frame shown.
- The desktop's menu: Windows' popup menu style of each look (rows as the other menus);
  98's and 2000's New submenu has 19-pixel rows with a 16x16 picture 6 pixels from the row's
  left and the text at 28 (not done yet).

Moving them (`private/reference/refs/vm/<era>-truecolor-move-*`, 2026-11-12; the same in all three unless
said):
- A drop: the icon moves by exactly the pointer's way, to the pixel (98: pressed at 30,15 and
  let go 153,97 further, its cell lies at 153,97; 95 and 2000 the same). No grid. A drop onto
  another icon is a file operation in Windows (98 asked "create a shortcut instead?" for the
  Recycle Bin dropped on My Documents); Bevel95 puts the icon back.
- Drag starts once the pointer is more than 2 pixels away (SM_CXDRAG 4, centered).
- While dragged the icon stays where it was, as it showed (selected, focus frame). The dragged
  picture follows the pointer at the same offset:
  - 95, one icon: the plain picture on every pixel whose screen x + y is even, the desktop
    showing through on the others; the label's words solid black, no box.
  - 98, one icon: the plain picture half over what is under it, and the words in black half over
    it (on teal the text is 004040, 606060 becomes 307070). Not exact: 98 halves its image
    list's colors (EFEFEF gave 70B0B0, 003030 gave 005F5F); Bevel95 halves the picture's own
    colors (rounded down). Not compared.
  - 2000, each icon: as it shows selected (picture, label on 0A246A, white words) at about
    47% over what is under it (0A246A on 3A6EA5 gave 244B89, white 97B2CF); Bevel95 uses 120/255,
    rounded. Not exact either, not compared.
  - 95 and 98, several icons: no pictures, only for each icon a dotted box (DrawFocusRect)
    48x36 at the cell's top, 13 from its left, and a two-pixel dotted line under it across the
    label's text (from the box's left + 2, the label's width - 4) at the label box's top +
    its height / 2 (98: rows 220-221 for a one-line label at 213).
- Selection rectangle: DrawFocusRect between the press and the pointer (the pointer's own row
  and column outside it: pressed at 150,60, pointer at 30,260, dots from 30,60 to 149,259).
  Every icon whose picture or label it touches is selected while it is drawn; the others lose
  the selection (with Ctrl they keep it). The focus stays.
- Ctrl+click adds or takes away one icon and moves the focus there. Shift+click selects every
  icon touching the rectangle around the anchor icon and the clicked one (98: from My
  Briefcase at 0,375 to My Computer at 350,210 selected Set Up and Connect between, not My
  Documents or the Recycle Bin above, nor Online Services below).
- Enter opens every selected icon (95: four windows, 98: four, 2000: two). Ctrl+A selects all.
- Arrows (98, icons lying anywhere): the nearest icon further that way; a step to the side
  counts about twice (Up from 0,225 went to 0,0, not to 200,175).
- Line up Icons: each icon to the grid cell nearest its cell's corner (98: 153,97 to 150,75;
  95 and 2000: 219,139 to 225,150); if taken, the next free cell to its right (98: 30,108 to
  75,75 although 0,150 below was free). Its access key: 95 "Lin&e up Icons", 98 and 2000
  "Line &Up Icons".
- Auto Arrange: off at the start in all three. Switched on, the icons are packed into columns
  from the top left in the order they lie: by the column their cell's left edge is in, then from
  the top (95: icons at x 0, 0, 0, 200, 200, 250 came in that order). A drop with it on goes in
  where it lands and the rest close up (98). The submenu ticks it with the menu's check mark.
- A new item from the desktop menu's New lies with its picture's top-left at the point the menu
  was opened (all three; 98: right-click at 400,250, folder picture at 400,250). Another new
  item (a file made elsewhere) takes the first free cell, column by column (98: the first
  column was full, it went to 75,0).

## The XP desktop (measured 2026-11-29, `private/probes/xp-desktop/notes.md`)

Windows XP SP3 on the owner's Reference PC, 96 dpi, captures `winxp-truecolor-desktop`,
`-1024-desktop`, `-1280-desktop`, `-wide-1280x800-desktop`, `-desk-*`, `-desk-recycle-sel`.

| what | value |
|---|---|
| desktop colour | 004E98 (Background "0 78 152"; wallpaper (None): every pixel) |
| wallpaper | Bliss, 800x600 (disc `bliss.jpg` = installed `Bliss.bmp`), WallpaperStyle 2 (Stretch) |
| Stretch | whole screen incl. the bar's rows, shape not kept; bilinear, u = x (sw - 1) / (W - 1), v likewise, horizontal pass rounded, vertical cut down, then - 1 (about a third of the pixels 1 off, at most 2); a screen of the picture's own size: the picture as it is |
| grid | picture at (24, 2) of an 81 cell, rows 81 apart (across not seen: 81 assumed) |
| left column | My Documents, My Computer, My Network Places, Internet Explorer (pictures at y 2, 83, 164, 245) |
| Recycle Bin | picture x = W - 56, y = 2 + 81 k on the last whole row above the bar (744, 488 at 800x600) |
| pictures | 32x32 32-bit: mydocs.dll 100, explorer.exe 100, shell32 18, iexplore.exe 32528, shell32 32 (empty) |
| blend | channel <= 128 one higher, then ceil((s a + bg (255 - a)) / 255) (rounded blend: max 2 off) |
| label | Tahoma 8, FFFFFF, line pitch 13, centred on the picture, text cell 4 rows below it (cap top + 39) |
| wrap | "My Documents" one line; "My Network Places", "Internet Explorer" two (limit between 70 and the whole name) |
| shadow | black; each text pixel darkens (-1..+2, -1..+3); A = 16 n - 3; out = (bg (255 - A) + 127) / 255 |
| selected label | box 316AC5, text advance + 2 each side, cell top to cell bottom + 2 (My Computer x 6..73, y 119..133); white; no shadow inside |
| selected picture | alpha > 128: ((round(s a / 255) + 316AC5 + 1) >> 1) + round(bg (255 - a) / 255) |
| focus frame | the box's edge, pixels with x + y odd inverted (CE953A on 316AC5), after a key |
| inactive | no sign of selection |

## The menu on an icon
Read off the Reference PCs at 800x600 True Color (`private/reference/refs/vm/<era>-truecolor-item-*`,
2026-11-12; the same in all three unless said):
- The menus: Windows' popup menu style of each look, rows as its other menus. Opened by Shift+F10
  (or the menu key) at the focus icon's picture middle (98: My Computer's picture at 21,2, menu
  at 37,18); with nothing selected, the desktop's menu at the work area's top left (2000: 0,0).
  Open bold. 2000 underlined access keys only when opened from the keyboard.
- Entries (ours in bold here are the ones kept): file and shortcut **Open**, Print, Open With
  (98 "Open &with...", Quick View), - Send To (95 "Se&nd To", 98 "Send &To") - **Cu&t, &Copy** -
  **Create &Shortcut, &Delete, Rena&me** - **P&roperties**; folder **Open, &Explore** (2000
  "E&xplore"), Find (2000 Search, Sharing), then as a file; My Computer **Open, Explore**, Find
  (2000 Search, Manage, Map/Disconnect Network Drive) - **Create Shortcut**, Rename -
  **Properties**; My Documents (98, 2000) **Open, Explore** (98 Remove from Desktop, 2000 Search,
  Delete) - **Create Shortcut**, Rename - **Properties**; Recycle Bin **Open, Explore, Empty
  Recycle &Bin** (grayed while empty, etched; 2000's key underline dotted on the menu's even
  columns) - (Paste while files are on the clipboard) - **Create Shortcut** - **Properties**.
  Several selected (the Recycle Bin and a folder): 95/98 Open, Explore, Find - Paste - Create
  Shortcut - Properties; 2000 Open, Explore, Empty Recycle Bin - Paste - Create Shortcut -
  Properties.
- 2000's bold Open: "O" 8 pixels wide, round (rows `..####..`, `.##..##.`, 4x `##....##`,
  `.##..##.`, `..####..`), advance one more than today's Tahoma Bold; "e" with its last two rows
  `##..##`, `.####.`.
- The desktop's menu: Paste and Paste Shortcut (95/98 "&Paste", "Paste &Shortcut") between
  separators right above New, grayed (etched) while the clipboard holds no files; Undo
  (98/2000 "Undo Rename\tCtrl+Z") below them after a rename, left out.
- Question windows (window pixels, frame included; centered on the screen; Yes default and
  focused, a black frame and the focus dots; No; the title bar's X enabled):
  - one item (Confirm File Delete, also emptying one item): 419x133; picture 32x32 at 18,38;
    text from 65,38 (its 13-pixel row), wrapping at x 400; Yes 239,96 80x23, No 326,96 80x23.
  - a folder (Confirm Folder Delete): 419x152; text from 60,38; buttons at y 115.
  - several (Confirm Multiple File Delete, also emptying several): 419x135; text from 65,45;
    Yes 224,96 87x23, No 318,96 87x23.
  - Pictures: a file, a folder, several sheets going into the Recycle Bin, and for emptying a
    folder with a red "!" (`art/assets/<era>-delete-icons.rgb`, cut from the captures over the
    face color).
  - Under the XP style (XP SP3's own questions, 2026-12-08): what goes to the Recycle Bin (a
    file, a folder, several) shows the Recycle Bin as it is at that moment, empty or full (XP's
    32x32 desktop pictures; Bevel95 reads it on a thread of its own before the question opens);
    what is deleted for good, shell32's 161 (its 8-bit picture, a folder with a red "!"), whose
    light gray C0C0C0 XP shows as the dialog's face (`art/assets/xp/confirm-delete-for-good.rgba`,
    that gray see-through). Not done: XP's own layout of these windows (its text and buttons sit
    elsewhere); the classic layout above is kept.
  - PROVISIONAL (no capture of XP's own): under the XP style Hearts' "Do you want to play again?" shows
    XP's warning picture and Add/Remove Programs' remove question XP's question picture (goldens
    `winxp-controls-hearts-play-again`, `winxp-controls-appwiz-remove-question`). In the Hearts window
    Tahoma's line runs past the box's right edge (the box keeps the classic size).
- Rename box (98 "Test text": label box 90..134 at 116; box 88..138 at 112..128): a 1-pixel black
  frame, white inside; left x = the label box's left - margin + 2, width = the text + 2 x margin
  + 2, margin 4 (MS Sans Serif) or 5 (Tahoma: "Test text" 85..140 around a 44-pixel text); top =
  the label box's top - 4, the text's row 2 pixels lower, height 13 + 4 for one line; 95 and 98
  with several lines: top - 6, the text 3 lower, 13 per line + 8 (2000 keeps + 4). The text
  centered, all of it selected at first (000080 / 0A246A, white). Caret black, 13 tall, 2 pixels
  wide in 95 and 98, 1 in 2000. The picture shows plain (not selected) meanwhile.
- Cut picture (a text file's, selected or not, the label unchanged): 95/98 each channel half
  the picture's and half the desktop's, rounded down (FFFFFF on 008080 7FBFBF, C0C0C0 60A0A0);
  2000 each in 5 bits: (p >> 4) + (d >> 4), widened by v << 3 | v >> 2 (FFFFFF on 3A6EA5
  94ADCE, 000000 183152, C6C6C6 7B94B5).
- Create Shortcut: "Shortcut to Test text" (the shown name), selected, in the next free cell.

## The extension warning
Read off the Reference PCs at 800x600 True Color (`private/reference/refs/vm/<era>-truecolor-renext-*`,
2026-11-12, `private/probes/rename-ext/r.ps1`; extensions shown: 95 My Computer > View > Options >
View, "Hide MS-DOS file extensions for file types that are registered"; 98 Start > Settings >
Folder Options > View and 2000 `control folders` > View, "Hide file extensions for known file
types"; the same in all three unless said):
- A USER message box (MB_YESNO | MB_ICONEXCLAMATION), title "Rename", the words "If you change
  a filename extension, the file may become unusable." / empty line / "Are you sure you want to
  change it?". 95 and 98 389x126, 2000 398x126 (Tahoma is wider). Window pixels, frame included:
  the 32x32 warning picture at 14,33 (the one Solitaire's "Deal Again?" box shows); the text's
  13-pixel rows from 62,33 (2000 65,33), 13 per line; Yes 116,89 (2000 120,89) and No 81 to its
  right, both 75x23; Yes focused and default; the title bar's X grayed (98's and 2000's gradient
  runs up to it). 2000 underlined Y and N, the name having been typed.
- Place: x = (screen width - window width + 7) / 2, y = (screen height - window height + 17) / 2,
  rounded down (209,245 and 204,245 on 800x600; Solitaire's 185x119 box at 311,249 fits the same
  rule).
- When: a file whose old extension is a registered type, renamed to another extension or to
  none (".txt" to ".dat", ".txt" to nothing). Not: an old extension that is no registered type
  (".dat" to nothing or to ".txt"; on 98 also after giving ".dat" an empty registry key, and
  after pointing it at a type that does not exist or exists with nothing in it), an extension
  added to a name without one, only the case changed (".txt" to ".TXT"), a folder ("x.txt" to
  "x.dat"), a shortcut ("Shortcut to a.txt" to "s.dat": the hidden ".lnk" stays).
- Meanwhile the rename box stays, the typed name in it without selection or caret.
- After No the box is open again, all selected: 95 and 98 with the name typed, 2000 with the old
  name. 95/98's box for "a.dat" typed over the two-line "New Text Document.txt": while the
  warning is open top = label box top - 3 (333 for a label row at 336), the text 2 lower,
  13 + 8 tall; after No 13 + 4 tall, top = label box top - 1, the text 2 lower. 2000's box after
  No (two lines again) stood 4 pixels lower than a freshly opened one (not copied). Esc then
  closes it with the old name; Yes renames.
- Shift+Del, captured for later (`*-renext-shiftdel-*`, answered No): file "Confirm File Delete"
  ("Are you sure you want to delete 'a.TXT'?"), folder "Confirm Folder Delete" ("Are you sure you
  want to remove the folder 'x.dat' and all its contents?", 2000 wrapped after "its"), two items
  "Confirm Multiple File Delete" ("Are you sure you want to delete these 2 items?"); all with the
  deleted-for-good picture (sheets with a red "!") and the delete windows' layouts, Yes focused.

## Folder windows (Windows 95)

Measured on the Windows 95 Reference PC at 800×600 True Color (`private/reference/refs/vm/win95-truecolor-folder-*.png`,
40 captures taken with `private/probes/folders/f.ps1`; pixels read with `runs.ps1`, `winrect.ps1`,
`menucorner.ps1` there). Compared by `cargo compare-refs` (`vm-win95-folder-*`, 22 cases, 0 pixels).

- **Frame**: a sizable window's, 4 pixels (DFDFDF/FFFFFF top-left, 808080/000000 bottom-right, then
  2 rows of face); caption 4..21, menu bar titles as every program's (moved in by the wider frame),
  the list's sunken edge from y 42 (808080 and 000000 outside, FFFFFF and DFDFDF inside), its white
  inside from (6, 44). Maximized: no frame (as Solitaire).
- **Icons**: the desktop's 75-pixel cells, the first cell's corner at the list's inside corner, the
  picture 21 and 2 into the cell, labels as on the desktop but black on white; rows from the left,
  as many columns as fit the list's inside (beside a vertical scroll bar when the icons need one:
  `t26` has 6 in 478 − 16). Selected: the desktop's look (picture averaged with 000080, label white
  on 000080); another window in front: no selection and no focus frame shown (`mc-inactive-sel`). A
  new window has the focus frame on its first icon, nothing selected.
- **Resizing**: the icons stay where they are (`pf-narrow`: 265 → 175 wide kept three columns);
  scroll bars come. The scroll bars' whole is the icons' extent plus 2 pixels right and down (the
  thumbs of `pf-narrow` and `t26` match only so). Left arrow: its triangle one pixel further left
  than the right arrow's mirror.
- **Status bar**: 19 rows above the frame's bottom 4 (2 face, then 17-row parts); the first part
  144 wide from the frame's inside, a 2-pixel gap, the second to the inside right edge; parts sunken
  1 pixel (808080 top-left, FFFFFF bottom-right); text 4 in from the part's outer left edge, 2 below
  its top. The size grip: three diagonals of one white and two 808080 pixels in a 12×12 square at
  (w − 17, h − 17), the corner cleared to face first; text stops 2 (a part's) or 3 (menu help)
  pixels before it. While a menu entry is highlighted: its help text alone, no parts, 3 in from the
  frame's inside.
- **Words** (shell32's string table, read from the PC's SHELL32.DLL): "%s object(s)", "%s object(s)
  (plus %s hidden)", "%s object(s) selected", "Free Space: %s,  Capacity: %s" (two spaces), sizes
  "%s bytes" under 1000, else three digits and KB/MB/GB right after ("939KB", "2.63MB"); whether
  the last digit is cut off or rounded is not settled (Bevel95 cuts it off). Nothing selected: the
  count and the size of every file, hidden ones too (C: "5 object(s) (plus 13 hidden)", "939KB");
  a file selected: its size; a folder: nothing; a drive in My Computer: its free space.
- **First size**: icons in a near square (columns = √n rounded up, rows as needed): width 40 + 75 ×
  columns, height 69 + 75 × rows, at least 210 × 201, at most 520 × 412 (65% and 412/600 of the
  screen). Measured: 0, 1, 2 items 210×201; 3, 4 210×219; 5 265×219; 7 265×294; 10 340×294; 17
  415×369; 26 490×412 (scroll bar). A folder of 96 items opened in List view at 520×412 (List view
  is not built; Bevel95 shows large icons).
- **Place**: new windows cascade 22 pixels a step down and right, 0 to 132 then 0 again (the first
  after boot at 44); a folder's window opens again where it was closed, at its size (Windows 95
  remembered it; `cursors-moved-reopened`).
- **Behaviour**: a double-click on a folder opens a new window; on a folder whose window is open,
  that window comes forward as it was (`mc-dblclick-c-open`); Backspace opens the parent (or brings
  it forward: `c-backspace`); Backspace in My Computer showed a message box "You are at the top level
  and cannot go up another level. To see the desktop, minimize any open windows." (`mc-backspace`;
  not built).
- **Menus** (rows compared with Windows' fuller menus): File with nothing selected (My Computer):
  Create Shortcut, Delete, Rename, Properties (grayed), Close; a drive: Open (bold), Explore, Find...,
  Format..., Create Shortcut, Delete and Rename grayed, Properties, Close; a folder: Open, Explore,
  Find..., Send To, New, ...; a file: Open, Print, Send To, New, ...; Edit: Undo, Cut, Copy, Paste,
  Paste Shortcut, Select All, Invert Selection (shortcuts Ctrl+Z/X/C/V/A); View: Toolbar, Status Bar,
  Large/Small Icons, List, Details, Arrange Icons, Line up Icons, Refresh, Options...; Help: Help
  Topics, About Windows 95; the empty area: View, Arrange Icons, Line up Icons, Paste, Paste
  Shortcut, (New,) Properties. File menu at (frame + title.x, title.bottom), as every menu bar's.
  The New menu's kinds of file (Text Document and so on) were drawn 2 pixels further left and 1
  higher than its other rows (not copied; that row is left out of its comparison).
- **Pictures**: shell32.dll's 16-color icons, exact: 3½" floppy (group 7), 5¼" (6), removable (8),
  hard disk (9), network (10), CD-ROM (12), RAM disk (13), Control Panel (36 = 137), Printers
  (38 = 138); title bars: My Computer's and the open folder's 16×16 (as on task buttons), a drive
  window its drive's 16×16. Gray folders in some captures are the virtual PC's drawing.

## Folder windows (Windows 98 and 2000)

Measured on the Windows 98 and 2000 Reference PCs at 800×600 True Color with the web view off
(`private/reference/refs/vm/win98-truecolor-folder-*`, 51 captures, `win2000-truecolor-folder-*`, 31; taken with
`private/probes/folders/f.ps1`, pixels read with `private/probes/folders2/runs.ps1`, `bbox.ps1`,
`split.ps1`). Compared by `cargo compare-refs` (`vm-win98-folder-x-*`, `vm-win2000-folder-x-*`, 26
cases, 0 pixels). Window pixels from its top-left corner, frame f = 4 (0 maximized).

- **Rebar**: an etched rectangle from (f, f + 19) to the frame's inside right, 92 rows (98) or 74
  (2000): outer 808080 top-left / FFFFFF bottom-right, inner the other way round. Bands from x f +
  2: menu band y f + 21, 22 rows; toolbar band 2 rows lower, 40 rows (98) or 22 (2000); address band
  2 rows lower, 22 rows. Between bands an etched line (808080 from x f + 2, FFFFFF from f + 1, both
  to the right edge less 3). Each band's gripper: a raised 3-pixel bar at x f + 4 from 2 rows below
  the band's top to 2 above its bottom. The list's sunken edge 3 rows below the rebar (98: y 118,
  2000: 100), x from f as in 95.
- **Throbber**: 38 × 22 at the menu band's right end (the rebar's inside right − 38), black with the
  logo at rest (cut), after an etched vertical line (808080, FFFFFF) whose highlight goes one row
  further down into the band's line.
- **Menu titles** (flat buttons): from x f + 11, each its name's width + 16 wide, 19 high one row
  below the band's top; name 8 in, 3 down. Under the pointer raised (FFFFFF top-left, 808080
  bottom-right), while its menu is open sunken, the name 1 down and right. 98 always underlines
  access keys here; 2000 once a key has been pressed. Menus open at (title x, title bottom).
- **Toolbar** from x f + 11. 98: buttons 54 × 40, Back and Forward 53 + 14 for the arrow;
  separators 8 wide, their etched line at +3/+4, 2 rows in from the band's top and bottom. Picture
  20×20 at +17 (Back, Forward +18), 3 down; name centered in 54, its cell 24 down; arrow a 5×3
  triangle at the arrow part's +4, 19 down, black even when grayed. 2000: 22 high, Back 50 wide
  (picture at +4, 3 down; "Back" 23 in, 4 down) + 13 for the arrow, Forward 24 + 13, Up and Delete
  24; the arrow at +4, 10 down, etched when grayed. Under the pointer: the picture in color and a
  1-pixel raised edge (on both parts of a split button); pressed: sunken, picture and name 1 down and
  right; a split button pressed has both parts sunken (98: the button's edge two columns wider and
  the arrow's left edge drawn over it; 2000: the arrow moves 1 down and right too). Grayed: the
  etched picture, the name etched.
  Undo (2026-11-16): 98 between two separators after Paste (button x 381 of a window at 0, 0,
  `win98-truecolor-folder-mycomputer`, `-hot-undo`), 2000 the 24-wide button right after Delete
  (x 528 of a window at 110, 110). Never seen grayed: plain in every capture, also in fresh windows.
  98 cuts the toolbar 4 pixels before the band's end (its Properties showed only the "P"'s stem
  in a window 512 wide).
- **Address band**: "Address" at x f + 11, 5 down (2000: 4; "A&ddress" underlined in 2000 once a
  key was pressed); the combo box from the name's end + 4 to the rebar's inside right − 4 (2000:
  − 49, then Go: a flat button 43 × 22 from the combo's end + 2, picture at +3/+3, "Go" at +23/+4),
  2-pixel sunken edge, white; its picture 16×16 at the inside's +1/+1 (98's had its bottom row
  clipped: drawn at +1/+2 it lost the last row), the text at +21/+3; the arrow button 16 wide at
  the inside's right, pushed in while the list is open. Clicked: the whole text selected (a
  selection-colored band 13 rows high under the text).
- **Address list**: a 1-pixel black frame from the combo's left edge below it; rows 16 high from the
  frame's top + 1; picture at the frame's + 4 + 10 per level, name 20 to its right, 2 down. 98's
  list was as wide as 532 pixels and reached past the window (Bevel95: the combo's width, inside the
  window, scrolled to the highlighted row); 2000's highlights the place shown: its name on the
  selection color (w + 2 wide, 15 rows, from one row down) with a dotted focus frame, its picture
  tinted (not copied: drawn plain).
- **Status bar**: 20 rows: 2 face rows, then parts 18 high; 98: 240 | the rest | 218, 2000: the
  rest | 76 | 153, 2 pixels apart. Words 2 in and 1 down (2000: 1 and 1); the zone part: My
  Computer's picture at +2 (2000 +1), "My Computer" at +22 (2000 +21), 1 down. Sizes 98 "1.02MB",
  2000 "59.2 KB"; 2000 with one file selected: "Type: Application Size: 59.2 KB".
- **Wording**: titles: My Computer, Desktop, a drive's name (98 " (C:)" with a leading space when it
  has no label, 2000 "Local Disk (C:)", "Compact Disc (D:)"), a folder's name. Address: 98 a folder's
  path ("C:\WINDOWS", "C:\"), 2000 its name ("WINNT", "Local Disk (C:)"). My Computer: 98 drives,
  Printers, Control Panel (Dial-Up Networking, Scheduled Tasks: no counterpart); 2000 drives,
  Control Panel.
- **Behaviour**: a double-click on a folder shows it in the same window; Back grayed at the start,
  Forward at the end; Backspace = Up and forgets Forward; Up from a drive: My Computer; from My
  Computer: grayed in 98, the Desktop in 2000. After going somewhere, 2000 shows the focus frame on
  the first icon (a new window shows none). The little arrows list up to 9 places, the nearest
  first. Typing into 98's address bar completed the text inline (not copied).
- **First size**: 98 by its icons: 31 + 75 per column × 117 + 75 per row (5 items 256 × 267, 8
  items 256 × 342); 2000 680 × 556 at 800×600, cut to the work area where it opened; new windows
  cascade 22 a step (2000: 110, 132). Flagged: 98's smallest and largest new window.
- **Menus' help texts** (read off the status bar): 98 File's "Open"/"Explore" (the verbs' own),
  "Creates shortcuts to the selected items." ... "Closes the window."; titles "Contains Edit
  commands", "Contains commands for manipulating the view", "Contains commands for browsing to
  various pages."; Go "Goes back one step.", "Goes forward one step.", "Goes up one level."; 2000
  "Contains edit commands.", "Goes to the previous page."; View's Refresh 98 "Refresh the contents
  of the current page.", 2000 "Refreshes ...". Access keys: 98 "&Status Bar", 2000 "Status &Bar",
  "G&o To".

## Explorer's tree

Measured on the three Reference PCs at 800×600 True Color (`private/reference/refs/vm/<era>-truecolor-tree-*.png`,
43 captures taken with `private/probes/tree/t.ps1`; 98 with "as Web Page" off, 2000 with classic
folders, 95 and 98 in Large Icons). Compared by `cargo compare-refs` (`vm-*-tree-*`, 15 cases, 0
pixels). Window pixels from its top-left corner, frame f = 4.

- **The window**: 95 and 98 600 × 411 (95 at 44, 44: the cascade's first place; 98 at 0, 0), 2000
  680 × 458 at 110, 110. Title "Exploring - <place>" (95, 98; 98's " (C:)" gives two spaces),
  2000 the place's name; the Explorer's picture (explorer.exe 101: 95 its 16-color image, 98 and
  2000 their 256-color one) in the title bar and on the task button (2000 only while the tree
  shows). 98's Explorer started without a status bar (Bevel95: the folder windows' one setting).
- **The panes** start where the list would (95: f + 38; 98 and 2000: the list's top). 95: "All
  Folders" a 1-pixel sunken box (808080 top-left, FFFFFF bottom-right) 192 × 19, its text 4 in and
  2 down; one face row; the tree in a 2-pixel sunken edge to the status bar; the bar between the
  panes 3 wide; "Contents of '<place>'" over the icons the same way. 98 and 2000: the bar's frame
  (sunken outside, raised inside, 1 pixel each) 196 (2000: 200) wide; its caption 20 rows from the
  frame's +2, an etched line under it (808080 at +22, FFFFFF at +23), the tree from +24 without an
  edge; caption text 98 "All Folders" at +13/+6 (from the frame), 2000 "Folders" at +8/+5; the
  close button 20 × 17 at (w − 25, 4) (2000: (w − 23, 3)), flat, raised under the pointer, sunken
  pressed, its "X" 8 × 7 at +6/+5 (pressed +1/+1); the bar between the panes 4 wide. The panes'
  widths stay at every window size (192/196/200 at 600 wide and maximized at 800).
- **Rows**: Windows' tree view (see "Trees"): rows of 16 from the tree's inside, the Desktop at 0
  without lines or box; labels cut at the edge, the tree scrolls across (its whole: the widest
  label's box); scroll bars as the list's. Selected with the keyboard: label on the selection color
  with the focus rectangle (2000: no rectangle until a key was pressed); without the keyboard
  nothing shows; a selected folder shows the open folder. 95's 16 × 16 folders are shell32's groups
  4 and 5 (yellow on a gray checkerboard; some folders came out plain gray: the virtual PC's
  drawing), Desktop explorer.exe 103, Printers shell32 38; 98's and 2000's are the address bar's.
- **What opens first**: 95 and 98 the Windows drive, opened, the tree down to it; 2000 My Documents.
  Opening a row scrolls as little as needed for its last row to show, the row in sight
  (`win95-…-tree-windows`). The splitter drag: 95 a 4-pixel band of every other pixel inverted
  following the pointer (98 drew a 1-pixel dotted line; Bevel95 the band in every look); let go,
  the pane takes the width; the icons keep their places (a scroll bar comes).
- **Status bar** with the tree: 95 "939KB (Disk free space: 284MB)" in its right part, 2000 "1
  object(s) (Disk free space: 2.05 GB)" in its first.
- **2000's Folders button**: 66 × 22 after Up's separator (Bevel95 leaves Search out, so it stands
  where Search stood), its picture 17 × 17 at +4/+3 (gray, in color under the pointer or while on),
  "Folders" at +23/+4; while the tree shows: sunken with a checkerboard of white and face color
  inside a face border of 1 (none under the pointer), the picture and name 1 down and right.
- **Menus**: on a row Explore (bold), Open, Find... | Send To | Cut, Copy | Create Shortcut, Delete,
  Rename | Properties (a drive: Explore, Open, Find..., Format..., Create Shortcut, Properties);
  98's View > Explorer Bar: Search, Favorites, History, Channels, All Folders | None (the one in
  effect with a dot); 2000's: Search, Favorites, History, Folders | Tip of the Day.
- **A drive without a disk**: 95 a message box titled as the window, 189 × 126 at the screen's
  middle: the error picture at 14, 33, "A:\ is not accessible." / "" / "The device is not ready."
  from 62, 33, Retry (default) at 17, 89 and Cancel at 98, 89, each 75 × 23. 2000 "Insert disk", 347 ×
  137: the drive's picture at about 14, 26, "Please insert a disk into drive A:." at 108, 33,
  Cancel (default) at 257, 98. After Cancel the tree shows the place shown before.
## Folder views (Small Icons, List, Details)

Measured 2026-11-14 on the three Reference PCs (320 captures `private/reference/refs/vm/<era>-truecolor-view-*`,
`private/probes/views/v.ps1`; every capture's test folder and window in `private/probes/views/<era>-notes.txt`).
Checked by 18 compare-refs cases `vm-<era>-view-*` (0 differing pixels). Coordinates are from the
list's inside corner unless said.

| | 95 | 98 | 2000 |
|---|---|---|---|
| Row height (every small view) | 17 | 17 | 17 |
| 16x16 picture | row top, at the left (Details: 2 in) | same | same; Details 1 lower |
| Label box | after the picture, text + 4 wide (Details: from 18 in, text + 8), the whole row | same | same |
| Text | 2 in; 2 down (Small Icons: 0 down) | same | same |
| Small Icons grid | 112 across (Large Icons' grid places kept); after Arrange Icons > by Name: widest text + 28, as many columns as fit (one capture, 2026-11-23: 89; not built) | widest text + 28 | widest text + 28 |
| List column | widest text + 28 (112 when the window opened in List) | widest text + 28 | widest text + 28 |
| Details header | 17 high: FFFFFF, DFDFDF, face, 808080, 000000 | same | 17 high: FFFFFF, face, 808080, 404040; rows from 19 |
| Details default widths | Name 120, Size 60, Type 120, Modified 120 | same | Name 120, Size 96, Type 120, Modified 120 |
| My Computer's columns | Name 120, Type 150, Total Size 90, Free Space 90 | same | same |
| Header text | 6 in (numbers: 6 from the right), pressed: 1 down and right | same | same; the sort arrow 9 after the text |
| Sort arrow | none | none | etched triangle 8 x 7, 5 below the header's top; up (white base) ascending, down (gray base) descending |
| Cut names | "..." to fit the Name column less 22 | same | same |
| Divider drag | an inverted 1-pixel line from the header's top to the list's bottom at the new edge; columns move at the release | same | same |
| Double-click on a divider | Name: widest text + 24 (209 for the test name) | same | 218 (Tahoma) |
| Sizes | KB rounded up, commas: "0KB", "1,600KB" | same | "2,328 KB" |
| Dates | M/D/YY h:mm AM | same | M/D/YYYY h:mm AM |
| Selected | label 000080 / white; picture half 000080 | same | 0A246A; picture in 5-bit steps (7B8CAD for white) |
| Window without the keyboard | no selection | no selection | selection in the face color D4D0C8, black text, plain picture |
| Header click | sorts ascending (Modified newest first), again: exactly reversed, folders last; the selection goes, the focus stays | same | Modified oldest first |
| Line up Icons, Auto Arrange | grayed in List and Details | same | same |
| Opening view | Large Icons up to 77 items (78 and 79 not tried), List from 80; remembered per folder; Explorer: its own last view (List at first) | the same window: always Large Icons; a new window on 120 items: List; Explorer as 95 | always Large Icons; per folder, Explorer too |

- Small Icons kept each item's grid place (column and row) when 95 and 98 switched from Large Icons
  (95's three columns stayed three); 2000 put them into rows as wide as the window. 95 painted a long
  label over the next cell's item (later items are painted first). 98 once showed Small Icons 112
  apart after Back (`rule-v1-small-before-beta`): not settled, Bevel95 uses the widest label.
- The Views button: 98's is a split button 53 + 14 wide like Back (picture 18 in, "Views" under it,
  the arrow 4 in and 19 down), the button cycles Large, Small, List, Details; 2000's one drop-down 31
  wide (picture 4 in, the arrow 22 in and 10 down) whose press opens the menu at once.
- The empty area's menu starts with View and a line under it (95's My Computer too).
- The 16x16 shortcut arrow (measured 2026-11-23, `-fileicons-` captures): shell32's own 16x16
  arrow, 2000's gray 848484 (its image list's 5 bits). Not measured: 2000's Thumbnails
  (left out); the menu titles 2000 grays in a window without the keyboard (not built); one pixel at
  the lower left of 98's hot Views arrow (masked in its case).
- Arrange Icons and Line up Icons (measured 2026-11-24, `private/probes/folder-arrange/survey.md`,
  `vm/<pc>-truecolor-arrange-*`): the View menu's group is "Arrange &Icons >", "Lin&e up Icons"
  (95) or "Line &Up Icons" (98, 2000) between lines, in My Computer too; the empty area's menu:
  View > | Arrange Icons >, Line up Icons | (98: a line,) Refresh (98, 2000) | Paste ...
  (2000: Refresh right under Line Up Icons). The submenu: My Computer "by &Drive Letter", "by
  &Type", "by &Size", "by &Free Space"; a folder "by &Name", "by &Type", "by Si&ze", "by &Date";
  a line; "&Auto Arrange" (a check mark while on). Line up Icons and Auto Arrange grey in List
  and Details. The submenus compared whole and exact in nine cases (95 and 98 from the View menu
  and the empty area's menu, 2000's My Computer from the View menu). The grid Line up uses: 75
  by 75 in Large Icons from the first icon's place; a dropped icon is not put on it.
## The web view panel (Windows 98 and 2000 folder windows)

Measured on the Reference PCs, 2026-11-15 (`private/reference/refs/vm/<era>-truecolor-web-*`, notes in
`private/probes/web/<era>-notes.txt`). "Inside" is the area within the list's sunken edge; positions are
from its top-left pixel. No font smoothing anywhere (every text pixel 000000, links 0000FF, 98's
"Warning" FF0000).

| | Windows 98 | Windows 2000 |
|---|---|---|
| Panel width | round(30% of the inside); none under 400 (450 on the warning page); never more than 480, Bevel95's own limit, not measured (30% of 1600, the widest common screen of 98's time; GitHub issue 2: 768 on a 2560-wide window) | 200; none under 400 |
| Without the panel | a 32-row white band above the icons, the title at (18, 3) | nothing |
| Kept for the scroll bar | 16 columns at the panel's right (line and wrapping use width - 16) | the same |
| Corner picture | wvleft.bmp 182 × 237 at (0, 0) | wvleft.bmp 127 × 56 at (0, 0) |
| Place picture (32 × 32) | at (15, 15) | at (12, 11) |
| Title | Verdana 16pt bold (21 px), cell top 52, lines 25 apart, left 15 | Tahoma 13pt bold (17 px), cell top 49, left 12 |
| Line | wvline.gif (168 × 1: FF3300 40, FFCC00 47, 66CC33 42, 0099FF 39) stretched to width - 16, rounded to the nearest column; 30 rows below the title's last cell top | 6699CC, 2 rows, width - 16; 23 rows below the title's cell top |
| Text | Verdana 8pt (11 px) and bold, left 15, 23 rows below the line, lines 13 apart, wraps 15 from the kept column | Tahoma 8pt, left 12, 17 rows below the line, lines 13 apart, paragraphs 12 more, wraps at width - 16 |
| One file | **name.ext** / type / blank / Modified: / date / blank / Size: N bytes (under 1000) or the list's KB | **name** / type / Modified: date / Size: 9.29 KB (none for 0 bytes) / Attributes: (normal) |
| Several | N items selected. / blank / Total File Size: N bytes / blank / names (16 at most) | N items selected. / Total File Size: 2.28 MB / names (not wrapped) |
| Nothing selected | Select an item to view its description. | the same, then "See also:" and links 17 rows apart (My Documents, My Network Places, My Computer) |
| My Computer | the prompt; a drive: bold name, type, Capacity / Used / Free with 12 × 12 legend boxes (C0C0C0, FFFFFF) at 15, text at 34, a 100 × 50 pie (depth 8) 25 rows below the last line | the prompt, a note (FFFFE1, border D3D3D3, text at 13) "Displays the files and folders on your computer", See also with Network and Dial-up Connections; a drive: legend boxes (D4D0C8, FFFFFF) at 28, text at 46, a 120 × 59 pie (depth 9) centered in a 120-row box 26 rows below the last line |
| A drive's own folder | no pie | the pie with nothing selected |
| Pie colors | used part and side DFDFDF, free FFFFFF, outline 000000 | used part and side D4D0C8 |
| Warning page | Warning (bold red) / blank / Modifying the contents of this folder may cause your programs to stop working correctly. / blank / To view the contents of this folder, click **Show Files** (bold link). wvlogo.gif 314 × 331 at the inside's bottom right | This folder contains files that keep your system working properly. There is no need to modify its contents. / blank / To view the contents of this folder, click: Show Files (plain link). wvlogo.gif 299 × 303, its last row one below the inside's |
| Links | underline 12 rows below the cell top, under the spaces between words too; status bar ":Show Files" | the same; status bar the link's description |

Capacities: GB with two decimals, MB whole, a space before the unit ("0.99 GB", "249 MB"), cut
off rather than rounded. Not settled: where 2000 put the first column of icons beside the panel
(8, 16 or 21 pixels in three captures), and 98's shorter label cut beside the panel ("rather lon...").

## Explorer pointers, clicks and messages (2026-11-16)

Measured on the three Reference PCs at 800 × 600 (`private/probes/measure17`, captures
`private/reference/refs/vm/<era>-<depth>-m17-*`; the PCs' clocks run slow, times converted to Windows' own).

| | Windows 95 | Windows 98 | Windows 2000 |
|---|---|---|---|
| Details column line: pointer | comctl32's divider (cursor 106: 2-pixel bar, 2-row shaft, 18 × 18, hot spot the bar's right column and the shaft's lower row) | the same | the same (with 2000's pointer shadow) |
| Column line: where | 8 left to 7 right of the next column's first pixel (16) | the same (press tests) | the same within ±1 |
| Column line: drag | 1-pixel inverted line, columns move on release | the same | live resizing |
| Bar between the panes: pointer | its own split pointer (1-pixel bar 15 high, 3-row shafts; `kit::SPLIT95`) | IDC_SIZEWE | IDC_SIZEWE |
| Bar: where | the 3-pixel bar only | the bar (4) and the tree pane's 2 edge columns | the same as 98 |
| Bar: drag | 4-pixel checkered inverted band | 1-pixel dotted inverted line | live |
| Second click on another item | (not tried) | only selects it | only selects it |
| Slow second click on the selected name | renames (any gap past the double-click time), box about 0.65 s after | the same, about 0.5 s after | the same, about 0.5 s after |
| First click on Name, window sorted by name | order kept, no arrow | order kept, no arrow | order kept, the up arrow already shown |
| Address that cannot be opened | (no address bar) | message titled with the typed text, 494 × 119 for `C:\nothere\nofile` | "Address Bar", 485 × 119 |
| Submenu, pointer onto another parent entry | (not measured) | lit at once, submenu closed about 0.4 s later | (not measured) |

The address message is USER's message box: the error picture at 14, 33, text from 62 in lines
of 13 (moved down to center on the picture when shorter), the box at most 5/8 of the screen wide
(text then wraps), 16 to the right of the widest line, OK (75 × 23) centered 17 under the taller of
picture and text, 14 under it to the bottom. Windows 98 toolbar pictures: SHDOCVW.DLL 4.72.3110
(Internet Explorer 4.01 SP1) has a 16-color set (resources 261/262, 272/273) drawn only in 16-color
mode and a 256-color set (265/266, 276/277) drawn at 256 colors, High Color and True Color; Bevel95's
pictures are the 256-color set.

## Dragging files (2026-11-16)

Measured on the three Reference PCs by a measuring helper (`private/probes/drag18`: `summary.txt`,
`<era>-notes.txt`, the pointers cut into `pointers\`; captures `private/reference/refs/vm/<era>-truecolor-drag-*`;
a second drive from a vvfat disk; times converted to Windows' own: 95 0.892, 98 0.331, 2000 0.840 of
real time). Built in `core::drag`, `winkit::dragdrop`, `winkit::undo`.

| | Windows 95 | Windows 98 | Windows 2000 |
|---|---|---|---|
| Left drag, one drive / another | move / copy | move / copy | move / copy |
| A program (.exe) | shortcut | shortcut | moved like any file |
| Ctrl / Shift / Ctrl+Shift | copy / move / shortcut, the mark changes at once | the same | the same |
| Pointer: move | the arrow, no mark | the same pixels | its own arrow (a row longer) |
| Pointer: copy, shortcut | arrow + 11 × 11 box (808080 left and top, black right and bottom, white inside; a 5 × 5 plus, or the shortcut arrow) at (+11, +18) | the same | the box at (+11, +11) |
| "No" sign | (not cut) | black ring and slash, white outline, 18 × 18 | the same with outline, 20 × 20; hot spot not measured (Bevel95: the middle) |
| Dragged picture, one item | picture as a checkerboard, name in solid black | picture and name 50 % over what is under (black → 7F7F7F on white) | picture selected, about 50 % (black → 878787), the name's box as at the start |
| Several items | dotted outlines (48 × 36 round each picture, a line per name; small views a 16 × 16 square) | the same | the real pictures |
| Over another program | (not tried) | no picture, OLE's pointer only | (not tried) |
| Drop place | a folder, a program, the Recycle Bin, My Computer (refusing: "no" sign) drawn selected only while the pointer is on it; the empty area not marked | the same; a tree row's label selected, the old selection without fill | the same |
| Tree row opening under a drag | (not measured) | at a move after a short rest (not while still, 4.8 s) | after about 1 s still (0.7-1.7 s) |
| Right-drag menu | Move Here, Copy Here, Create Shortcut(s) Here, line, Cancel (M, C, S); bold = what a left drag does | the same | Copy Here first |
| Drop on the Recycle Bin | no question | Delete's own question ("send 'a1' to the Recycle Bin?") | no question |
| Esc; the other button | cancel at once | the same | the same |
| Drop in the same window | (not tried) | Large Icons: the icons move there, remembered | (not tried) |
| Edit's Undo | "Undo Move/Copy/Rename/Delete" (U), no Ctrl+Z; status "Undo Move of 'a3'" | the same; nothing to undo: "Undo  Ctrl+Z" grayed, "Undoes the previous file operation." | "Undo Move  Ctrl+Z" |
| Undo depth; Undo Copy | several steps; asks "Are you sure you want to delete 'a2'?" (delete picture) | the same | the same |
| Undo on the desktop's menu | "Undo Delete" after Paste Shortcut | the same | "Undo Rename  Ctrl+Z" |
| Undo that cannot be done | (not measured) | "Error Renaming File", "Cannot rename file:  File system error (1026)." | "Error Renaming File or Folder", "Cannot rename file: Cannot read from the source file or disk." |
| Toolbar Undo | (no toolbar) | between Paste and Delete | after Delete, before Views |
| A shortcut made by a drag | (not measured) | not undoable | (not measured) |

Under XP's style the picture is drawn the 2000 way (see-through) with XP's own pictures, as the
place it leaves shows them selected (2026-12-07): XP's desktop's (`xp_desktop::dragged_picture`),
a folder window's (Tiles: the tile's 48-pixel picture). XP's own dragged picture (how see-through,
several items) is not measured. PROVISIONAL: the picture tinted as selected (a choice, not measured).

Not measured: the "no" sign's hot spot, tree scrolling at the edges (Bevel95: one row every
150 ms within 16 pixels of the edge, PROVISIONAL), drives in My Computer as drop places, Undo of a
move or copy that cannot be done (Bevel95 uses the rename message's pattern), the undo depth's limit
(Bevel95: 10).
## 16 Colors (2026-11-16)

Measured on the three Reference PCs in 16 colors (95 and 98 at 800×600 through their own display
settings; 2000 at 640×480 with its built-in VGA driver, its own driver having no 16-color mode):
`private/probes/colors16/survey.txt` and the notes beside it, captures `private/reference/refs/vm/<pc>-16color-*`.

- **The emulator's values.** QEMU shows the 16 colors with its own values: 000000, A80057 (maroon),
  00A857 (green), A8A857 (olive), 0000A8 (navy), A857A8 (purple), 57A8A8 (teal), C0C7C8 (silver),
  87888F (gray), the other seven as Windows has them. Bevel95 draws Windows' own values (what a
  real monitor showed); `cargo compare-refs` translates the captures (`sixteen_cases::read_capture`).
- **The 16 colors**, in Windows' (VGA) order, index 0 to 15: 000000 800000 008000 808000 000080
  800080 008080 C0C0C0 808080 FF0000 00FF00 FFFF00 0000FF FF00FF 00FFFF FFFFFF.
- **The looks' colors** (`theme::WIN95_16`, `WIN98_16`, `WIN2000_16`):

  | | True Color | 16 colors | source |
  |---|---|---|---|
  | 95, 98: 3D light | DFDFDF | C0C0C0 | all their captures |
  | 98: active / inactive caption | 000080 → 1084D0 / 808080 → B5B5B5 | 000080 / 808080, plain | Run, Calculator, Minesweeper |
  | 98: Start menu icon squares | BFBFBF / 00007F | the menu's C0C0C0 / 000080 | Start menu |
  | 2000: face and light | D4D0C8 | C0C0C0 | every window |
  | 2000: dark shadow | 404040 | 000000 | every window |
  | 2000: selection | 0A246A | 000080 | menus, Shut Down's list |
  | 2000: desktop | 3A6EA5 | 008080 | desktop |
  | 2000: captions | 0A246A → A6CAF0 / 808080 → C0C0C0 | 000080 / 808080, plain | Run, Shut Down |
  | tooltip | FFFFE1 | 95, 98: FFFFFF with FFFF00 dots; 2000: FFFFFF | 98's and 2000's clock tooltip |
  | grayed label | gray etched with white | 95, 98: plain gray; 2000: etched | Taskbar Properties' Apply (95, 98), Run's OK (2000) |

- **Dotted areas** (95 and 98, `colors16::fill`): a 4×4 ordered (Bayer) pattern of two of the 16. The
  tooltip FFFFE1 is FFFFFF with 2 of 16 pixels FFFF00, at (x mod 4, y mod 4) = (0, 2) and (2, 0)
  counted from the window's corner (98's clock tooltip). Only this one area was measured; any other
  color outside the 16 is filled plain with its table color.
- **Pictures without a 16-color drawing** (`colors16::picture`): never dotted, each pixel one of the 16.
  2000: the nearest color (RGB distance), right for all 32,768 colors tested at 5 bits per channel
  (`private/probes/colors16/win2000/map-16color-5bit.txt`). 95 and 98 (identical): the measured table of
  every color at 6 bits per channel (`core/assets/vga-9x.txt`, from `win98/map-16color-6bit.txt`; each
  channel rounded to the nearest of its 64 steps). Its rough shape: black when the brightest channel
  is below 65; grays 65..160 gray, 161..223 silver, 224.. white; a strongly colored pixel takes the
  channels above half of the brightest, dark (80) or bright (FF). Within one step of a border the
  table and single patches can disagree (TESTTC's 3A6EA5, 4080C0, C08040, 40C080). A pixel below half
  alpha is see-through (a 16-color icon has a 1-bit mask).
- **Selected icon** (all three): every other pixel of the picture navy 000080, the others its own,
  counted from the picture's own corner, which is navy (My Computer on the three desktops).
- **Own drawings**: 98's and 2000's 16-color drawings come from the PCs' own files (4-bit icons of
  SHELL32, EXPLORER, MYDOCS; 98's 16-color toolbar from its screens; 2000's BROWSEUI.DLL strips
  274/275): art/src/colors16.rs (the drawings) and core/src/colors16_art.rs (which picture each belongs to), the match report in 	mp/probes/colors16/match/report.txt.
- **98's web view**: no watercolor picture; the stretched wvline.gif each pixel by 98's rule:
  FF3300 red, FFCC00 yellow, 66CC33 lime, 0099FF aqua (m/win98-16color-folder-mycomputer, row 227).
- **Focus rectangle**: inverting works on the palette number, i → 15 − i (navy → yellow, teal → red,
  silver → gray). The desktop's selected label: yellow on every other pixel, navy between (95, 2000).
  2000's Shut Down list: yellow and black alternating, from its corner.
- **Windows 2000's Shut Down banner** in 16 colors is a drawing of its own (no shadowed swoosh, a
  plain white ground): cut from `vm/win2000-16color-shutdown` (411×77 at 114, 92).
- Pictures that are 16-color drawings in every mode stay as they are: all of 95's icons (its shell
  has only 4-bit icons), the three Start banners, Minesweeper's and Solitaire's pictures and card
  backs, the Calculator.

## 256 Colors (2026-11-20)

Measured on the three Reference PCs at 256 colors, 800×600, each restarted in 256 colors
(`private/probes/colors256/survey.md`, captures `private/reference/refs/vm/<pc>-256color-*`, the
pictures cut by `private/probes/colors256/cut256.ps1`, its report `cut256-report.txt`).

- **The emulator's values.** 95 and 98: Windows' own. 2000: each channel at 6 bits, an odd step 3
  higher (v → (v div 4) × 4, + 3 when v div 4 is odd): D4D0C8 shows D7D0C8, 3A6EA5 386FA7, C0DCC0
  C0DFC0, the halftone 66 / 99 / CC as 67 / 98 / CF; 80 and FF as they are.
- **The looks' colors** (`theme::WIN95_256`, `WIN98_256`, `WIN2000_256`): each look's 16-color theme
  and

  | | 256 colors | 16 colors | source |
  |---|---|---|---|
  | 95, 98: grayed label | gray etched with white (as True Color) | plain gray | Taskbar Properties' Apply, Run's OK |
  | 2000: face and light | D4D0C8 (kept) | C0C0C0 | every window |
  | 2000: desktop | 3A6EA5 (kept) | 008080 | desktop |
  | 2000: dark shadow, selection | 000000, 000080 | the same | Run, the message boxes |
  | 2000: captions | 000080 / 808080, plain | the same | Run, My Computer |
  | 2000: tooltip, infotip FFFFE1 | white, yellow at (0, 0) and (2, 2) of every 4×4 from the area's corner | white | the web view's infotip (`-folder-mycomputer-2`); the clock tooltip not caught: PROVISIONAL |
  | 98: tooltip FFFFE1 | white, yellow at (1, 1) and (3, 3) from the tooltip's corner | white, yellow at (0, 2) and (2, 0) | `win98-256color-tooltip-clock`; 95's: PROVISIONAL, the same |
  | 95: Help topic paper FFFFE2 | white, yellow at (0, 1) and (2, 3) from the topic area's corner | (16 Colors keeps FFFFE2: not built, though its PC dotted it the same) | `win95-256color-calc-help-topic` |
  | 2000: focus rectangle | on 3A6EA5 C0DCC0, on D4D0C8 000000, else as 16 colors | by i → 15 − i | `-desktop-2`, `-msgbox-not-found` |
  | 98: web view line | True Color's (FF3300, FFCC00, 66CC33, 0099FF) | each pixel by 98's rule | `-folder-mc-sel-drive` row 227 |
  | 98: pie and legend | DFDFDF → C0C0C0 (as 16 colors) | | the same capture |
  | 2000: web view line | 6699CC (True Color's) | nearest | `-folder-mycomputer-2` |
  | 2000: infotip edge | D7D7D7 (the browser's gray) | silver | the same |

- **Pictures cut from the captures**: 98's watercolor (182×237 at the panel's corner, 6,120 of
  `win98-256color-folder-mc-sel-drive`: 28,988 pixels shown, 14,146 filled, mostly the 48 columns
  right of the 134 the panel showed, nearly all white: PROVISIONAL); 2000's corner picture (127×56
  at 6,102 of `win2000-256color-folder-mycomputer-2`: 6,196 shown, 916 filled under the folder's
  picture and the title: PROVISIONAL); the throbbers (38×22: 98's at 468,25, 2000's at 636,25);
  2000's Minesweeper title-bar picture (16×16 at 85,84 of `-mine-new`).
- **As 16 colors**: every icon and toolbar picture's 16-color drawing (hot ones too: 98's hot Cut
  compared, 0 pixels), 2000's Go button (line art, its face D4D0C8), the Start menus and banners,
  Run, Shut Down (2000's own 16-color banner), Calculator, Minesweeper (98), Date/Time, Taskbar
  Properties (its preview's face and desktop kept on 2000), Quick Launch.
- **PROVISIONAL**: the HTML Help pages (each pixel by the 16-color rule; the PCs dithered them in the
  browser's halftone colors by a rule not found), the filled pixels of the two web view pictures,
  grayed menu entries etched on 95 and 98, the tooltips named above, 2000's throbber's dark gray
  171717 (as shown; Windows' own value lies between 141414 and 171717).
- **Comparison cases** (`core/tests/twofiftysix_cases`), masks and why: 98's web panel: the pie,
  the folder's picture in the panel (the PC's), and the panel's bottom (98 gave it a horizontal
  scroll bar there and a shorter thumb; Bevel95's panel has none, a layout matter of True Color as
  well); 2000's web panel: the folder's picture; the folder toolbars: what Bevel95 leaves out, as in
  the True Color cases; 98's hot Cut: the pointer; Run: inside the command line; the bars: the
  clock's time; 2000's Taskbar Properties: "Use Personalized Menus" (alive on its PC, always grayed
  in Bevel95); 95's Taskbar Properties: "Show clock" (as in 16 colors); 2000's Shut Down: the
  question's underline; 95's Help topic: compared down to the five steps (the shared book's lines
  reflow below), its glossary link "operators" and step 5's "=." (CALC.HLP's own text).
## Reference screenshots

None of these files are in the repository (they are Microsoft's pictures).
[`tools/fetch-refs.ps1`](../tools/fetch-refs.ps1) downloads them all into `private\reference\refs` (kept
out of git), which `cargo compare-refs` reads (`BEVEL95_REFS` can name another folder). The Toasty Tech files have every system color shifted by a fixed amount
(for example `#BFB8BF` for `#C0C0C0`); the script also writes copies with the colors swapped
back (`-shiftedcolors.png` → `-fixedcolors.png`), which is what the comparison reads.

| # | File (as the comparison expects it) | Source | Shows |
|---|---|---|---|
| S1 | `win95-rtm-desktop-startmenu-programs-open-taskbar-640x480.png` | [GUIdebook](https://guidebookgallery.org/pics/gui/desktop/full/win95.png) | Windows 95 desktop: Start menu with Programs open, pressed Start button, clock |
| S2 | `win95-rtm-taskbar-3tasks-1active-clock-640x28.png` | [GUIdebook](https://guidebookgallery.org/pics/gui/system/managers/running/win95.png) | Windows 95 taskbar: Control Panel active, Dial-Up Networking, Calculator, "1:49 PM" |
| S3 | `win95-rtm-startmenu-programs-accessories-multimedia-cutout-624x292.png` | [GUIdebook](https://guidebookgallery.org/pics/gui/system/managers/applicationmanager/win95-1-2.png) | Start > Programs > Accessories > Multimedia (screen offset 2, 188) |
| S4 | `win95-rtm-startmenu-nohighlight-cutout-164x261.png` | [GUIdebook](https://guidebookgallery.org/pics/gui/system/managers/applicationmanager/win95-1-1.png) | The Start menu alone and the pressed Start button (offset 2, 217) |
| S5 | `win95-startmenu-4level-cascade-640x480-shiftedcolors.png` | [Toasty Tech](http://toastytech.com/guis/win95startmenu.png) | Four-level cascade |
| S6 | `win95-desktop-contextmenu-new-submenu-640x480-shiftedcolors.png` | [Toasty Tech](http://toastytech.com/guis/win95desktop2.png) | Desktop right-click menu with "New" open |
| S7 | `win95-taskbar-contextmenu-640x480-shiftedcolors.png` | [Toasty Tech](http://toastytech.com/guis/win95tile.png) | Taskbar right-click menu |
| S8 | `win95-startbutton-contextmenu-640x480-shiftedcolors.png` | [Toasty Tech](http://toastytech.com/guis/win95startexplore.png) | Start button right-click menu (bold default item) |
| S9 | `win95-taskbar-4tasks-1active-640x480-shiftedcolors.png` | [Toasty Tech](http://toastytech.com/guis/win95desktop3.png) | Four shrunk task buttons |
| S10 | `win2000pro-desktop-startmenu-open-taskbar-800x600.png` | [GUIdebook](https://guidebookgallery.org/pics/gui/desktop/full/win2000pro.png) | Windows 2000 desktop, Start menu with Windows Update selected (a tooltip covers part of it) |
| S11 | `win2000pro-taskbar-quicklaunch-3tasks-1active-tray-800x28.png` | [GUIdebook](https://guidebookgallery.org/pics/gui/system/managers/running/win2000pro.png) | Windows 2000 taskbar: Control Panel active, Calculator, NetMeeting, "1:11 PM" |
| S12 | `win2000pro-startmenu-programs-accessories-cutout-441x302.png` | [GUIdebook](https://guidebookgallery.org/pics/gui/system/managers/applicationmanager/win2000pro-1-2.png) | Start > Programs > Accessories (offset 2, 297 on 800×600) |
| S13 | `win98-desktop-startmenu-favorites-channels-taskbar-640x480.png` | [GUIdebook](https://guidebookgallery.org/pics/gui/desktop/full/win98.png) | Windows 98 desktop: Start > Favorites > Channels open (a tooltip covers part of it), pressed Start button with its focus rectangle |
| S14 | `win98-taskbar-quicklaunch-3tasks-1active-tray-640x28.png` | [GUIdebook](https://guidebookgallery.org/pics/gui/system/managers/running/win98.png) | Windows 98 taskbar: Quick Launch, Scheduled Tasks, Drive Converter (no icon), Calculator active, "3:15 PM" |
| S15 | `win98-startmenu-programs-accessories-communications-cutout-564x405.png` | [GUIdebook](https://guidebookgallery.org/pics/gui/system/managers/applicationmanager/win98-1-2.png) | Start > Programs > Accessories > Communications (16 colors; offset 2, 73) |
| S16 | `win98-startmenu-nohighlight-cutout-168x405.png` | [GUIdebook](https://guidebookgallery.org/pics/gui/system/managers/applicationmanager/win98-1-1.png) | The Windows 98 Start menu alone (16 colors; offset 2, 73) |
| S17 | `win98se-startmenu-nohighlight-cutout-194x364.png` | [GUIdebook](https://guidebookgallery.org/pics/gui/system/managers/applicationmanager/win98se-1-1.png) | Windows 98 Second Edition's Start menu (16 colors, slightly off: `#C3C3C3` for `#C0C0C0`): only for [D8](#discrepancies), not compared |

Dialogs (in the `dialogs` subfolder):

| # | File | Source | Shows |
|---|---|---|---|
| D1 | `win95-run-dialog-347x163.png` | [GUIdebook](https://guidebookgallery.org/pics/gui/system/features/run/win95.png) | Windows 95 Run, empty |
| D2 | `win95-shutdown-dialog-347x222.png` | [GUIdebook](https://guidebookgallery.org/pics/gui/startupshutdown/shutdownwindow/win95.png) | Windows 95 Shut Down Windows |
| D3 | `win2000-run-dialog-347x179.png` | [GUIdebook](https://guidebookgallery.org/pics/gui/system/features/run/win2000pro.png) | Windows 2000 Run |
| D4 | `win2000-shutdown-dialog-417x269.png` | [GUIdebook](https://guidebookgallery.org/pics/gui/startupshutdown/shutdownwindow/win2000pro.png) | Windows 2000 Shut Down Windows |
| D5 | `win2000-logoff-dialog-288x123.png` | [GUIdebook](https://guidebookgallery.org/pics/gui/startupshutdown/logout/win2000pro.png) | Windows 2000 Log Off Windows |
| D6 | `win98-logoff-dialog-288x123.png` | [GUIdebook](https://guidebookgallery.org/pics/gui/startupshutdown/logout/win98.png) | Windows 98 Log Off Windows (also: the focus rectangle on a button) |
| D7 | `win95-run-dialog-typed-text-ok-enabled-347x163-shiftedcolors.png` | [Toasty Tech](http://toastytech.com/guis/win95rununc.png) | Run with text typed |
| D8 | `win95-shutdown-dialog-dimmed-desktop-640x480-shiftedcolors.png` | [Toasty Tech](http://toastytech.com/guis/win95shutdown.png) | Shut Down over the dimmed screen: where it sits, how the screen dims |
| D9 | `win98-run-dialog-347x163.png` | [GUIdebook](https://guidebookgallery.org/pics/gui/system/features/run/win98.png) | Windows 98 Run, empty, caret blinked off |
| D10 | `win98-shutdown-dialog-323x192.png` | [GUIdebook](https://guidebookgallery.org/pics/gui/startupshutdown/shutdownwindow/win98.png) | Windows 98 Shut Down Windows, Stand by chosen |

Rejected: Wikipedia's "Windows 95 taskbar screenshot" (reduced to 16 colors), first-run
screenshots with off colors, and 15/16-bit captures (colors like `#D6D6CE` instead of
`#D4D0C8`). The preliminary *Windows Interface Guidelines for Software Design* (Feb 1995) gives
the bevel rules used above but no pixel sizes for menus or the taskbar.

## Discrepancies

Where the sources disagree. The screenshots win; RetroBar's value was used where no
screenshot shows the thing.

| # | What | RetroBar | 98.css | Screenshot (used) |
|---|---|---|---|---|
| D1 | Outer bottom/right line of buttons | `#000000` | `#0a0a0a` | `#000000` |
| D2 | Text color | `#000000` | `#222222` | `#000000` |
| D3 | Bottom/right line of the clock well | `#FFFFFF` | `#dfdfdf` | `#FFFFFF` |
| D4 | Font | TrueType "Microsoft Sans Serif" | a web conversion | the real bitmap font, drawn by GDI: matches the screenshots glyph for glyph |
| D5 | Gap between a task button's icon and its label | 3 | n/a | **2** |
| D6 | Space left / right of the clock text | 95: 8 / 8; 2000: 13 / 10 | n/a | **neither: a fixed-width clock part (widest time + 10, or + 19 in 2000) with the time centered**, which gave 9 / 8 and 13 / 13 for the screenshots' times (Reference PC, three times of day) |
| D7 | Windows 95 clock text height | baseline 12 (centered, no nudge) | n/a | **13**, 1px lower than the labels |
| D10 | Narrowest task button | 45, then 82 with scrolling | n/a | **22** (v86: just the icon, then the scroll arrows) |
| D11 | Pixels left over when buttons share a crowded row | spread one each over evenly spaced buttons | n/a | **all buttons equally wide**, the rest stays empty (v86) |

Between the screenshots themselves:

| # | What | Disagreement | Used |
|---|---|---|---|
| D8 | Windows 98's Start menu | 98 (first edition: S13, S15, S16, and Toasty Tech's `win98start.png`) has **36**-pixel items and a spare row at the bottom; 98 Second Edition (S17, and its 16-color cascade cut-out) has **32**-pixel items like 95 and no spare row | first edition: the look most screenshots show |
| D9 | Windows 98's title bar gradient | settled 2026-11-09: the first rule reproduced Log Off (D6) and Shut Down (D10) but was a shade off on Run (D9); the rule fitted to the Reference PC's windows reproduces all three | the new rule ([Windows 98](#windows-98)); D9's title bar is compared whole |
| D12 | The scroll arrows' triangles | the emulated "Windows 95" (its own drawing code, Internet Explorer 4's taskbar) puts the up arrow of a 16×11 button 1px higher than Windows 98 does | Windows 98's (Windows 11 draws them the same way) |
| D13 | A grayed-out push button's label | the emulator's Windows 95 (256 colors) and 98 (16 colors) draw a grayed Apply flat gray; GUIdebook's full-color Run dialogs (95 RTM, 98, 2000) draw grayed OK etched | etched (full color is what Bevel95 shows); compare-refs leaves those labels out of the emulator cases |
| D14 | Windows 2000's Search access key | the GUIdebook Start menus show no underlines; the emulator's keyboard-opened menu underlines the **c** ("Sear&ch") | Sear&ch (was Sea&rch) |
| D15 | Windows 98's Start menu with small icons vs its cascading menus | icon 2px in and label 9px after it, arrows 5px from the edge (the emulator's Start menu) vs 5 and 2, arrows 4px (GUIdebook's cascades) | each as measured: `start_small` and `small` in theme.rs |
| D16 | Windows 2000's Tahoma | GUIdebook's screenshots (S10–S12) match today's Tahoma letter for letter (but "y"); the Reference PC's Windows 2000 SP4 draws a few letters a pixel narrower or wider (bold "O" and space one wider; "Task " one narrower), while its clock's digits match | today's (with S10–S12's "y"); the Reference PC's menus are measured for their geometry only |
| D17 | Windows 98's notification area, one icon vs two | Screenshot S14 alone fits an 18-pixel step with the clock's text 9 after it | **17** from the Reference PC's two icons, with the clock's part fixed and centered (fits S14 too) |

## Flagged for your eyes

Things no screenshot settles. Compare the golden images (open [`docs/preview.html`](preview.html))
with your memory of the real thing.

1. **Windows' own menus in the 2000 look**: labels, items, arrows and separators are now
   measured on the Reference PC; the space after the labels and the window menu's pictures and
   shortcut column are still 95's and 98's.
2. **The option bullet's shape** (the Theme and Size submenus); the check mark is now measured.
3. **Cut-off titles** end in three periods `...` (Windows 95's DrawText).
4. **Very long Programs folders** continue in more columns; Windows 95 may have drawn a line
   between columns.
5. **"(Empty)"** in an empty folder.
6. **The focus rectangle's colors** are those of a 16-color screen (black dots), as in every
   Windows 95 screenshot found; on a true-color screen Windows 95 would have drawn dark gray.
7. **Windows 2000's Start flag**: the 95 flag is used (it matches the 2000 screenshot too).
8. **The task-button list of windows** uses the cascading-menu look (Windows 95 had no such
   list; Windows XP's was a plain menu with icons).
9. **The notification area**: the step between several icons in the 2000 look (22; only one
   icon seen), whether 95 and 2000 also add new icons on the right (98 does), and the well
   without a clock. Icons that programs
   draw as light symbols for Windows 11's dark taskbar are drawn dark (their colors inverted;
   RetroBar inverts Windows' own system icons the same way): a modern compromise, not a
   classic look.
10. **Where Run opens** (lower left), a **pushed** dialog button, and Windows 2000's **open
    list** of Shut Down choices: no screenshot shows them.
11. **The bar's right-click menu** shows "Ctrl+Win+T" next to "Switch back to Windows"
    again, spaced the way the emulated Windows 95 and 98 space shortcut texts.
12. **Windows 98's menus open at once**; the real ones slid open (an animation no screenshot
    can show).
13. **Windows 98 without Quick Launch**: every 98 screenshot has Quick Launch, and with it an
    etched line between the task buttons and the clock. **Settled 2026-11-20** by the captures
    `<pc>-truecolor-ql-off-<n>`: without Quick Launch 98 and 2000 keep the line after Start and one
    grip, the task buttons start at L+11 (69, 71), the task area ends 7 (98, its line 4 before the
    well) or 6 (2000) before the well; Bevel95 draws that since then (`quick_launch::task_band`;
    the 95 look keeps 95's bar). See [Quick Launch](#quick-launch).
14. **Narrow menus without submenus in Windows 2000** (98 has them): 2000 runs the same Start
    menu code, but no 2000 screenshot shows such a menu, so 2000 keeps the arrow room.
15. **Windows 98's Run box with text in it** (where the text starts) and **where a Windows 98
    submenu goes when it does not fit below**: no screenshot shows them (95's and 2000's rules
    are used).
16. **The group menu** of a button with several windows: Windows XP's entries (Cascade, Tile,
    Minimize Group, Close Group) in the classic look; 95, 98 and 2000 never grouped buttons.
17. **A pushed scroll arrow**, and the bar **showing the row of the window that comes to the
    front**: what Windows' own drawing code does, not seen on a real Windows 98.
18. **The narrowest task button (22, just the icon) in the 95 and 2000 looks**: seen on
    Windows 98 and on the emulated 95, whose taskbar came with Internet Explorer 4; the
    original Windows 95 and Windows 2000 were not checked.
19. **Windows 95's Taskbar Properties** is the version Windows 95 got with Internet Explorer
    4 (identical to 98's) but its preview, which is plain Windows 95's since 2026-11-18 (its
    Reference PC: Help, Run and Shut Down, its own taskbar). The PC's window has the same frame
    and places; its words differ ("Show Clock", the second page's sentences: private/todo.md).
20. **Windows 95's Start menu with small icons**: laid out like its cascading menus (22-pixel
    rows); the emulator's 95 has Internet Explorer 4's Start menu, so its numbers (20-pixel
    rows, as 98's cascades) were not used. Its 16×16 icons are the emulator's.
21. **Windows 2000's small Favorites and Log Off icons, and its large Favorites icon**: its own
    since 2026-11-18 (the Reference PC with Display Favorites and Display Logoff; until then 98's).
22. **Always on top switched off**: other windows can cover the bar, but maximized windows
    still stop above it (Windows XP's behavior as remembered; not checked on 95). **Auto hide**:
    the 2-row strip is Windows 2000's; the slide's speed and the half-second wait are guesses.
23. **The Properties window's held-down check box** (gray inside), **held-down option button**,
    **pushed scroll arrow** and **the selected row of the Start Menu Settings list**: no
    capture shows them.
24. **Bevel95 Settings** (Look, Size, Startup, Clock; a Taskbar page; a Desktop page; a Programs page) is ours,
    in Taskbar Properties' style: its title, its tabs ("General", "Taskbar", "Desktop", "Programs") and
    where it opens (a cascade step from Taskbar Properties' place) are our choices. No classic
    Windows had such a window.
25. **Classic icons for today's windows**: which picture goes where is our choice (File
    Explorer's Home as My Computer, a button of several Explorer windows as the folder, Control
    Panel recognized by titles without " - File Explorer", which is read in English). In the
    2000 look the narrowest buttons cut long titles one letter sooner than the real 2000, whose
    Tahoma is a little narrower in a few letters ([D16](#discrepancies)).
26. **The volume control opens at once** (the owner's wish): Windows 95 to 2000 waited a
    double-click time first. A double-click shows it for a moment before the mixer opens.
27. **Settings and Find as on a PC without a network** (the Reference PCs): no Find >
    Computer... (it opened Windows' Network folder); 98's Active Desktop submenu and 98's and
    2000's People are left out (nothing today to open).
28. **Classic names for Explorer's folder windows** (the owner's wish): "My Computer" for This
    PC and File Explorer's Home, "My Documents" in every look (Windows 95 itself had no My
    Documents folder), "Control Panel" for "All Control Panel Items", and every folder's name
    without " - File Explorer" (read in English, as for the pictures).
29. **Date/Time Properties sets Bevel95's own clock** (the owner's choice), never the PC's: the
    same window, but OK/Apply change only how far the bar's clock runs from the PC's time.
    Its clock hands are approximate for now, its month list was not seen on a reference PC.
30. **The classic desktop** is, so far, each look's desktop color and nothing else (exact on
    the Reference PCs). Its right-click menu ends with ours, one entry "Bevel95" (since 2026-11-16; its submenu:
    Bevel95 Settings, Quick Search, Switch to Windows desktop): Windows' own desktop menu came with the icons. Unlike the real desktop it does
    not take the focus when clicked.
31. **The list of programs** on Bevel95 Settings' Programs page is Windows' own tree of the
    Programs menu, measured on the Reference PCs ("Trees"), with one thing of ours: a check
    box in each row. No tree of Windows 95, 98 or 2000 had both lines and boxes. Each box is
    one its Windows had in a list; where it stands in the row is our choice for Windows 95's
    (3 in, 3 down), and the half-ticked flat box of 98 and 2000 (gray inside) is by analogy
    with Windows Setup's shaded box.
32. **Windows 98's and 2000's folder windows**: 98's smallest and largest new window are ours
    (at least three columns, at most 64% × 461/600 of the screen; only 5 and 8 items were seen);
    the address list stays inside the window (Windows' reached past it); 2000's tinted picture
    of the highlighted list row is drawn plain; the throbber does not turn while a folder is read.

## Appendix: the WPF text measurement

Before the screenshots were found, RetroBar's text positions were measured by rendering its
exact settings with WPF: a capital "H" put in a 16px box with RetroBar's font, size, margin,
centering and aliased rendering. The screenshots have since replaced these numbers where they
differ (the 95 clock is 1 row lower than this table).

| Label | WPF font | "H" covers rows | Baseline row |
|---|---|---|---|
| 95 task / Start label (nudged up 1) | Microsoft Sans Serif | 3–10 | 11 |
| 95 clock (no nudge) | Microsoft Sans Serif | 4–11 | 12 |
| 2000 task / Start label | Tahoma | 4–11 | 12 |
| 2000 clock | Tahoma | 5–12 | 13 |

## Display Properties and wallpapers (measured 2026-11-21, `private/probes/display/survey.md`)
All on the Reference PCs at 800x600 True Color, Small Fonts; every value checked by a comparison case.
- **Desktop**: pattern bits from (0,0) of the screen, bit 7 of row 0 the top-left pixel, set =
  000000, clear = the desktop color (008080 in 95 and 98, 3A6EA5 in 2000). Tile from (0,0). Center at
  ((W - w) / 2, (H - h) / 2) of the whole screen, the taskbar's strip included (Bubbles 64x64 at
  368,268; Red Blocks 54x96 at 373,252; Zapotec 96x96 at 352,252; 98's 1024x768 JPEG cut 112 and 84).
  Stretch: source pixel s from round(s * W / w) (halves up) to the next start; columns from the left
  (98; 2000 from the right, the same at 800), rows from the bottom: Clouds 640 -> 800 doubles columns
  1, 5, 9, ... and rows 2, 6, 10, ... (from the top). Icon names: a box of the desktop color, white
  letters; selected 000080 (2000 0A246A), 98's dotted frame inverted (FFFF7F).
- **Window**: 404x448 in all three; tabs from x 11, y 31, 18 high, 6 either side of the words; the
  chosen tab drawn from (9, 29), its page's light line not drawn under it; page frame (9, 49, 386,
  360); OK, Cancel, Apply at (158 / 239 / 320, 415), 75x23. The page's template from (13, 51): x =
  13 + MulDiv(du, 6, 4), y = 51 + MulDiv(du, 13, 8) (2000's too: its pages use MS Sans Serif).
  Monitor control 63,4 du (2000: 63,7), the picture 2 in: (110, 60) (2000: (110, 64)), 184x170, its
  screen (16, 17, 152, 112).
- **Lists**: 95's list boxes rows 13, words 2 in, the selection across the row; 98's and 2000's list
  views rows 17, picture 2 in, the label box from x 18 of the inside, the words 2 in, 8 wider than the
  words. Focus dots counted from the list's inside corner (the odd ones); scroll bar track's
  checkerboard counted from the list's own corner. Display combo 21 high; grayed: face inside, words
  808080 plain, arrow 808080 over FFFFFF one pixel right and down; focused entry: dots inverted from
  its corner, black between.
- **95's option buttons**: circle at x + 1 of the control, words at x + 18; focus frame (words - 1,
  control top, words + 2, 13), drawn over the access key's line as Windows' XOR (face where it meets).
- **Monitor's scaling**: w * 152 / 800 and h * 112 / 600, each rounded (Clouds 122x90, Forest 49x48,
  Metal Links 38x34, 1stboot 10x9, Zapotec 18x18, Bubbles 12x12); squeezed in 95 and 98: column d
  shows source ((2(d+1)w + W + 1) / 2W) - 1; in 2000 source ((2d + 1) w / 2W).
- **Pattern window** (98, 2000): 318x205, template from (3, 22); list at (14, 110, 120, 81) rows 13;
  preview (144, 110, 75, 81) black frame, the pattern lined up with the window's inside (3, 22); OK,
  Cancel, Edit Pattern... at (230, 33 / 63 / 92), 75x23.
- **Effects page** (98, 2000; measured 2026-12-02 on `vm/<pc>-truecolor-display-effects`, templates
  98 PLUSTAB.DLL 101 and 2000 plustab.dll 2 in `private/probes/effects/`; 0 chrome pixels differ:
  `core/tests/effects_pc.rs`). Window pixels from the page's origin (13, 51) by the dialog units:
  group "Desktop icons" 98 (24, 59, 356, 184), 2000 (24, 59, 356, 153), its frame 6 below the top;
  the list (36, 79, 332, 91) in both, sunken 2, inside (38, 81, 328, 87): icons in 75 cells from
  the inside's corner, the picture at (21, 2), the label box at 38 (the words' width + 4, 13 a line
  + 2, centered in the cell), the horizontal scroll bar the inside's last 16 rows (buttons 16, the
  checkerboard counted from the list's corner), the last cell 71 wide for the scroll range (thumb
  262 of 296 for five icons); a selected icon a checkerboard of the selection color from its own
  top-left pixel, its label in a box of the selection color; buttons 90x24 at (180, 179) and (277,
  179) in 98, (180, 176) and (277, 176) in 2000; check boxes 13x13 at the control's left, 1 below
  its top (controls 16 high), words 18 in; 98's web box (36, 217); "Visual effects" 98 (24, 257,
  356, 125) with the box controls at y 277, 296, 316, 335, 355; 2000 (24, 223, 356, 161) with the
  box controls at y 243, 266, 288, 311, 334, 357 (boxes 1 lower) and the list (273, 240, 96, 21).

## Pictures for kinds of file (measured 2026-11-23, `private/probes/file-icons/survey.md`)

- Each look's own table of kinds (ending, Type name, picture) is `core/src/file_kinds/tables.rs`,
  read off the Reference PCs' registries; the pictures are the icons of their own files.
- How each Windows drew a file's picture, pixel for pixel on the captures: **95** its 16-color
  image put to the nearest of Windows' 16 colors on every screen (0000BF shows 000080); **98 in True
  Color** a 16-color-only icon as stored, else the 256-color image with every channel cut to 5 bits
  and the lowest kept bit repeated below (CC -> CF, 66 -> 60, FB -> FF); **2000 in True Color**
  through 5 bits per channel the usual way (C0 -> C6, 80 -> 84), from the 256-color image where
  there is one; **98 and 2000 at 256 and 16 colors** the 16-color images, as 95.
- A file's picture sits where a folder's does in every view: 32×32 21 in and 2 down in its 75×75
  cell, 16×16 at the row's left.
- A program without an icon of its own: shell32.dll's group 3 in all three; the unknown page:
  group 1; the shortcut arrow over a picture's lower left corner (group 30; its own 16×16 image in
  the small views).
- Maximized windows of the survey: 2000's True Color one put its first column at x 17 (Bevel95 and
  its 256-color capture: 23); 95's Small Icons, arranged after Large Icons, put its columns 89 apart
  (the widest label + 28), where 112 is measured above for 95 before any arranging (see "Folder
  views"). Neither is followed yet (decisions.md, "Icons for kinds of file").

## Internet Explorer 4.01 and 5.01 (measured 2026-11-27, `private/probes/ie/survey.md`)

- The captured windows (`<era>-truecolor-ie-page-local`) are 600x411.
- 98 (IE 4.01): toolbar buttons 55 wide, Back and Forward 54 with a 14-wide arrow part; grayed
  pictures 23x21 (the etched white copy one past the 22x20 slot); the Links band 4 after the address
  combo box. Status bar parts: the text, 148, 22, 22, 22, 290.
- 2000 (IE 5.01): no separator between Forward and Stop; Back's picture one pixel further in than
  the other buttons'; Go 2 after the combo box, the Links band ("Links" and ">>") 4 after Go. Status
  bar parts: the text, 22, 22, 151.
- Both: the status bar 20 rows under the page, as the folder window's; the resting logo is frame 0
  of each browser's own strip (shdocvw.dll 309, 43 frames; browseui.dll 306, 40 frames, its 41st
  its first again), about 47 ms a frame (IE 5's; IE 4's not caught turning).

## The old icons, as a yardstick for today's (measured 2026-11-29, `private/probes/icon-style/round2/yardstick.tsv`)

Eleven rich 256-color icons of Windows 98 and 2000 (My Computer, Network Neighborhood, Recycle
Bin, CD drive, My Documents, Internet Explorer, Outlook Express; 2000's My Network Places, Recycle
Bin, Explorer, Outlook Express), medians, used by `core::icon_style` (decisions.md, "Today's icons
in the old style"):

- Edge: hard, no half-see-through pixel.
- Colors: 42 at 32×32, 28 at 16×16.
- Shading: scattered dots in 23% of a 32×32 picture (a regular pattern in none), nearly flat at 16.
- Outline: the outer pixel against the fill two pixels inside, by brightness: 0.70 on the top and
  left sides, 0.12 on the bottom and right sides (near black; black itself on only some of them).
- The palette of today's pictures in the old style: the halftone palette (the 6×6×6 cube, Internet
  Explorer's grays F8 F1 EA E3 DD D7 CB, Windows' 20 static colors), 235 colors, with error
  diffusion at half strength.

## XP window frame (measured 2026-11-29, `private/probes/xp-folders/notes.md` section 1)

Windows XP Professional SP3, Luna blue, 96 DPI, on the owner's XP Reference PC. Drawn by
`core::luna` (decisions.md, "XP folder windows").

Above size 1 in the upscaled way (not measured, Bevel95's own): the top corners follow the caption
master's arc, radius 7.5 at 1x fitted to XP's cut (rows 0 to 5 at 5, 3, 2, 1, 1, 0 are exactly the
pixel centres inside that circle); at size 2 about ten cut rows, stepping by one or two screen
pixels, as the master's see-through gives them (`luna::corner_insets`; tested in
`the_corner_is_a_smooth_arc_above_size_1`).

| what | value |
|---|---|
| caption rows, from the window's top | 30 sizable (frame 4 + 26), 29 fixed (3 + 26), 26 maximized |
| sides / bottom | 4 sizable, 3 fixed (FrameLeft/Right columns 1, 3, 4; FrameBottom rows 0, 3, 4), none maximized |
| title bar | FrameCaption 66x29 (2 states), margins 28, 35, 9, 17, stretched nearest (29 rows to 30: one middle row doubled); maximized FrameMaximized, same margins |
| sides, bottom | FrameLeft/FrameRight 5x31 (margins 2, 2), FrameBottom 49x5 (5, 5, 2, 2) |
| cut corners | rows 0..4 start 5, 3, 2, 1, 1 px in, both top corners (a region, no blending); bottom square |
| buttons | 21x21 at (frame + 2) from the top; Close's right edge frame + 2 from the window's; 2 apart; sizable 800 wide: 727, 750, 773, rows 6..26; Folder Options 386 wide: "?" 337, "X" 360, rows 5..25 |
| button pictures | CaptionButton, CloseButton 21x168: normal, hot, pressed, disabled, then inactive the same; glyphs 13x13 at +4, +4, the same 8 states |
| icon | 16x16 at (frame + 2, frame + 4) |
| title | Trebuchet MS bold 10 pt (13 px), XP's "Standard" smoothing; pen at frame + 22 (after an icon), frame + 4 (none); cell top frame + 4 (capitals' tops at frame + 8) |
| title colours | in front FFFFFF with a 0A1883 shadow at +1, +1; behind D8E4F8, no shadow |
| smoothing | white over the blue: the share of ink as GDI draws white on black (16 levels: 0, 104, 124, 140, 154, 167, 178, 189, 199, 208, 217, 225, 233, 240, 248, 255), blended `(b·(255 − a) + f·(a + 1)) >> 8` (25..59 of 1,500 pixels 1 level off); the darker shadow by `text::DARKER` (104 → 14, 124 → 20, 140 → 30, 154 → 37, 167 → 45, 178 → 56, 189 → 65, 199 → 76, 208 → 87, 217 → 99, 225 → 113, 233 → 131, 240 → 150, 248 → 177) |
| checked against stock XP (2026-12-11, `core/tests/xp_letters.rs`) | 14 published captions (GUIdebook's XP Professional, its first release; BetaWiki's SP1, SP2, SP3 and an SP2 test build), 13 in front and 1 behind: every title pixel within 1 level, 7 to 14% of them 1 level off; the smoothing ignores the ClearType contrast setting (1000 to 2200, the PC) |
| program menu bar (fixed and sizable windows with a menu) | 19 rows ECE9D8 from the caption's end, then 1 white row; window = contents + 6 x 52 (fixed), 8 x 54 (sizable); titles as 2000's, hot/open a flat 316AC5 box, white text; behind ACA899 (`private/probes/xp-programs/notes.md` section 0) |
| flat menus | white, 1 px ACA899 border, frame 3, entries 17, text at x + 20, selection 316AC5 3 in from each side, separator line ACA899 x 4..w-5 on row 3 of 9, greyed ACA899, check/bullet at x + 8, shadow 4 px (not drawn) |

## XP folder window: the rebar (measured 2026-11-29, `private/probes/xp-folders/notes.md` sections 2 to 4)

Drawn by `core::folder::xp_bar`; window rows (XP's, the frame's 30 included), 800-wide window.

| what | value |
|---|---|
| rebar | rows 30..115 (86), x 4..795; ToolbarBackground 320x13 stretched, margins 0, 0, 0, 4 |
| bands | menu 30..51 (22), lines D8D2BD 52 and FFFFFF 53, toolbar 54..91 (38), lines 92/93, address 94..115 (22); file area from 116 |
| menu titles | from x 6, name + 8 each side (File 6..37), rows 31..49; letters (cell top) 4 rows into the band; hot/open 316AC5, white letters |
| flag | D8D2BD line at x 756, white box 757..795 (39 x 22), shell32 240 frame 0 (22 x 22) at 766, 30 |
| toolbar buttons | Back 9 (61; picture +4, name +32) + arrow 70 (11); Forward 83 (38; picture +8) + arrow 121 (11); Up 134 (32); separator 166 (6, CAC6AF line at 168, rows 56..90); Search 172 (72), Folders 244 (74) (picture +3, name +31); separator 318 (line 320); Views 324 (39, black 5x3 arrow at 354, 72) |
| toolbar rows | pictures 61 (band + 7), names' cells 66 (band + 12), split arrows' glyph 71 (band + 17) |
| toolbar pictures | shell32 214 (24 px) normal, 215 hot/pressed/checked; pressed or checked +1, +1; pressed name white |
| grayed | picture: luminance (0.299, 0.587, 0.114) at 55 % of its alpha (fitted, within 16 levels); name etched FFFFFF +1, +1 under ACA899; split glyph C9C9C2 |
| frames | Toolbar.Button 20x138 (margins 4, 4, 4, 4), ToolbarButtonsSplit 24x138 (4, 2, 4, 4), ToolbarButtonsSplitDropdown 11x138 (2, 4, 4, 4); states normal, hot, pressed, disabled, checked, hot+checked |
| address | "Address" 7F7C73 at x 10, cell top 98; combo 53..738 (686 x 22), border 7F9DB9; picture at 56, 97; text pen 76, cell top 99; ComboButton 15 x 18 at 722, 96 (margins 3), glyph 10x7 at +2, +5 |
| Go | 741..791 (51 x 22); shell32 230/231 (20 x 20) at 744, 95; "Go" pen 768, cell top 98 |

## XP folder window: the file area (`private/probes/xp-folders/notes.md` section 6)

| what | value |
|---|---|
| selection | 316AC5, white letters, icon half tinted; behind ECE9D8, black |
| Details header | 20 rows; ListViewHeader item 18x18 (normal, hot, pressed), margins 8, 8, 3, 4; face EBEADB, bottom rows E2DECD, D6D2C2, CBC7B8; divider C7C5B2 + FFFFFF (rows 3..15); title pen 11 in, cell top 3; sort triangle ACA899 9x5, 10 after the title, 7 down |
| scroll bar | 17 wide on XP (Bevel95's folder window: 16); arrows ScrollArrows 17x17 + 9x9 glyph centred; thumb 15x22 / 22x15 margins 5, gripper 8x8 centred; track 17x17 |
| icons | folder shell32 4, floppy 7, hard disk 9, CD 12, My Computer 16, My Documents 235, Control Panel 330, My Network Places 18, Recycle Bin 32/33, text 152, unknown 1, program user32 100 |
| Tiles | tiles 218 x 56 row by row; picture 48 at 5, 6 in its tile (a plain folder's first at the area's 5, 6); label 53 right of the picture, lines 13 apart, block (13n + 2) centred on the picture, pen at the box's top-left; name black wrapped within 160 (two lines), type and size 808080; selection box exactly the widest line, 13n high, 316AC5 white letters, picture tinted on opaque pixels only; behind ECE9D8, all lines black |
| groups (My Computer) | title Tahoma 8 bold black, pen 14 in, 3 down; line 1 px 15 below the pen, 3D95FF to FFFFFF over 300 px from the area's left; pictures 32 below the pen at the area's 16; next title 11 after the last row of tiles (99 rows between titles over one row) |
| Icons | 2000's 75x75 cells, picture and label 1 right and 3 down (Notes' picture at 461,122 of the 800x600 window) |
| Details rows | 17; picture 4 in (2000: 2), name 22 in; picture on the row's top (2000: 1 down); sorted column F7F7F7; columns Name 180, Size 96, Type 120, Date Modified 120 |

## XP folder window: the task pane (measured 2026-11-29, `private/probes/xp-folders/notes.md` section 5, shellstyle.dll's style sheet)

| what | value |
|---|---|
| pane | 210 wide from the frame (window x 4..213), from the rebar's bottom; white line left and bottom; gradient 7BA2E7 to 6375D6 over its height (rows 116..594 at 800x600), each row floor of the mix |
| boxes | from 12 in and 12 down, 185 wide (168 beside the pane's 17-wide scroll bar), 15 apart |
| header | 25 rows, shellstyle 112 (186x21) by the theme rule, margins 3, 1, 2, 0; title Tahoma 8 bold 215DC6 at 13, cell 7 down; hot 428EFF |
| round button | 21x23 (shellstyle 100..103), 24 from the header's right, 2 down |
| body | D6DFF7, white line left, right, bottom; padding 10 above and below |
| link | picture 16 at 13, words at 36, cell top = picture top, 13-row lines, wrap 17 before the right, 4 rows between; hot 428EFF underlined 11 rows below the cell top |
| Details | text at 14; name bold, type right under it, then 5 rows between lines |

## XP folder window: the Folders pane (measured 2026-11-30, `private/probes/xp-folders/notes.md` section 8, `folder-test-folders-pane`)

| what | value |
|---|---|
| pane | from the frame (x 4), 200 wide; bar 4 wide ECE9D8; file area from 208, no edge |
| header | rows 116..137 (22): luna ToolbarBackground's row 0 stretched, column x from source floor((x + 0.5) * 320 / w); "Folders" Tahoma 8 black, pen 6 in, 5 down |
| X | 8 x 7 black at the box's (6, 5); box 20 x 17 at the pane's right - 21, header top; hot / pressed luna Toolbar.Button (margins 4) |
| line | row 138 ACA899, row 139 white, rows from 140 |
| rows | 17 high; picture at 3 + 19 per level, row top; plus/minus box 9 x 9 (luna TreeView glyph) middle at 11 + 19 * (level - 1), 4 down; label pen picture + 21, 2 down |
| selection | from label pen - 2, name width + 7, the row's 17 rows; 316AC5 white letters focused, ECE9D8 black letters not |

## XP folder window: the status bar (measured 2026-11-30, `private/probes/xp-folders/notes.md` section 7, `folder-test-icons-statusbar`)

| what | value |
|---|---|
| bar | 23 rows right above the bottom frame (rows 573..595 of 600), the frame's inside width; luna StatusBackground 68 x 15, margins 50, 17, 5, 9, tiled |
| dividers | luna StatusPane 3 x 15 (first column see-through), margins 0, 0, 2, 2, tiled, from the bar's row 2 to its end; at the inside's right edge - 237 and - 159 (x 559 and 637 at 800 wide) |
| words | Tahoma 8 black, 6 rows down; the text part's pen 2 in from the frame; the size part's 4 after the first divider's 3 columns; text "7 objects", size "9.19 KB" |
| zone | after the second divider (x 640): My Computer's 16-pixel picture (shell32 16, 32-bit) 4 in and 4 down, "My Computer" 24 in |
| grip | the bar's last 17 columns as XP drew them (the three-by-three dots, B8B4A3 / white, x 780..790 of the window's 800, rows 11..21 of the bar); none while maximized |
| against the owner's XP | 69 of 18,216 pixels differ: 67 at the picture's soft edge by 1 or 2 levels, 2 a letter one pixel apart |
## Paint, Windows 98 (measured 2026-12-01, `private/probes/paint/notes.md`; equal to the captures: `core/tests/paint_pc.rs`)
- First start: the window 275 x 400 at the screen's corner, title "untitled - Paint", the picture 400 x 300
  white, the Pencil chosen, the foreground black and the background white.
- Client area (under the menu bar: window y 42, maximized 38): tool box 57 wide, etched lines 808080/FFFFFF
  on its first two and last two rows; buttons 25 x 25 at (4 + 25 c, 25 r); up: white top/left, 808080
  inner and 000000 outer bottom/right; pressed: 000000 outer and 808080 inner top/left, C0C0C0 inner and
  FFFFFF outer bottom/right, a FFFFFF/C0C0C0 checkerboard (FFFFFF where x + y from the button's corner is
  even) from (2, 2) to (w - 3, h - 3); the tool picture at (4, 4), pressed (5, 5).
- Options box (8, 203) 41 x 66: 808080 top row (x 0..39) and left column (y 0..64), FFFFFF bottom row
  (x 1..40) and right column (y 1..65). Navy 000080 behind the choice. Eraser squares 4, 6, 8, 10 at x 21 - n/2,
  y 9 + 16 i - n/2 (chosen: white, navy 3 around). Zoom labels at (9, 5 + 16 i), band (1, 3 + 16 i, 39, 13).
  Brush shapes at (4,5) (18,7) (33,8) / (3,21) (18,22) (32,24) / (3,37) (18,38) (32,40) / (3,53) (18,54)
  (32,56); round 4's band (18, 3, 5, 12). Airbrush sprays (24 x 24) at (-1, 5), (18, 5), (8, 37); small's band
  (1, 5, 17, 24). Lines 27 wide at x 7, rows 8, 20, 31, 43, 54; width 1's band (3, 4, 35, 10). Fill styles
  27 x 10 at (7, 8 + 20 i), band (3, 4 + 20 i, 35, 18), 808080 inside. Opaque/transparent 36 x 23 at (2, 5)
  and (1, 37), band (1, 2 + 32 i, 39, 29).
- Workspace: client edge (808080/FFFFFF outer, 000000/DFDFDF inner), 808080 inside; the canvas 3 in; the
  handles 3 x 3 at -3 and w (middles w/2 - 1): the right, bottom and corner 000080, the others 000080 with
  a white 2 x 2. Scroll bars 16; the content is the picture + 6; arrows as Windows' (left: tip x + 5, right:
  tip x + 9).
- Color box 49 high: the well 31 x 32 at (0, 7) (808080/FFFFFF, 000000/C0C0C0), checkerboard inside;
  foreground square 15 x 15 at (4, 12), background at (11, 19) (FFFFFF top/left, 808080 bottom/right, a
  C0C0C0 ring, the color 11 x 11); wells 16 x 16 at (31 + 16 i, 7 + 16 j), the color 12 x 12 at (2, 2);
  etched 808080/FFFFFF on its last two rows. The 28 colors: `paint_app::PALETTE`.
- Status bar 23 high: panes from y 2, 21 high (808080 top/left, FFFFFF bottom/right): the first
  max(width - 238, screen / 4 + 6), then 117 and 117 with 2 between; text at (2, 3) inside the edge.
- "Save changes to untitled?" (`msg-save-changes`): a message box titled "Paint", 266 x 119, in the middle
  of the work area (267, 227 on 98's 800 x 572); the warning picture at (14, 33), the one line at (62, 42)
  (centred on the picture's 32 rows), Yes, No, Cancel 75 x 23 at y 82, x 14, 95, 176; Yes the default.
  0 pixels differ (`paint_pc.rs`, `the_save_question_matches_98s`).
- After a save the title is the file's name without its extension: "p24 - Paint".
- The tools' pointers (98's CURSOR resources, 32 x 32, hot spots from the resources): cross 1203 (16, 16),
  pencil 1206 (12, 24), magnifier 1207 (10, 9), four-way arrows over a selection 8012 (9, 9), fill 1205
  (8, 22), dropper 1204 (8, 23), airbrush 8029 (7, 22), brush 1202 (8, 7). The Magnifier's box: black, one
  pixel, a quarter of the view each way (184 x 114 at 800 x 600), its corner at the hot spot minus half
  its size (`magnifier-hover`).

## Notepad, Windows 98 (measured 2026-12-01, `private/probes/notepad/notes.md`; equal to the captures: `core/tests/notepad_pc.rs`)
- The font: Fixedsys (VGAFIX.FON), cells 8 x 15, ascent 12, internal leading 3, characters 0x20..0xFF of code page
  1252, default character 0x80 (a solid block, as are 0x80..0x9F except 0x91 and 0x92). The same 224 glyphs in 95,
  98, 2000, XP and Windows 11's vgafix.fon.
- The text's first cell: one pixel in from the edit area's inner corner (window (7, 45) at the first start: the
  client edge 808080/000000 at window x 4/5, y 42/43, white from (6, 44)).
- The window (first start 600 x 411): the edit area is the whole client area (window (4, 42) to (595, 406)), a
  client edge 808080/000000 top and left, DFDFDF... (as every 98 client edge: light then highlight) bottom and
  right; the vertical bar from (578, 44), 16 wide, to y 388 with the horizontal bar (y 389..404, x 6..577) and the
  corner box (578..593, 389..404) with the size grip (the 12 diagonals nearest the corner: white, 808080,
  808080, face, three times); with Word Wrap only the vertical bar, to y 404.
- Menu bar titles: the label and 6 on both sides, rounded up to whole 8 pixels: File (4, 32), Edit (36, 32),
  Search (68, 48), Help (116, 40).
- A page: the whole 15-pixel rows inside the text area less a pixel at top and bottom (22 rows with Word Wrap
  off, 23 with it on); only those rows are drawn. Letters stop a pixel before the vertical bar (the 72nd
  cell's last column stays white). 71 cells across (Word Wrap's width: (area width - 1) / 8).
- Scroll bars: the track's dots with white where x + y is odd; disabled (all fits): arrows etched (808080, with
  FFFFFF one pixel down and right), no thumb, the track dotted end to end. Thumbs by Windows' rule: vertical
  total = rows, page = the page above; horizontal total = the widest line in cells, page = 71.
- Caret: 2 x 15 at the cell's left edge, inverted. Selection: 000080 behind FFFFFF, whole cells (a tab's whole
  span), a line break not painted.

## Paint, Windows 95 and 2000 (measured 2026-12-03 on the existing captures, `private/probes/paint/notes.md` sections 10, 11; `core/tests/paint_looks.rs`)

- 95: the status bar's first pane from client x 4 (window x 8 in the first window), 2 narrower than 98's; the other
  panes 2 further right, the third right after the second; all cut 18 pixels before the bar's right end (the grip's
  room); the words 3 rows lower than 98's; bitmaps 3551 (before the pointer's place) and 3550 (before the size) at the
  pane's corner + (1, 1), black. A 808080 line right of the last color well (from the wells' top to one below their
  bottom) and under them (from the first well's x + 1).
- 2000: Paint's own tool buttons and color wells have black dark edges (MFC's), the workspace's client edge and
  Windows' scroll bars 2000's 404040; the canvas handles 0A246A; the status bar's words 1 left and 1 up of 98's.

## Paint, Windows XP (measured 2026-12-04 on the existing captures `winxp-truecolor-paint-*`; `core/tests/paint_looks.rs`)

- The tool box 56 wide (98's 57), so the workspace starts one pixel further left; its etched lines as 98's.
- The tool buttons 25 x 25 at the tool box's (3, 5) + 25 per column and row (98's (4, 0)): flat, only the picture
  (at the button's (4, 4), one further right and down while chosen or held); the chosen tool in Luna's toolbar
  button "checked" state (the rebar's `xp/folder-button` state 4, margins 4: a 7A98AF rounded line, white inside),
  under the pointer the hot state, held the pressed state.
- The options box at the tool box's (7, 210), 42 x 66 (98's (8, 203), 41 x 66); its choices keep 98's places from
  its right edge (PROVISIONAL: no tool's options were captured under XP).
- The color wells' dark inner edge black (MFC's), as 2000's, not XP's 716F64; the current-colors box the same.
- The thirteenth palette color is 8000FF (98's and 2000's 4000FF).
- Scroll bars Luna's, 17 wide (the corner 17 x 17, Luna's face).
- The status bar Luna's (StatusBackground, the grip at its end unless maximized); a divider (StatusPane, 3 wide,
  its first column see-through) 3 pixels before the right end of each pane that ends inside the bar, the last too
  (maximized: at x 797); the first pane's words from x + 2, 6 rows down, Tahoma 8 black, cut 2 pixels into the
  divider ("Men" ends at x 208 in the first window).
- XP's flat menus' check mark: its left 7 pixels from the menu's left edge, 6 rows down its 17-row entry (also
  Minesweeper's Game menu); a greyed entry's check ACA899. The option bullet (6 x 6) stays centred: rows 5..10 of
  the entry (Calculator's View menu).

## Calculator, Minesweeper and Solitaire under XP (measured 2026-12-04, `winxp-truecolor-{calc,mine,sol}-*`; `core/tests/xp_programs.rs`)

- Solitaire's status line: MS Sans Serif 8 bold, black, at the white strip's top, its right end 4 pixels from the
  strip's right end (2000: the System font).
- Select Card Back's thumbnails: the 71 x 96 photographs shrunk by ANDing every source pixel each thumbnail pixel
  covers (NT's boundaries, as 2000's), magenta corners leaving the face under them.
- Options: the greyed check box label A1A192, not etched; the greyed static "Score" ACA899 over a FFFFFF copy one
  right and one down; the focus box one row shorter than 2000's (label height + 2).
- Luna push buttons: the caption at the button's top + (height - 13) / 2, rounded down (23 rows: 5).
- Calculator's "*": one row higher than 2000's.

## Notepad, Windows 95, 2000 and XP (measured 2026-12-03 on the existing captures, `private/probes/notepad/notes.md` section 8; equal to them: `core/tests/notepad_looks.rs`)

- 95: 98's window, menu bar, letters, scroll bars and Find exactly; the caption picture icon group 2's 16x16 4-bit
  page of text, the program's picture group 1's cyan notepad.
- 2000: Lucida Console 10 pt, cells 8 x 13, baseline 10, the text one pixel in from the edit box's corner as in
  98; the menu bar's titles the label and 6 on both sides (no rounding to 8: File 28 wide from x 4 in Tahoma).
  Go To 213 x 101 (dialog 14, 138 x 47 du), Replace 351 x 178 (template 1541, 230 x 94 du).
- XP: the whole first window 600 x 404 (the classic picture 600 x 396 under XP's 8 taller caption rows); the
  edit box a line of 7F9DB9 then a line of FFFFFF; scroll bars 17 wide; the bars' corner ECE9D8 with XP's size
  grip: six dots of 2 x 2 at (13, 5), (9, 9), (13, 9), (5, 13), (9, 13), (13, 13) of the 17 x 17 corner, each
  B8B4A3 B8B4A1 / B8B4A3 B8B5A1 with FFFFFF at (2, 1), (1, 2), (2, 2); the status bar 23 rows under the edit
  box, luna's StatusBackground, the divider (StatusPane, 3 wide) 151 pixels left of the bar's right end, the words
  ("   Ln 3, Col 11  ", Tahoma 8 black) 4 after the divider and 6 rows down, the grip at the bar's end (none in the
  scroll bars' corner then). Go To 276 x 125 with XP's frame (dialog 14, 180 x 57 du: "Line Number:", the box,
  OK and Cancel under it).
## Outlook Express 4, Windows 98 (measured 2026-12-01, `private/probes/outlook-express/notes.md`; equal to the capture: `core/tests/mail_pc.rs`)
- Maximized on 800 x 600 (work area 800 x 572): caption 0..17, menu bar 18..37, the rebar 38..94 (57 rows: an
  etched frame, shadow then highlight on each edge), 3 face rows, the panes from 98 to 551, the status bar 552..571.
- Toolbar: buttons 60 wide from x 2 (Compose's arrow 62..74, its 5 x 3 triangle 4 in and 25 down), separators 8
  wide (their etched line 3 in) before Send and Receive, Delete, Address Book; pictures 22 x 20 at 19 in and 3 down
  (bitmap 38 grey, 39 in color); names centred, lines 24 and 37 rows down. The logo box 760..797 x 40..92 black,
  the logo (38 x 38) at y 47, its etched line at 758/759.
- Folder list 0..199 (a sunken edge of 2), rows 16 high from y 100: the root's picture at (2, 100), its name at
  (23, 101); the folders' pictures at x 21, names at x 42 (bold when unread; " (n)" in blue 5 after), the chosen
  name's box from 2 before the name to 3 after it; the dotted line down x 10 from y 116 to the last folder's middle,
  across each folder's middle from x 10 to 20, gray where x + y is even.
- Splitters: 200..203 across, 324..326 down. List 204..799 x 98..323: header 100..116 (17 rows; highlight and dark
  shadow outside, light and shadow inside), columns 15, 20, 155, 280, 110 from x 206, the last button to the edge;
  "!" and paperclip pictures 6 into their columns; names 6 in and 2 down; the sort triangle (bitmap 2's cell 2 or
  3) 12 after the name. Rows 16 high from y 117: envelope at the From column + 18, text at + 36.
- Preview 204..799 x 327..551: the band 206..797 x 329..367 (39 rows, highlight top and left, shadow bottom and
  right), labels bold 7 in, values 58 in, the second line 15 lower; the body from y 368.
- Status bar parts from the right: 46, 22, 22, 22, 131, 131, 2 apart; the first from x 0 to 413; each a shadow
  top-left and highlight bottom-right frame; the text 3 in and 3 down.

### The New Message window (`win98-truecolor-oe-new-message`: 530 x 430 at (44, 44); equal to it: `core/tests/mail_pc.rs`)
All x and y from the window's top left corner.
- The sizable frame (4), caption, menu bar File Edit View Insert Format Tools Compose Help; the caption's picture
  MSIMNUI.DLL icon image 30 (the read window's: 28; both 4-bit, found by `findicon.ps1`).
- The rebar: an etched frame 4..525 x 42..67 (shadow top and left, highlight inside; 26 rows). The toolbar from x 5,
  y 44, buttons 22 high: Send 56 wide (its picture 6 in, 3 down; "Send" 24 in, 4 down), the others 27 (picture 6 in,
  3 down), separators 8 wide with the etched line 4 in, 18 rows from the rebar's top + 4: Send | Undo, Cut, Copy,
  Paste | Check Names, Select Recipients | Insert File, Insert Signature | Digitally Sign, Encrypt. The pictures
  are MSIMNUI.DLL bitmap 1's cells (16 x 16, in color at rest): 13, 5, 2, 3, 4, 16, 15, 17, 33, 37, 36; the read
  window's Save 14, Print 1, Delete 6, Reply to Author 10, Reply to All 11, Forward 12, Previous 19, Next 18. A
  disabled button: its picture's ink (all but FF00FF, C0C0C0 and white) white a pixel down and right, 808080 over
  it (`findgrey.ps1`: Undo and Insert Signature exact, Copy 7 pixels off). Paste is grey while the clipboard has no
  text.
- The header box 5..524 x 72..171: a black line around, white inside, the labels' column 6..60 in 808080; labels
  bold white, their right end at x 57; rows 20 apart, the text's top at 89, 109, 129, 149. The address card
  (bitmap 12's first cell) at (63, 89 + 20k) before To, Cc, Bcc. The field with the keyboard: a C0C0C0 line around
  80..457 x 88..105 (Subject's from x 62), its text 1 in; an empty field without it shows its grey (808080) prompt
  there ("< click here to enter recipients >", "... carbon copy ...", "... blind carbon copy ...", "... the subject
  >"). The "e" (bitmap 11's second cell, 32 x 32) at (490, 75).
- 98's HTML formatting bar 172..201 (not shown: plain text). The body's edit box (the client edge) from y 202 in 98;
  here from 175, 3 rows under the header as the read window's (`read-message-window`: header 72..171, body from 175).
- The status bar: parts 408..425; 4..401, 404..495 and 498..525 (the last to the edge); the size grip over the last
  part's corner (a face square 513..525 x 413..425, then the scroll bars' grip pattern ending at 523, 423).

### A message in its own window (`win98-truecolor-oe-read-message-window`: 530 x 430 at (0, 0))
- The rebar and the header box as the New Message window's; the toolbar from x 5: Save, Print | Copy | Delete |
  Reply to Author, Reply to All, Forward | Previous, Next | Address Book | two security buttons (pictures at
  11, 38, 73, 108, 143, 170, 197, 232, 259, 294, ...: 27 apart, separators 8).
- The header's labels From, Date, To, Subject as the New Message window's; the values regular black from x 66, the
  same rows; the date in 98's long form ("Tuesday, December 01, 2026 8:53 PM").
- The body's edit box 5..524 x 175..404; the status bar one part 4..525 x 406..425.

## XP's controls (measured 2026-11-30, `private/probes/xp-programs/notes.md` section 4; `core::luna_controls`)
- Dialog face ECE9D8; 3D edges ACA899 (shadow), 716F64 (dark shadow), F1EFE2 (light), FFFFFF (highlight); selection 316AC5.
- Push button: Button 20x115, 5 states of 23 (normal, hot, pressed, disabled, defaulted), margins 8, 8, 9, 9 stretched,
  content 3, 3, 3, 3; text black, disabled A1A192; caption does not move when pressed.
- Check box CheckBox13 13x13 (12 states), option button RadioButton13 13x13 (8 states); label 17 from the picture's left.
- Group box GroupBox 22x20, margins 4 tiled, line D0D0BF, caption 0046D5.
- Edit, list and combo box: 1-pixel 7F9DB9 border, white; disabled fill EBEBE4, text A1A192. Combo button 15x64 (4 of 16,
  margins 3), glyph 10x28 (4 of 7).
- Tab page: TabPaneEdge 48x48 (margins 2, 4, 2, 4: 919B9C line, 2 rows of shadow D0CEBF, E3E0D0 right and below), the body
  TabBackground stretched over the page: FCFCFE at the top to F4F3EE at the bottom.
- Calculator under XP: the number box at client (8, 2), 239x23 (Scientific 458x23), its text 2 px left and 1 row up of
  2000's; option buttons 1 px left of 2000's circle; labels 2 px left.

## XP's Display Properties, Desktop tab (measured 2026-12-02, `private/probes/xp-display/notes.md`)

XP's window coordinates (404 x 455, the classic picture 7 rows lower). Template shell32 29952, Tahoma 8 at 6 x 13
base units, page origin 14, 58.

| part | XP window px | notes |
|---|---|---|
| tab pane (TabPane) | 9..392 x 56..413 | 919B9C; white inner line; body rows 1:1 from the top (FCFCFE ... F4F3EE) |
| monitor control | 108, 69, 188 x 174 | its screen 125, 91, 152 x 112; cut from the capture (`xp/display-monitor`) |
| "Background:" label | ink from 25, 247 | one row under the template's top |
| Background list | 24, 264, 272 x 114 | border 7F9DB9; rows 17; picture 4 in (29); name box 21 in (46), 316AC5 selected |
| Browse... | 306, 264, 75 x 23 | outline 003C74 one pixel in |
| Position field | 306, 315, 75 x 21 | border 7F9DB9; drop button 364..378 x 317..333 (15 x 17) |
| Color button | 306, 362, 75 x 21 | swatch 004E98 framed black (enabled, XP's) |
| Customize Desktop... | 24, 383, 135 x 23 | |
| OK, Cancel, Apply | 158, 239, 320 at y 422, 75 x 23 | as the classic sheet's, 7 rows lower |

## XP's Desktop Items, General tab (measured 2026-12-02, `private/probes/xp-display/notes.md`)

XP's window coordinates (377 x 455, the classic picture 7 rows lower). Template shell32 29953, Tahoma 8 at 6 x 13
base units, page origin 14, 58; where the capture differs from the formula the capture is taken.

| part | XP window px | notes |
|---|---|---|
| "General" tab | 9..61 | the only tab (XP's Web tab not shown) |
| tab pane | 9..365 x 56..413 | as Display Properties' |
| "Desktop icons" group | lines at y 72 and 132 (XP), 155 (Bevel95's, 23 taller) | x 24..352, D0D0BF; caption 0046D5 |
| tick boxes (13 x 13) | x 33 and 193; y 87, 109 (XP), 131 (Bevel95's Recycle Bin row) | the words 17 right of the box, one row lower |
| icon list | 24..352 x 160..250 | border 7F9DB9; cells 75 apart, the picture at 47 + 75k, y 165; words from y 202 |
| list's scroll bar | 26..350 x 232..248 | one white pixel in from the list's inside; arrows 17; thumb 43..295 (253 of 291) |
| Change Icon..., Restore Default | 168 and 264, y 256, 90 x 24 | grayed in Bevel95 |
| "Desktop cleanup" group | lines at y 301 and 393 | its sentence ink from 318, its box at 340, Clean Desktop Now 224, 361, 120 x 25 |
| OK, Cancel | 212 and 293 at y 422, 75 x 23 | no Apply |
## XP's and 7's program pictures: jumbo fallback (2026-12-06, GitHub issue 25)

A Windows shell probe of Bambu Studio's shortcut at 125% desktop DPI returned a 256x256
jumbo image with only 60x60 artwork in its top-left corner. Shrinking the full canvas to
40x40 made that artwork approximately 10x10. The extra-large list returned a filled 48x48
picture, which shrank correctly to 40x40. These measurements came from `SHGetFileInfoW`
and `SHGetImageList` on the current Windows host, not an XP reference capture.

`window_list::list_picture` rejects such corner fallbacks and tries the existing smaller
source. PROVISIONAL detection rule: on a jumbo canvas, all nontransparent pixels within
the top-left half are treated as a scaled fallback (including 60, 72, 96 and 128px cases).
Large artwork and centred padding are retained. The 48px list keeps its existing 32px
corner cutoff. The rule does not crop or enlarge an icon's contents.

## XP's and 7's Start menu: the account's own picture (2026-12-09, `platform/win/src/account_picture.rs`)

- The user tile shows the signed-in account's own picture, as XP and 7 show the account's picture there: the file
  Windows 10 and 11 name in HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\AccountPicture\Users\<SID>, value
  Image96 (else the next larger, else the largest smaller), read on a thread of its own at the bar's start and
  looked at again at each opening (a changed picture shows at the next one).
- Its centre square (a wider picture loses its sides, a taller one its top and bottom), each pixel the average of
  what it covers (`Icon::square`): 7's at 48, 60, 72 or 96 (3/4 of the 64, 80, 96 or 128 frame, an eighth in,
  under the frame's glass, as the stock picture); XP's at 48, at 9,9 in its 62 square frame, as the stock one.
- No picture (none set, its file gone or unreadable): the stock ones as before, 7's flower and XP's chess.
- Not measured: how XP and 7 themselves shrink a picture chosen at another size (both stored it already fitted:
  XP at 48, 7 at 128); the area average is Bevel95's.

## XP's and 7's notification pictures (2026-12-03)

From the owner's own XP SP3 and 7 SP1 files (their 32-bit images, straight alpha; decisions.md, "XP's and
7's own pictures where 2000's stood").

| Picture | XP (16) | 7 (16, 20, 24, 32) |
|---|---|---|
| Speaker | stobject.dll 230 | SndVolSSO.dll 121 (0), 122 (to 1/3), 123 (to 2/3), 124 (above) |
| Speaker muted | stobject.dll 231 | SndVolSSO.dll 120 |
| Cable: idle / sending / receiving / both | netshell.dll 193 / 192 / 191 / 190 | pnidui.dll 3048 (7 lit nothing) |
| Cable unplugged, no adapter | netshell.dll 195 | pnidui.dll 3020 |
| Wireless: idle / sending / receiving / both | xpsp2res.dll 1003 / 1006 / 1005 / 1007 (PROVISIONAL reading) | pnidui.dll 3026 (five bars, PROVISIONAL) |
| Wireless not connected | xpsp2res.dll 1004 | pnidui.dll 3067 |
| Battery | 2000's own (0 pixels differ) | batmeter.dll bitmaps 303-306, 43 frames: 0-8 levels, 18 warning, 19 critical, 30 no reading, 32-42 on mains |

Placed in the notification area as every icon is (XP: 16 at the icons' places; 7: the scale's size,
`Dpi::tray_icon`). Bevel95's thresholds: 7's speaker at 0, 1/3, 2/3; 7's battery warning at 10% and cross
at 5% (Windows 7's default levels), levels rounded to the nearest frame.

## XP's Start menu: the user's name (measured 2026-12-11 on the XP Reference PC with six names; `core::xp_start::paint_name`, `core/tests/xp_name.rs`)

XP Professional SP3, Luna blue, 96 DPI; Luna's StartPanel.UserPane: Franklin Gothic Medium 14,
TextColor 255 255 255, TEXTSHADOWOFFSET 2, 2, textshadowcolor 9 66 139, TextShadowType continuous.
The same name drawn by the PC equals one published screenshot of stock XP pixel for pixel
(Toasty Tech's "Nathan", 4,095 of 4,095).

| what | value |
|---|---|
| letters | Franklin Gothic Medium 19 px (14 pt), XP's "Standard" smoothing (the same 16 shares as the title's), drawn by the PC itself: 468 letters, cell 24 rows, baseline 18 (`text::xp_user_name`) |
| place | pen at x 67, the cell's top at row 20 of the menu (every name, any length) |
| colour | FFFFFF, laid over what is under it as the title's lighter side (`(b·(255 − a) + f·(a + 1)) >> 8`; 1 level off on about 1 in 6 letter pixels) |
| shadow | for each pixel, n = the letters' pixels with any ink in the block one column left and one row above to two columns right and three rows below; 16 n − 3 (at most 255) of 09428B, laid as XP's desktop labels' shadow (`xp_desktop::over`); the letters over it. Within 2 levels for most pixels; at most 14 (short names) and 22 (long ones) off |
| a long name | cut with "..." to fit the band's right edge (313 wide from the pen): a 313-wide name stays whole, a 323-wide one shows "...Wellington ..." |
| a later state | after the menu was opened from the keyboard (Ctrl+Esc) XP draws the band over itself: the shadow darker, the letters' edges lighter (389 of 20,224 band pixels, up to 184); also in GUIdebook's first-run screenshot. Not drawn: Bevel95 draws the first state |

## XP's Start menu fold-outs (measured 2026-12-09 on the XP Reference PC, `winxp-truecolor-allprograms*` and `winxp-truecolor-foldout-*`; `core::xp_cascade`, `core/tests/xp_foldouts_pc.rs`)

XP Professional SP3, Luna blue, 800x600, the Start menu's top at row 92. All Programs, every folder under
it and My Recent Documents are one kind of menu, drawn from luna.msstyles' StartMenu::Toolbar parts
(normalblue):

- **Background**: `[StartMenu::Toolbar]` StartGroupBackground.bmp, 184x22, `SizingMargins = 6, 5, 3, 4`,
  stretched over the whole menu: white, a 1-pixel frame (top and bottom rows 55A1FF, the left column a
  3882E3..4088E4 gradient, the right column 3471D8..4086E4), a blue band in the next 5 columns (83B0EC,
  2C7AE0, 2D7CE2, 307FE5, 3382E8). The middle columns are sampled at `(d·sn + sn/2) / dn` (equal to the
  bar's rule when the middle grows; when it shrinks, as in My Recent Documents 82 wide, it differs from
  the bar's `min(sn, dn)/2` in 3 columns of the top and bottom rows). There is no padding: the first row
  starts on the menu's top row and the last ends on its bottom row, over the frame.
- **Rows**: 23 high; the picture 16x16 at 12, 5; the label Tahoma 8, 000000, from x 36, its capitals 9
  rows down; a folder's arrow the 4x7 triangle at the row's right edge less 9, 9 rows down. Under the
  pointer `[StartMenu::Toolbar.Button]` StartGroupToolbarButton.bmp state 2 of 3 (8x6, 2 rows each,
  `SizingMargins = 6, 1, 0, 0`, red see-through): 1665CB from the row's 7th column to its last (over the
  frame's right column), the label and arrow FFFFFF; the band stays. Folders show shell32's icon 20.
- **Separator**: `[StartMenu::MenuBand.Seperator]` StartGroupSeperator.bmp, 185x9 with alpha,
  `SizingMargins = 6, 1, 3, 0`, laid over 8 rows: a fading D3D3C8 line on its 5th row, FEFEFE under it
  (x 151..339 in a menu at 145..361).
- **Width**: the longest label plus 58 for All Programs and its folders (with or without arrows: All
  Programs 217, Games 163, Accessories 198, System Tools 222, an empty folder's "(Empty)" 96, "Entry NN"
  99), plus 48 for My Recent Documents (82 for Budget, Letter, Recipe).
- **Columns**: a menu taller than the screen less 24 rows (25 rows of 23 at 600) goes on in another
  column: the second at the first's width plus 2, a 1-pixel ACA899 line in the first of the two columns
  between, from the menu's 3rd row to its 3rd last; the menu is the columns' widths together (2 x 99 =
  198: the second column's last 2 columns fall outside, the hot fill ends at the menu's edge). 40 rows: 25
  and 15.
- **Placement**: All Programs right of its arrow (x 145) with its bottom on the arrow's bottom row (523);
  a folder's menu right of its row, its top on the row's top (Accessories 362, 248; its System Tools 560,
  317); My Recent Documents right of the entry's fill (372) with its top on the fill's top (195); a menu
  that would pass row 598 moves up to end there (Accessories 254..598, the two-column menu 24..598).
- **All Programs in the Start menu**: chosen by a key (P), XP fills x 8..181 over the arrow's 24 rows
  316AC5 and its label is white; with its menu open the same, the menu lying over x 145 onward, the arrow
  its hot picture. Opened by the pointer that has not yet left it, XP leaves it unfilled
  (`allprograms-first`); Bevel95 fills it at once.
- **Empty**: an empty folder and an empty My Recent Documents show one row "(Empty)" in black, which the
  pointer highlights (`foldout-recent-empty-hot`).
- **Drop shadow**: 5 pixels right of and below the menu, starting 5 rows below its top and 5 columns
  right of its left; each pixel darkens what is under it by a share that is a product of a row and a column
  ramp: the edge 113, 84, 43, 14, 3 (of 255) going outward; the first 5 rows/columns 13, 38, 75, 100, 111
  of that.
- **Keys**: P chooses All Programs without opening it; Right or Enter opens it with its first row
  chosen; a folder's letter (G) opens it with its first row chosen. MenuShowDelay is 400 ms.
- Exact against the PC (`xp_foldouts_match_the_reference_pc`): in 18 captures every fold-out, its shadow
  and All Programs' fill, 0 pixels differing outside the labels; the labels differ only where the stored
  Tahoma draws a letter otherwise (the tail of "y": 2 pixels each; All Programs' bold label).

## XP taskbar pointer states (2026-12-06, GitHub issue 25)

The Windows host passes the tracked pointer and left-button state to the XP painter as well
as the Windows 7 painter. XP uses its existing Luna artwork for Start hover, task-button
hover/press, and the notification arrow's hover/press states. Releasing the mouse or losing
capture clears the held state. This corrects missing input state; it adds no artwork or
geometry and does not change the classic looks.

## XP's round arrow of the notification area (2026-12-04, GitHub issue 13)

From the owner's luna.msstyles (normalblue): `[TrayNotifyHoriz::Button]` TrayChevronHorizontal.bmp and
`[TrayNotifyHorizOpen::Button]` TrayChevronHorizontalOpen.bmp, each 19x60, `ImageCount = 3` vertical
(normal, hot, pressed: 19x20 each), `SizingType = TrueSize`, 32-bit with alpha; the background
`[TrayNotifyHoriz::TrayNotify.Background]` has `ContentMargins = 19, 7, 0, 0`. On the owner's XP
(`winxp-truecolor-tray-arrow-collapsed`, `-open`) the arrow lies over the background's see-through left
edge: from 9 left of the area's dark line (698 with the line at 707; 680 with it at 689), 5 rows down; the
area keeps the width it has without the arrow (93 with one icon, 111 with two) and the icons their places
(11 right of the dark line, 18 apart). Exact (`xp_tray_arrow_matches_the_owners_pc`).

## Quick Launch on XP's bar (measured 2026-12-06 on the XP Reference PC's captures `xp-quick-launch/*`)

XP Professional SP3, Luna blue, 800x600, the bar locked (as XP ships) at y 570..599. Bevel95 draws
the locked form only (it has no Lock the Taskbar command). All exact against the captures
(`core/tests/xp_pc.rs`, `xp_quick_launch_matches_the_reference_pc`: the band, the Start button and
the task buttons in six captures, 0 pixels differing outside the task buttons' letters and icons,
the notification area and the pointer; the "»" in three).
- **Off** (XP's default): the first task button at x 106 (`ql-off-locked-0tasks`).
- **Buttons**: the first at x 106 (8 after Bevel95's 98-wide Start button), 23 wide, touching
  (106, 129, 152, ...), the visible box y 3..27 of the bar (25 rows); the icon 16x16 at the button's
  x + 3, bar row 7 (`ql-on-locked-0tasks`: x 109 and 132, y 577..592).
- **Task buttons** 6 after the last button (two icons: the last ends at 151, the first task button at
  158; `ql-on-locked-1task`, `-3tasks`). Locked, there is no grip and no band of its own between Start
  and the first button: a right-click at x 102 opens the taskbar's menu (`ql-band-menu-locked-at-x102`).
- **Under the pointer, held**: `[TaskBar::Toolbar.Button]` TaskBandButtonNoEdge.bmp (13x168, 6 states of
  28: normal, hot, pressed, disabled, checked, hot and checked; SizingMargins 8, 3, 18, 8; magenta
  see-through) laid over the bar's whole height at the button's columns (its own see-through rows leave
  the box at rows 3..27); the normal state draws nothing. Held, the icon moves 1 column right, not down
  (`ql-pressed-showdesktop`: 133, 577).
- **XP's icons**: Internet Explorer (iexplore.exe 32528) and Show Desktop (explorer.exe 103) as XP drew
  them: XP lays a premultiplied colour with `(d * (255 - a) + 127) / 255` of what is under it, and its
  colours are a level off the icon files' even where opaque, so the colour is cut from
  `ql-on-locked-0tasks` (the capture less the band's share, `a` the file's alpha); the same colour laid
  over the hot and pressed buttons equals `ql-hot-*-pointer-at-corner` and `ql-pressed-showdesktop`.
- **"»"** when not every icon fits (`[TaskBar::Rebar.Chevron]`; measured on the unlocked bar, no chevron
  was seen locked: `ql-many-icons-unlocked-chevron`, `ql-many-chevron-hot`, `-menu-open`): a box 17x25
  at bar rows 3..27, 4 columns after the last whole button, the task band 2 after it; its background the
  same TaskBandButtonNoEdge states (hot, pressed while its list is open); the glyph TaskbarChevron.bmp
  (8x72, 6 states of 12; magenta see-through; VAlign Top) 4 columns in, its "»" at bar rows 7..11,
  7BB6E8, white under the pointer. Its list opens at the press, above the "»" with its left edge at the
  "»"'s, and holds only the icons left out.
- **Tooltips** (`ql-tooltip-ie`, `-showdesktop`; the pointer at 117,586 and 139,586): over the bar, the
  left edge at the pointer's x, the bottom row 15 below the bar's top (585); a two-line tooltip grows
  upward (Internet Explorer's: x 117..423, y 556..585). XP's drop shadow below and right of it (rows
  586..589) is not drawn.
- **Not drawn by Bevel95** (captured): the unlocked bar (34 rows from y 566, TaskbarSizingBarBottom; the
  grip TaskbarGripper.bmp 6x16 at x 106..111, y 576..595; the first button at 116), Show Title, Show Text,
  Large Icons (the bar 46 rows), two rows, dragging an icon (a black insertion mark).

## Windows 7's notification icons dragged (measured 2026-12-10 on Windows 7 Ultimate SP1 at 100% and 125%, `core/src/seven/tray_drag.rs`, `platform/win/src/tray_drag.rs`)
- A program's icon held with the left button, on the bar or in the box, is dragged once the pointer is more than
  4 pixels from the press (5 drags, 4 does not), at both scales.
- The dragged icon's picture follows the pointer at 50%, its bottom right corner at the pointer (top left = pointer
  less the picture's size). The icon itself stays in its place, as it was, until the drop; nothing slides.
- Over the arrow the box opens at once (and stays open); the box also stays open when the drag leaves it.
- The insertion mark is a black I-beam 6 pixels wide whatever the scale (first and last rows 6, the next ones in 4,
  the stem 2). In the box: the cell's height (32 rows at 100%, 40 at 125%), its stem in the middle of the gap after
  the icon before. On the bar: from the bar's third row to its last (38 rows at 100%, 46 at 125%), its stem 4
  pixels after the icon before; there the glass shows through the black (lit 1D4673 to 255B95; Bevel95 draws it
  light blue at 25%, PROVISIONAL: fitted on that one colour). Over the arrow: last in the box.
- The mark stands before the icon whose cell (its picture and half the gap after it) the pointer is over, also
  over the cell's right half.
- Let go on the bar or in the box: the icon is there at once (no motion), shown on the bar or hidden in the box,
  the box laid out again in place. Let go elsewhere, or Esc: nothing changes (the box stays open).
- Windows remembers the order; Bevel95 keeps it in `notification-icons.txt` (`order` lines after the choices).
- The system icons (Action Center, network, volume, power) drag like the others: reordered among the programs'
  icons, into the box over the arrow and back; dropped right of the last icon (before the clock) an icon goes
  last (measured 2026-12-10). Bevel95's own network and battery icons and Windows' volume icon do the same,
  shown unless dragged into the box (`hide` lines; `id:1` and `id:2` with no program are Bevel95's own).
- The icon's program hears nothing at the press: at a release without a drag (a click, or a press held 1.5 s
  without moving) it gets WM_LBUTTONDOWN, WM_LBUTTONUP (and NIN_SELECT for a version 4 icon) all at once; after a
  drag, nothing (spied with a version 0 and a version 4 icon, on the bar and in the box).

## Windows 7's box of hidden icons: the Customize line (2026-12-04, GitHub issue 13)

On `win7-truecolor-tray-arrow-open` (100%, two icons; the box 99x91 at 825, 637): under the cells 7 white
rows, then from box row 47 the band to the bottom frame (rows 47..89, 43 rows): CCD9EA, D9E3F0, E8EEF7,
EDF2F9, F0F4FA, then F1F5FB; "Customize..." in 0066CC (ClearType fringes 9266D5, B0E5FB), its ink at box
columns 17..81, rows 64..72.

## XP's Turn off computer, Log Off Windows and Run (measured 2026-12-04 on the existing captures; `core/tests/xp_dialogs.rs`)
- Turn off computer and Log Off Windows: 314 x 200 at (244, 134) of `winxp-truecolor-turnoff-window` and
  `-logoff-window`, a 1-pixel black edge, no Luna frame; the buttons' pictures 33 x 33 (white edge included) with
  their left edges at 55, 141, 226 (Turn off) and 84, 199 (Log Off), top 81; Cancel's border 244..301 x 169..186
  (the button 243, 168, 60 x 20 with its blended corners). Equal to the captures (0 pixels differ).
- Behind them the screen fades to gray (measured on XP SP3 in VirtualBox, 2026-12-07): its colors
  stay for 1.65 s after the box shows, then every 250 ms (16 steps, 4 s) each pixel moves about a
  sixth of the way to a gray weighted toward green (`dialogs::toward_gray`: Rec. 709's weights with
  red and blue swapped), a little darker each step; white ends at 239, pure red at 21, 9, 9. The
  reckoning is a fit (the sum of the two parts rounded down once): white and pure red end exactly as XP's, pure
  blue within 2 levels (41, 41, 55 for XP's 39, 39, 53).
- Run: the window 347 x 186 at (3, 380) of `winxp-truecolor-ctl-run`, the same layout as 2000's inside XP's frame;
  XP's picture 32 x 33 at (14, 47) of the window (shell32's 32x32 drawn one row taller, its row 8 twice).

## Hearts (The Microsoft Hearts Network, Windows 95 and 98; measured 2026-12-05 on the Windows 98 Reference PC)

The window at the screen's top left, its own pixels (`win98-truecolor-hearts-*`; `core/tests/hearts_pc.rs`).

| Part | Value |
|---|---|
| Window | 540 x 480, fixed size, Maximize grayed |
| Table | 007F00, (3, 41) to (536, 449) |
| Status box | (7, 453) to (532, 473): top and left 7F7F7F, bottom and right FFFFFF; text ink at (15, 459), MS Sans Serif 8 |
| Card places | 15 px apart; the person (144, 351), raised 20 px when chosen; Pauline (12, 107) down; Michele (144, 44) across, first card on top; Ben (457, 107) down, first card on top |
| Passing dots | 2 x 2 FFFFFF: Pauline place + (74, 7), Michele + (64, 99), Ben + (-3, 89) |
| Trick | person (230, 227), Pauline (205, 192), Michele (240, 167), Ben (265, 202) |
| Names | MS Sans Serif 10pt bold (13 px) black; ink at Player (100, 434), Pauline (15, 94), Michele (399, 47), Ben (501, 386) |
| Pass button | (218, 286) 105 x 28, raised; label MS Sans Serif 10pt bold, ink from y 294; grayed etched; enabled: black, dotted focus (225, 289) 90 x 22 |
| Card slide | Slow ~1 px/ms, Normal ~3.5, Fast ~7; a full trick stays ~2.2 s; taken cards slide off one by one, ~130 ms apart |
| Point cards at the hand's end | face up; across: the last card's right edge at x 320; down: centred on y 245 |
| Score sheet | at (88, 142), 363 x 207 (dialog 502, 238 x 112 units); OK (288, 45) 60 x 23; names bold, centred on x 42, 112, 182, 252; leaders blue 0000FF |
| Card back | its own (cut from the screen), cyan, blue, red and black weave; faces are CARDS.DLL's (Solitaire's) |

## The Recycle Bin window (measured 2026-12-05 on the three Reference PCs)
- Details columns, the same in 95, 98 and 2000: Name 120, Original Location 120, Date Deleted 108, Type 120, Size 48
  (right-aligned); Date Deleted written as the look writes dates ("12/5/26 11:03 AM", 2000 "12/5/2026 12:09 PM").
- Sorting by a header: no folders first; Date Deleted oldest first; Size by bytes; a second click is the exact reverse;
  95 and 98 draw no arrow, 2000 its arrow.
- Opening: 95 210 x 201 in Details without a toolbar; 98 512 x 461 in Large Icons with its web view; 2000 680 wide in
  Details with its web panel.
- Arrange Icons: by Name, by Origin, by Delete Date, by Type, by Size, Auto Arrange (grayed in Details).
- Delete in the Recycle Bin and Empty Recycle Bin ask "Confirm File Delete" ("Are you sure you want to delete
  'x'?") for one item and "Confirm Multiple File Delete" ("... these N items?") for several, the windows of the
  desktop's Empty Recycle Bin.
- 2000's web panel: push buttons 128 x 20 whatever their words, 13 pixels in from the text, 8 rows below the line
  before them, a white face with the button edges (face color and white top-left, 808080 and 404040 bottom-right).
- Flagged: 2000 wrote sizes as the room taken on the disk ("4 KB" for 13 bytes; Bevel95 the file's own size); 95
  listed a deleted folder's files one by one (Bevel95, as 98 and 2000, the folder as one row).
- XP's style (measured 2026-12-07 on XP SP3 in VirtualBox): XP's folder window, opening in Tiles. Its task pane:
  "Recycle Bin Tasks" only while the bin holds something, with "Empty the Recycle Bin" (shell32 32, the empty bin's
  16) and "Restore all items" (nothing selected), "Restore this item" (one) or "Restore the selected items"
  (several), these last with shell32 255; then Other Places (Desktop, My Documents, My Computer, My Network Places)
  and Details folded ("Recycle Bin", "System Folder"). The words are shell32's own. Golden:
  `winxp-folder-tasks-recycle-bin`. Not done: XP's own Details columns and File menu (the 2000 window's stay).
  7's style still opens Windows' own Recycle Bin.

## Add/Remove Programs (95, 98)
Measured on the Reference PCs' captures (`vm/win95-` and `win98-truecolor-appwiz-install`, `-selected`,
`-setup-list`, `-startup-disk`) and laid out from the dialog templates (APPWIZ.CPL 101; SETUPX.DLL 379 and 378):
- The sheet: 367 wide; 98's 460 high, 95's 443 (98's Windows Setup page template is 225 units high, 95's 215). The
  page frame at (9, 49), 349 wide, the page's height in units plus 6; its dialog units start at (13, 51) (1.5 pixels
  across, 1.625 down, rounded as MulDiv). OK, Cancel, Apply 75 x 23 at x 121, 202, 283, 33 above the bottom.
- Tabs as every 95/98 property sheet: from (11, 31), 18 high, 6 either side of the title; under the chosen tab the
  page's light inner line is face-colored from the tab's left edge (never over the frame's corner).
- Install/Uninstall: the pictures at units (7, 7) and (7, 67); the etched line at (7, 58), 212 units: its shadow row
  one pixel shorter, the light row under it whole. The list at (24, 222), 318 x 121: nine rows of 13 in its 2-pixel
  frame (the template's 88 units would give ten; both PCs show nine). Install... stays framed while the list has
  the focus (the dialog keeps the last focused button as its default).
- Windows Setup's list (owner-drawn, LBS_DISABLENOSCROLL) at (24, 123), 320 x 94: five whole rows of 18; empty it
  shows its scroll bar with both arrows grayed (the arrow in 808080 over its white copy one pixel down and right)
  and the track's checkerboard, no thumb.
- 0 pixels differ from the captures on the Install/Uninstall page (98 as it opens and with a program selected, 95
  as it opens) and on the other pages outside the parts that are Bevel95's on purpose (`core/tests/appwiz_pc.rs`).

## Add/Remove Programs (2000)
Measured on the 2000 Reference PC (Service Pack 4) with the disc's Support Tools installed and a made-up entry
(`vm/win2000-truecolor-appwiz-*`); the layout follows APPWIZ.CPL's HTML application (DEFAULT.HTA, ARP.CSS,
LISTBOX.HTC). Window coordinates, frame included:
- The window 600 x 450 (the HTA's `resizeTo`), the 4-pixel sizing frame; the client from (4, 23) to (596, 446).
- The Places bar: 87 wide, the button-shadow gray (808080). Buttons 83 wide at x 6, the first at y 25, each 40 +
  13 per line of its label high (labels wrapped in 79 pixels), 13 apart. The picture (32 x 32) centered, 3 below the
  button's top; the lines from 37 below it, centered, white. The current page's button sunken (404040 top and left,
  white bottom and right; its picture and words one pixel down and right); the one under the pointer raised.
- Change or Remove Programs: "Currently installed programs:" at (102, 40); the Sort by box 113 x 19 at (472, 36)
  (a sunken well; its button 16 x 15 with a 5 x 3 arrow 5 in and 7 down; the choice 2 in; "Sort by:" ending where the
  box starts); its open list right under it, as wide, a black line round four rows of 13, the chosen one in the
  selection color with the focus rectangle's inverted dots.
- The list: (102, 60), 483 x 373, a one-pixel face-colored line; the scroll bar always there (16 wide; grayed arrows
  and the checkerboard while there is nothing to scroll); the rows 465 wide. Empty, a second face line inside and
  "There are no programs installed on this computer" at (1, 1) in it.
- A row: 22 high; the program's picture at (5, 4); the name at (26, 4); "Size" ending 75 from the row's right edge
  (85 in the selected band), the size ending 7 from it ("19.1MB": three figures, cut, no space).
- The selected band: 77 high, the selection color while the list has the keyboard, the face color otherwise; the
  name bold; "Click here for  support information." at (26, 26), the link underlined on the line's last row; the
  sentence from (26, 44) wrapped beside the 165-pixel button cell; Change and Remove 64 x 23, 6 apart, or
  Change/Remove 123 x 23, ending 5 from the right edge, 46 below the band's top. The HTML buttons: raised, the access
  key always underlined, the label one row above the middle; focused, a black frame and the focus rectangle 3 in at
  the top left, 5 at the bottom right.
- Add New Programs: the headers at (102, 36) and (102, 102); the pictures at (102, 54) and (102, 120); the sentences
  from (150, 63) and (150, 123); CD or Floppy and Windows Update 96 x 23 at (489, 58) and (489, 124).
- The question before Remove: a message box 482 x 119 for "Windows 2000 Support Tools" (the line's width + 75); the
  question picture at (14, 33), the line from (65, 42); Yes and No 75 x 23, 6 apart, at y 82, one right of centered.
- 6 pixels or fewer differ in each of the seven cases (`core/tests/appwiz2000_pc.rs`; 44 in all): letters where 2000's
  Tahoma put a pixel of a "y" or "g" elsewhere than the stored letters.

## File and folder Properties (95, 98, 2000; measured 2026-12-06 on the three Reference PCs)

Dialog templates of each Windows' own SHELL32.DLL: 1041 a file, 1042 several items, 1043 Version, 1044 a folder
(`core::file_props`). All positions from the window's top-left pixel; text positions are the font cell's top
(capitals' ink 2 rows lower).

- Page origin (dialog unit 0,0) at 13,51; 1.5 pixels per unit across, 13/8 down (Windows' MulDiv, rounded). The page
  frame: left x 9, top y 49, the template's 227 units wide (341 pixels, 8 more for the frame); the window 9 wider
  than the frame's right edge and 39 taller than its bottom.
- Window sizes: 95 367 x 419 always (templates 227 x 200); 98 367 x 426 a file (204 units high), 367 x 435 a folder
  (210), 367 x 419 several items; 2000 370 x 443 a file and several items (its sheets carried the 3-pixel-wider
  Summary page), 367 x 443 a folder (every 2000 page 215 high).
- Tabs: the chosen one's top line at y 29 (2 rows above the others' y 31), "General" x 11..59; each tab its title's
  width plus 6 each side. OK, Cancel, Apply 75 x 23, 6 apart, Apply's right edge at the page frame's, 7 below it (98
  file: y 393, OK x 121; 2000 file: y 410, OK x 124). Apply grayed until a box changes, then usable for good.
- Separators: etched, 318 wide (x 24..341: the shadow row 317, the light row under it closing its right end).
- Letters: **2000's pages are MS Sans Serif 8, not Tahoma** (the title bar is Tahoma bold):
  `win2000-file-text-general` differs in 3,545 pixels drawn in Tahoma, 0 in MS Sans Serif.
- Check boxes 13 x 13, centered in their 16-pixel (10-unit) control, the label 18 right of the box; the focus
  rectangle round the label 1 wider each side and 3 taller. System always grayed (95, 98).
- 95 and 98 a file: icon at 24,62; name at 85,69 (read-only, no tab stop); separators y 103, 188, 293; Type y 116,
  Location 137, Size 158 (values x 85), MS-DOS name 201 (value x 115), Created 222, Modified 243, Accessed 264;
  Read-only 115,307, Hidden 207,307, Archive 115,327, System 207,327.
- 95 and 98 a folder: separators y 103, 209, 272; Contains at y 179; boxes from y 286. 98's fourth separator and
  "Enable thumbnail view" (template 170 and 175) are left out.
- Several items: the count at the name's place, separators y 103, 188; boxes at 85,202 / 177,202 / 85,223 / 177,223.
  The picture is SHELL32's 133, pixel for pixel the same in all three captures.
- 2000 a file: the name box with a sunken border at 97,69, 246 x 23, editable, its text a row inside the border
  (ink from 101,74); separators y 103, 168, 259, 350; "Opens with:" the program's small picture at 97,142 and its
  name from x 119, Change... at 268,139; Location 181, Size 207, Size on disk 233, Created 272, Modified 298, Accessed
  324; Read-only 97,364, Hidden 177,364; Advanced... (NTFS) at 268,360; Archive (FAT) at 256,364. A program shows
  "Description:" with its file description in place of "Opens with:".
- 2000 a folder: separators y 103, 246, 285; Read-only 97,299 and Hidden under it 97,322; Advanced... at 267,295.
- Version page (identical in all three): File version, Description, Copyright at y 67, 98, 129 (values x 94, the
  focused one's text selected); the group "Other version information" (its frame's top line 6 rows under its
  title's top); the list 126 x 145 at 37,204 (rows of 13, no whole-row height: LBS_NOINTEGRALHEIGHT); the value box
  159 x 145 at 171,204 with its scroll bar grayed.
- The size line: below 1000 bytes (2000: below 1024) "N bytes"; else the count shifted down by 1024 while it is at
  least 1000 x 1024, each step cutting off what is left, then three significant digits cut off ("1.42MB" for
  1,500,000); 95 "0.99KB (1,023 bytes)", 98 adds ", 16,384 bytes used", 2000 "1.00 KB (1,024 bytes)", a lone
  "0 bytes", and "Size on disk:" on a line of its own.
- Dates: 95 and 98 "<long date> <time>", Accessed the date alone; 2000 "<long date>, <time>", today's with "Today" in
  the weekday's place. Location: 95 the folder's name; 98 the whole path, "..." in the middle when wider than 256
  pixels ("C:\TES...\Another long folder name inside the first one"); 2000 the whole path clipped at its box.
- Compared (`core/tests/file_props_pc.rs`, dates and this PC's paths left out): 0 pixels differ in all 75 cases (60
  drawn from the PCs' test files' facts, 15 photographs of the live windows); 98's Location reads "C:\Test" in the
  captures taken after its window was refreshed, "C:\TEST" before.

## Windows 7's Aero glass (measured 2026-12-08 on Windows 7 Ultimate SP1, `core/src/seven/glass.rs`)

- Sources: the Windows 7 VM's captures (1349x715 and 1920x955, 100%) over black, white, single lines and noise
  forms behind the taskbar, for the 16 colour presets and Sky at ten intensities, with transparency on and off;
  the colours as DWM keeps them (`HKCU\Software\Microsoft\Windows\DWM`); aero.msstyles' own pictures.
- The glass over a blurred background pixel `b`: `b * blur + C * color + C * Y(b) * afterglow` per channel, the
  three balances in hundredths (DWM's `ColorizationBlurBalance`, `ColorizationColorBalance`,
  `ColorizationAfterglowBalance`), `C` the colour, `Y` the Rec. 709 luma (0 to 1). Exact on the captures over
  plain colours.
- The blur: a 15-tap kernel down (sum 201) and a 21-tap kernel across that goes by the column's phase from the
  region's left (`x % 4`); it reads 10 columns and 7 rows past the bar, the screen's edge pixels repeated.
- The 16 presets (colour, then colour, afterglow and blur balances): Sky 6B74B8FC 8/43/49 ... Frost 54FCFCFC
  5/35/60 (the list: `PRESETS`). The balances follow the colour's alpha `p` (percent): afterglow `5 + (p - 10) *
  4/3` up to 40%, then `45 - (p - 40) * 4/3`; blur `50 - (p - 40) * 2/3` from 40%; colour the rest (whole numbers,
  cut).
- Transparency off: one colour, `share = (p - 10) * 4/3` cut to a whole number, the colour that share of the way
  from grey 223 (77 of the 78 channels of 26 captures exact, one 1 off).
- The reflection, in both: aero.msstyles' DWM atlas (STREAM 971, 1357x780), DWMWindow part 40 at (555, 0, 1357,
  604), stretched over the whole screen (nearest pixel), laid over the glass and under the theme's pictures at 3/4
  of its alpha; it is streaks of white and of black. Within 1 for 99% of the channels.
- Over the glass: TaskBar2Composited::TaskBar part 1 (picture 845, margins 0, 0, 2, 0) at the zones,
  TaskBand2Composited::TaskBand2 part 1 (picture 1028, margins 39, 39, 2, 0) between them; the task buttons are
  TaskBand2's own (1014; TaskBand2Composited overrides only parts 1 and 2); the orb at 100% is explorer.exe's
  6805 at (0, -7); Show desktop solved from the captures over black and white.
- Read: Bevel95 reads the screen behind the bar through Windows' magnifier with the bar left out of the
  magnifier's picture (the bar stays in screen captures), on a thread of its own (`glass::serve`), which makes every
  read of the program (the magnifier serves only the first thread that used it: on a second one
  `MagSetImageScalingCallback` fails, 2026-12-10). Only under Aero with transparency on: the thread starts at the
  first glass asked for, the WinEvent hooks are set only while the bar has clear glass. It reads only on an event (a
  window moves, shows, hides or comes to the front; the bar moves or changes colour), then at most every 16.7 ms (a
  60 Hz screen's frame) until 30 reads in a row find the same picture, and then sleeps; never while the bar is
  hidden, auto-hidden, behind a fullscreen program or switched to Windows' taskbar. Each change is blurred there and
  the bar painted; the bar's thread never waits on a read (until the glass is ready, the last one at the bar's size
  or the one colour stands in). A read at the bar's size (2,580×47) takes 13.3 ms
  (2026-12-10, `examples/frame_cost.rs`: four of a 300 Hz screen's frames; 1 to 4 ms of processor), the blur 3 ms.
  Its magnifiers are made again when the windows left out change (a magnifier that has read takes a new list about
  100 ms later, and the glass showed a preview just opened). One magnifier for each size read (the bar's, the
  previews', a flyout's; three at most, the one read least lately made again): making one takes about 70 ms.
- Left out of every read as well, as DWM shows no window above the glass: Bevel95's previews, box of hidden icons,
  Jump List, flyouts and every menu (since 2026-12-09: the bar's right-click menu, which stands over the bar's top
  rows, showed blurred in the glass as a glow round the menu).

## Windows 7's previews of a button's windows (Aero; measured 2026-12-09 on Windows 7 Ultimate SP1, `core/src/seven/preview.rs`)

- Sources: the Windows 7 VM's captures at 100, 125, 150, 175 and 200% (LogPixels 96..192, 3024x1702), DPI-aware
  test windows of one colour and one-colour icons, over a black and a white desktop; films at about 24 ms a frame
  for the timings; aero.msstyles' TaskbandExtendedUI pictures. The core's drawing equals the captures within 2 at
  100, 150, 175 and 200% outside the live pictures.
- Pictures (premultiplied): the frame 1032 (part 1, margins 6, 6, 39, 6) over the glass; its shadow 1033 (part 2,
  margins 20, 24, 20, 24) over a window 13, 18, 12, 18 larger than the frame at every scale; an entry 1034 (part 3,
  margins 3, 3, 3, 6: state 0 the window in front, 3 under the pointer over it, 2 pressed over 3); a picture's
  border 1035 (part 5, margins 2, 3, 2, 3: 1 left and above, 2 right and below); the close button 966 (part 12,
  margins 2, 2, 5, 7; states 0 normal, 1 under the pointer, 2 pressed) and its cross 1040, 1041, 1042, 1043 at 96,
  120, 144 (also 168) and 192 DPI, centred.
- The glass: the bar's (same colour and blur), its reflection at the frame's place; none in the frame's rounded
  corners (columns left out of the first rows 4, 2, 1, 1 and of the last rows 2, 2, 1, 1).
- At 100 / 125 / 150 / 175 / 200%: an entry 215 / 269 / 324 / 378 / 432 wide, the frame's margins around the
  entries 10, 10 / 12, 12 / 13, 14 / 15, 16 / 17, 18 (left and top, right and bottom), entries 2 apart in a row;
  the largest picture 200x110 / 250x137 / 299x163 / 349x190 / 400x216; the picture's top 39 / 49 / 58 / 68 / 77
  below the frame's, its bottom 19 / 23 / 27 / 31 / 35 above the frame's; the small picture 16 / 20 / 24 / 28 / 32
  square, 8 / 10 / 13 / 15 / 17 in from the entry's left and top.
- A window's picture is its client area shrunk to fit the largest (never enlarged), its width rounded; it starts
  at the entry's left plus half of the entry's width less the unrounded picture width, cut down (177.46 wide at
  100%: 18 in).
- The frame is centred on the button (the half pixel to the left), its bottom 8 rows above the bar's top; the
  window with its shadow stays on the screen.
- The title: Segoe UI 9 pt's ClearType letters in white laid with one share a pixel, the share read from the red,
  green and blue levels by `r + 2g + b` (`text::COMPOSITED`: 0, 18, 39, 56, 72, 86, 101, 114, 127, 138, 149, 159,
  170, 177, 184, 193, 202, 205, 212, 219, 224, 230, 240, 245, 255; 13 and 15 between their neighbours); its pen 5
  after the small picture, its cell centred on it (cut toward zero); cut short with "..." at the close button's
  right edge, at 5 before its left edge while it shows.
- The close button: 14 at 96 DPI scaled, halves up (14, 18, 21, 25, 28), its right edge 2 per quarter (8, 10, 12,
  14, 16) in from the entry's, centred on the small picture (cut down); it shows on the entry under the pointer.
- Timings (150%): the previews show 500 ms after the pointer came onto the button, fade in over 120 ms (0, .47,
  .70, .87, .97, 1 at 24 ms steps); once the pointer left the button and the previews they stay 500 ms, then fade
  out over about 150 ms (1, .97, .87, .58, .30, .12, 0 at 24 ms steps). They rise as they fade in and sink as
  they fade out, 16 px at 100% from nothing to whole, the pictures with them (100%, guest captures at 60 a
  second, 5 openings and 3 closings: offset 10 at .30, 6 at .69, 3 at .87, 1 at .97 in; 4 at .79, 9 at .57, 14
  at .29, 16 at .02 out) — not top to bottom.
- A window of the shown button closes (its close button, or by itself) or opens (100%, films of 3 windows to 2
  and 2 to 3): the closed window's picture goes blank, its entry goes at once, then the frame takes its new width
  about its middle over about 280 ms, slow, quick then slow (.22-.36 at 100-120 ms, .65-.84 at 190-200 ms,
  .97-.99 at 260-270 ms; smoothstep fits), the entries left of the gap moving with the left edge and those right
  of it with the right edge (a new entry comes in at the right edge). The previews stay. The last window closing
  takes them away at once, no fade (whole to nothing within one 25 ms frame).
- From one button to another (100%, two films of 24 ms frames, both ways): 300 ms after the pointer came onto the
  other button the previews take its windows and slide there over 365 ms, quick then slow (within 3% of 1 - (1 -
  t)^2 from 304 ms; 1 - cos at 298 and 350 ms fits as well); the window's place and size go between the two, its
  bottom kept; the new titles and small pictures show at once, the pictures fade from the old windows' into the
  new as the frame moves. Bevel95 reads the glass once for the screen-wide strip the tallest frame stands in, on
  the glass's thread: the previews show and slide at once, over the last glass read for that strip (else the
  opaque colour) until the new one is read.
- Aero Peek (100%, films of about 23 ms frames): 300 ms after the pointer came onto a preview, that window alone
  shows over the desktop, the others leaving glass sheets where they were;
  moving to another preview peeks at it at once; the peek ends as the pointer leaves the previews. The Show desktop
  button peeks at the desktop 580 ms after the pointer came onto it, until it leaves (its menu's Peek at desktop,
  ticked by default, grayed without Aero; `seven_peek = no` clears it). The bar, the previews and Bevel95's desktop
  stay above.
- Aero Peek's fade and sheets (measured 2026-12-09 on Windows 7 Ultimate SP1 at 96 DPI, 2560x1323, each scene over
  black, white and the wallpaper; `core/src/seven/peek.rs`, `platform/win/src/peek.rs`): the peek coming, going and
  moving between previews is one linear crossfade of the whole screen, about 200 ms (films 191 to 227 ms), each
  frame (1 - s) x before + s x after within 4 units, overlapping windows too; the fade out starts as the pointer
  leaves. Each hidden window with a caption or a sizing border, not a tool window, leaves a sheet at its extended
  frame bounds: no blur, no colour; DWM's reflection (stretched over the screen, nearest texel, full alpha) once
  under all sheets, then per sheet back to front the top corners' glow in white (DWMWindow part 34, mirrored on the
  right half; 0.75 on the foreground window's sheet, 0.375 on others') inside the outer line, then the outline and
  shadow nine-grid (79x80, margins 13, 12, 17, 19, corners 24; dark line outside a light one at 0.6 inactive, 0.8
  active; `art/assets/seven/peek-sheet.gaf`). A maximized window's sheet stands on its whole window (from -8, -8 at 96 DPI, partly off the screen) and has no glow, the reflection alone at its top (measured 2026-12-10). The window peeked at stays in front of every sheet. Checked on seven
  sheets: within 1 unit on 99% of pixels, at most 18 off at a few corner pixels. On the VM some sheets lost their
  reflection after other windows were activated (taken as its 3D driver). Since Windows 8 DWM hides windows at
  once, and on Windows 11 hides Bevel95's own windows too, so Bevel95 does not call it: one opaque window holds
  the desktop read through the magnifier without the hidden windows, the sheets over it, under the window
  peeked at (or over every window for the desktop); at a peek a picture of the screen as it was fades away over
  it, and at its end the cover fades away over the windows; only on the bar's monitor. Both pictures are read on
  the glass's thread once the pointer has rested (none while it only passes over the previews), so a peek shows
  the time of a read (tens of ms) after its wait; a peek at a window ends when that window closes.

## Windows 7's flyouts' Aero frame and the Aero box of hidden icons (measured 2026-12-09 on Windows 7 Ultimate SP1, `core/src/seven/flyout.rs`, `overflow.rs`)

- Sources: the Windows 7 VM's captures at 96, 120, 144, 168 and 192 DPI (1920x1080 and 3024x1608), active
  captionless test windows with a sizing border (100 to 500 rows high) and the box of hidden icons with one and
  five icons, each over a black and a white desktop and over glass sheets (windows whose whole client is glass)
  of known pixels; aero.msstyles' DWM atlas (STREAM 971). The core's frame equals the eight boxes' captures within
  0.20 of a unit on average, more than 2 off on at most 7 pixels, the worst 6 (a bottom corner at 96 DPI).
- The frame: 8, 9, 11, 12, 13 pixels each side at the five DPIs; from outside a dark line (glass 0.197, nothing
  added), a light line (glass 0.197 and 204 added), the glass, a light line (glass 0.43, 144 added), a dark line
  (glass 0.427, 14 added). Its corners and the shadow round it (13, 12, 17, 19 pixels left, top, right, bottom,
  the same at every DPI) as a nine-grid of DWM's pixels per DPI (`art/assets/seven/dwm-frame-*.bin`: the
  background's share, the glass's, the colour added and a flag byte), the window's corners 24 square.
- The reflection over a window's glass (and its light lines, not its dark ones): DWMWindow part 40 stretched over
  the screen as for the bar, moved across by an eighth of the window centre's distance from the screen's middle
  (`u = (x - (cx - SW / 2) / 8) * 802 / SW - 0.5`, `v = y * 604 / SH - 0.5`), read bilinear, at 0.9 of its alpha.
  Within half a unit rms on eight glass sheets (six at 3024x1608, two at 1920x1080). No parallax down.
- The white over the same: `1 - (1 - glow) * (1 - band)`, the glow DWMWindow part 34's first picture (228x175
  alphas) at 0.75, unscaled from each top corner (the left one on the left half, mirrored on the right half), the
  band part 43's first picture (118 rows) stretched linearly from row `B - 1` down to row `(H + 2B - 5) / 4`, its
  last two rows (3, 3) under it. The bottom corners' pixels each take their own share (most all of it, the outer
  light arc none, two pixels about half).
- PROVISIONAL: on windows taller than about 250 rows the band's last rows are up to 10 darker than Windows' (a
  500-row window at 168 DPI); the box is never that tall.
- The box (100 / 125 / 150 / 175 / 200%): the face as the Basic box's (white; the cells twice the notification
  icon, as many columns as the square root rounded up; 8 columns left of the cells, 10 right, 7 rows above and 7
  below, at every scale), at least as wide as the link and 31 (the link 66 / 79 / 96 / 113 / 128 wide), the cells
  centred in it (the half to the left); the Customize band 43 / 48 / 53 / 58 / 60 rows, the link's ink 17 / 19 /
  21 / 22 / 23 rows down it and one column right of the link's centred place. Faces measured: one icon 97x89,
  110x102, 127x115, 144x128, 159x138; five icons 114x121, 138x142, 162x163, -, 210x202.
- Its window is the face and the frame (one icon at 100%: 113x105), centred on the arrow's picture, its bottom
  8 / 10 / 12 / 14 / 16 rows above the bar's top. The Basic box keeps its one-pixel frame 646464 and its bottom row
  on the row above the bar (a capture at 100%).
- Not matched yet: the link's letters (Windows' ClearType fringes differ from Bevel95's Segoe UI on 259 to 556
  pixels of the link; its ink's place and size are Windows').

## Windows 7's volume flyout (measured 2026-12-09 on Windows 7 Ultimate SP1, `core/src/seven/volume.rs`)

- Sources: the contributor's Windows 7 VM's captures at 96, 120, 144, 168 and 192 DPI, the flyout in every state (at rest, the
  pointer on the picture, on the mute button, on "Mixer", each pressed, muted, the volume at 0, 40, 60 and 100%),
  films of its opening, closing and hover fades at 96 DPI, and at 96 DPI the meter with 1 kHz tones of known
  loudness playing; mmres.dll 3010 (the device), SndVol.exe 110 and 111 (the speaker, muted), aero.msstyles 917,
  918, 919 (the thumb) and 924 (the channel). The core's face equals the captures within a unit on every pixel but
  about ten per shot (at most 5 off), out of the tooltips Windows left fading in two shots, the meter's "ding" in
  the shots where the volume moved, and the link's letters (below).
- The face (white, inside the flyouts' frame: `flyout::border`): 68x289, 78x385, 98x481, 117x578, 127x616 at the
  five DPIs, with the link band (the box of hidden icons' colours) 43 / 53 / 65 / 75 / 86 rows at its bottom.
  Centred on the speaker's picture, its window's bottom `aero_gap` (8 / 10 / 12 / 14 / 16) above the bar. It
  opens and closes at once.
- The device's button (x, y in the face; 8 q + 7 by 8 q + 4): (14, 12), (16, 16), (20, 20), (24, 24), (26, 25);
  its picture 8 q square (32 / 40 / 48 / 56 / 64: 48 shrunk to 40 and enlarged to 56 and 64 by Windows), 3 in
  and 2 down. The mute button (8 q by 8 q - 2): (18, 198), (20, 264), (25, 329), (30, 395), (33, 421); its
  speaker 4 q square at (2 q, 2 q - 1). Under the pointer a button's box fades in four steps over about 200 ms
  (its border 255, 236, 217, 197, 178), and out the same; pressed, the darker box at once and the picture one
  column right (not down). The boxes are cut from the captures.
- The slider: the channel (x, y, w, h) (23, 68, 6, 117), (29, 90, 7, 158), (34, 111, 9, 200), (39, 131, 10,
  245), (39, 139, 12, 262), 924's nine-grid (top row 9B9C9C, B0B0B0..., EEEFEF; sides B0B0B0 and FDFDFD, inside
  E7EAEA; bottom row EEEFEF, FCFCFC..., FDFDFD). The thumb (x, top at 100%, w, h, rows to 0%): (21, 64, 19, 11,
  114), (24, 86, 24, 12, 153), (31, 106, 26, 14, 195), (36, 125, 26, 14, 242), (39, 132, 26, 14, 261); its top
  `round((1 - volume) x travel)` rows down; the theme's images (premultiplied) area-averaged from their content
  to the thumb's size: state 4 (focused) at rest, 2 under the pointer and while held, 1 at half its alpha when
  muted (no hot look then), the muted one a column wider and a row higher from 120 DPI. The keys move it 1%
  (arrows) and 20% (Page Up / Down), Home 100%, End 0. The wedge and ticks right of the channel are cut from the
  captures: (29, 64) 17x125, (36, 86) 16x165, (43, 106) 23x209, (49, 126) 29x255, (51, 134) 33x273.
- The meter, in the channel (inner rows `h - 2`), from GetPeakValue (`peak`, before the volume): silent, the
  channel as at rest; playing, from the bottom `round(peak x volume x inner)` rows green (none when muted), its
  green from CC on its top row to 9A on its bottom one (columns: left 84 G 85, middle 33 G 33, right 8D (G+231)/2
  8D), the channel's bottom row then C1DAC1 / 8CBF8C / C2DBC2; above it up to `round(peak x inner)` rows grey
  (D5D7D7, C3C5C5, E6E6E6). Read every 30 ms.
- "Mixer": Segoe UI 9 pt in 0066CC, its ink centred (rounded right), its top 17 / 21 / 27 / 30 / 36 rows down
  the band; under the pointer underlined across the letters' advances 27 / 33 / 42 / 48 / 55 rows down the band.
  Its letters are the 7 style's ClearType letters as everywhere (Windows 7's ClearType blend, below).
- Clicks: the picture opens the Sound window on Playback, the mute button mutes, "Mixer" the volume mixer. Its
  tooltips ("Speakers: High Definition Audio Device", "Mute Speakers") are not drawn.
- PROVISIONAL: the meter's colours at 120 to 192 DPI (measured at 96, assumed scaled with the channel); the
  40-pixel device picture and the 28-pixel speakers (the shrinking filter is not known: from the captures, within
  a few units); faint remains of the pictures in the device's box at 120 DPI and the mute box at 168.

## Windows 7's Aero Start menu (measured 2026-12-09 on Windows 7 Ultimate SP1, `core/src/seven/menu.rs`)

- Sources: the Windows 7 VM's Start menu at 96 DPI (1920x1080) and 192 DPI (1920x1080 and 3024x1644), each over
  a black and a white desktop; explorer's own windows read in the VM (DV2ControlHost, Desktop User Picture);
  aero.msstyles' StartPanelComposited::StartPanelPriv pictures. Laid on the glass, the core's menu equals the
  captures within 1 on 99.8% of the pixels outside the letters and the program pictures (96 DPI: 168,020 of
  168,319; 192 DPI: 642,153 of 642,872); the rest are the user picture's edge rows (Basic's, GDI+'s shrinking).
- The same layout and the same pictures as Basic's but these: parts 6, 9, 2, 18, 14, 8 and 11 from
  StartPanelComposited (pictures 811 margins 13, 6, 11, 0; 808 0, 8, 8, 0; 806 9, 2, 30, 0; 813 24, 19, 23, 29; 804
  0, 2, 10, 43; the line 816; the separator 810), the same sizes as Basic's 781, 777, 771, 783, 769, 766, 762.
  The hover pictures, the Shut down button and the search box are Basic's.
- On the glass: no DWM frame nor shadow. A pixel the pictures leave wholly see-through (the rounded top corners)
  shows the desktop; every other pixel of the menu is the picture (premultiplied) and, through the rest of it,
  DWM's glass of the bar's colour (`glass.rs`) and the windows' reflection at 0.75 of its alpha, centred on
  explorer's window, which is 20 columns a quarter wider than the menu (491 for 411 at 96 DPI). The right
  column's glass is darkened by 808's black (its alpha 0 at its top, 153 at its middle, 58 at its bottom,
  stretched down the column), the left pane opaque white.
- The user tile stands above the menu: its window's top 28 rows (100%) and 56 rows (200%) above the menu's top
  (7 per quarter), across as Basic's; the right column's first entry 44 and 88 rows down the menu (11 per quarter;
  Basic's 75 and 149 with the tile). PROVISIONAL at 125, 150 and 175%. Where the room above the button has no rows
  for the tile, the tile goes (Bevel95's rule).
- The right column's names and Shut down's in white on the glass as Windows draws letters there (grayscale, one
  share a pixel: `Font::draw_composited`); the left pane's as Basic's.
- Not matched yet: the glass is read once as the menu opens (Windows' follows what changes behind it), on the glass's
  thread: the plain colour stands until it is in.
- All Programs (films on the VM at 96 DPI, 2026-12-09, `seven_start.rs`): the pointer resting on it opens it after
  1.40 to 1.45 s (two films; the cascades' 400 ms is not it; under Aero only: Basic keeps the menus' usual delay).
  Resting on Back does nothing (1.7 s filmed): only its click goes back. Both ways the whole menu cross-fades, uniformly, from the old picture to the new, about 270 ms,
  a quadratic ease-out (0.47, 0.73, 0.91, 0.99 of the way 50, 105, 160, 220 ms in); after a click on Back the fade
  starts 0.2 to 0.3 s later. A tip fades in below the pointer about 0.6 s after it rests on All Programs and goes
  as the switch starts (not drawn yet). PROVISIONAL at other sizes (not filmed).
- The user tile: no look under the pointer and no tip; a click closes the menu and opens User Accounts in the
  Control Panel (`control /name Microsoft.UserAccounts`). XP's and Vista's user pictures keep no click.

## Windows 7's Jump List (measured 2026-12-09 on Windows 7 Ultimate SP1, `core/src/seven/jump.rs`)

- Sources: the Windows 7 VM at 96 DPI (1920x1080): the Jump Lists of Internet Explorer (pinned, closed and open),
  Windows Media Player and Windows PowerShell (not pinned), each over a black and a white desktop, each entry under
  the pointer; films of the opening and the closing; aero.msstyles and imageres.dll. At 120, 144, 168 and 192 DPI:
  Notepad (open, not pinned), Windows Media Player, and pinned shortcuts named with 53, 80 and 102 characters,
  each entry under the pointer; a film of the opening at 192. The core's faces equal Windows' within 1 on 98.2 to
  99.4% of their pixels at every scale (96 DPI: 16,703 of 16,872), the rest letters (18 at most), the program's own
  picture left out.
- Entries (what Windows 7 gives every program): its name (starts it again: its pinned shortcut, else its program
  file), "Pin this program to taskbar" or "Unpin this program from taskbar", and while it has windows "Close
  window" (one) or "Close all windows". A program's own lists (Tasks, recent files) are not shown.
- Below, q is the scale in quarters (4 at 96 DPI, 8 at 192). The face: StartPanelPriv part 12 (picture 779, 1x149,
  margins 9 above and below), its middle stretched at each row's centre. The entries 20, 24, 29, 34, 36 rows high
  at 96..192 DPI; the first 6, 5, 5, 5, 5 rows down the face; each next one 22, 26.5, 31.5, 36.5, 38.5 rows further,
  its place rounded up (Notepad's three at 192: rows 5, 44, 82); the last one 6 rows above the face's bottom. Under
  the pointer the Start menu's program row (795, state 2, margins 3) from 7 columns in to 6 from the right, at every
  scale.
- The pictures 4 q square. The program's (the first entry's) 9 columns in, centred in the entry's rows (the half
  row dropped). The others (imageres.dll 5101 pin, 5100 unpin, 5102 close) 13 - q columns in, q / 2 rows down the
  entry (rounded up); at 168 DPI the 32 taken to 28 to the nearest pixel (exact).
- The letters Segoe UI 9 pt (12, 15, 18, 21, 24 px) in black from 15 + 4 q columns in, their cell 2 rows down the
  entry, smoothed in grey: the same letters as ClearType's, each pixel's share of black by the sum of its three
  ClearType levels (0..18: 0, 8, 18, 28, 46, 62, 74, 83, 92, 113, 122, 139, 159, 173, 190, 214, 228, 241, 255 of
  255; within 1 on average on 12,000 pixels of letters, up to 18 on a few).
- The face 15 + 4 q + the longest line + 11 + 8 q wide, and with DWM's frame at least 230 pixels of 96 DPI, the
  fraction dropped (faces of 269, 323, 378, 434 at 120..192 DPI: an open program not pinned has these). A line keeps
  its first 63 characters; when it had more Windows draws "..." after them, past the width the face gives them
  (names of 80 and 102 characters: faces of 645 and 859, and 753, at 144 and 192 DPI). No widest face.
- Under Aero DWM's frame and shadow round the face (the flyouts' frame), the window 2 q rows above the bar (8..16);
  centred on the slot (`overflow::place`), kept on the screen (Internet Explorer's at the screen's left edge).
- Opening: the window fades in as it rises from 5 q rows below its place, 150 ms, 1 - (1 - t)^2 of the way;
  closing: it fades out as it sinks, 1 - t^2. Each filmed frame is the window at one opacity a, 5 q (1 - a) rows
  low, rounded (14 frames at 96 DPI; 40 (1 - a) at 192). Shift with the right-click opens the window menu instead.
- Under Aero only: Windows 7 Basic keeps the window menu on a right-click, as before.
- Windows Explorer's places (measured at 96 to 168 DPI on Windows Explorer's list; 192 follows the same rules,
  not captured). Above the tasks, "Pinned" then "Frequent" (Bevel95: Windows 11's Quick access, read on a worker
  thread; pinned first, at most 10 frequent; clicking a place opens it, its pin toggles "pintohome"):
  - Face rows, q = 4 to 8: the first title's row is 1, each next one the place above's bottom; a title's first place
    6 + 5 q under it; places and tasks `STEP2` / 2 apart, rounded down (22, 26, 31, 36 at 96 to 168); the tasks'
    part (the overflow's band, `overflow::paint_band`) 15 under the last place, its first task 5 q - 9 under that;
    the face 9 rows under the last task. Faces 247x214 (96, 1 pinned and 3 frequent), 302x279, 360x329, 412x379.
  - A title: 003399 Segoe UI, its capitals from face column 8 (9 at 144 and 168), their tops 7 under its row at
    96; a line 11 q / 4 under its row, 003399 at alpha 77, from 6 columns after the letters to 5 before the
    face's right.
  - Only the tasks widen the list; a place's name is cut with "..." ending 2 columns before its pin's box.
  - A lit place: two 795 boxes sharing a column, the name's from face column 7, the pin's (27 q + 1) / 4 wide at
    the row's right (214..240 at 96). Under the pointer the row lights both (state 2); on the pin the name's box
    dims to state 0. The pin: imageres 5101 (grey, lying) for a frequent place, 5100 (blue) for a pinned one.
  - Not done: state 3 (the just-pinned orange light), a place's tooltip and right-click menu.
- Every other program's own list (`platform/win/src/destinations.rs`, read from Windows' files on a worker thread,
  never written): its AppUserModelID (its windows', its pinned shortcut's, else its program file's path with a known
  folder's GUID, as Windows makes it) names `Recent\CustomDestinations\<CRC-64>.customDestinations-ms` (the
  categories and tasks it gave ICustomDestinationList) and `Recent\AutomaticDestinations\<CRC-64>.automaticDestinations-ms`
  (a compound file: its `DestList` stream lists the items Windows recorded). Shown as Windows 7: "Pinned" (the
  recorded items pinned), then the program's categories in its order (a known one filled with at most 10 recent
  or frequent items; no list of its own: "Recent"), then "Tasks" (no separator first, last or twice), above its
  three tasks. A task starts as the shell starts its shortcut; a recorded item opens in the program.
  PROVISIONAL: a separator (2 q rows, a title's line across). Not done: pinning another program's items (Windows
  has no documented way), a recorded item's own right-click menu.

## Windows 7's Start menu search (measured 2026-12-10 on the Windows 7 VM at 96 DPI, `core/src/seven/search.rs`, `platform/win/src/start_search.rs`)

- Sources: captures and films of the Start menu typed into (programs, Control Panel, files), compared pixel by pixel
  with Bevel95's render (0 differences in the rows, lines, selection, box text, caret and "See more results"; the
  header letters differ, see below).
- Timing: the first key hides the user tile at once and puts the text in the box with the X; the menu cross-fades to
  the results from about 100 ms after the key for 230 to 270 ms (the All Programs fade, 270 ms); the results stand
  about 370 ms after the key. Later keys change them in about 120 ms, no fade. Esc empties the box (results gone in
  about 80 ms, a fade back of 280 to 300 ms); a second Esc closes the menu; Backspace to empty does as Esc.
- The menu keeps its height (476); the right column goes and one white pane spans the width. The band below takes
  814 (783 without the separator) across the left column's width, its last column on to the right frame, which is
  812's right 9 columns (its last 9 rows PROVISIONAL).
- Groups, in this order: Programs, Control Panel, Documents (PROVISIONAL place), Music, Pictures, Videos, Files. A
  group block is 32 high: the header's box (x 11, w width - 22, h 27; the first at y 19) 4 below its top, its words
  (Segoe UI 12 pt, #1E3287, "Programs (21)") at x 18 with their capitals' top 7 into the box, a #E5E5E5 line 13 into
  the box from 6 after the words to 19 short of the right edge. Under the pointer a header is only underlined (the
  words, at capitals + cap + 1); chosen by the keys it takes 603. Clicking it opens Explorer's search for its group
  (Windows 7 opened "Start Menu Search Results in <group>": PROVISIONAL).
- Rows: pitch 21, box 22 at x 25 (w width - 40), a 16 px icon at +4, +3, the black name at +24 with capitals at +6,
  "..." when too long. Chosen by the keys 601 (border #84ACDD), under the pointer 603 (#7DA2CE).
- "See more results": box x 13, w width - 26, h 20, 25 above the band's top; its icon at +2, +1, the words
  (#021571) at +22 with capitals at +5; 601 when chosen by the keys. It opens `search-ms:query=<text>`.
- Rows are dealt one per group in turn while the content ends 4 above "See more results" (21, 246, 4, 9 found:
  3, 3, 3, 2; one group alone shows up to 16). Words are found from their start ("p": PowerShell, Command Prompt).
- Keys: Down goes header 1, its rows, header 2, ..., "See more results", the box, round again; the first row is
  chosen when results come, and stays chosen (by what it is, not its row) when the files come in after; Enter opens
  the chosen one as a menu entry opens (Ctrl+Shift: as administrator); the pointer on the list takes the choice.
- Bevel95's own Quick Search commands are found among the programs, by their words too, and carried out as Quick
  Search does. Vista's Start menu keeps Quick Search on a click in its box, as before.
- The box: text at x + 6, a 1 px caret from 3 to 17 into the box, the X (7 x 7, blue-grey, cut 4) where the magnifier
  stood (a click empties the box). A text wider than the box shows its end; at most 259 characters.
- PROVISIONAL: the header letters (Segoe UI's 16 px is not among the stored sizes: 15 px stands in); other DPIs (the
  places scale by the menu's quarters); Control Panel's tasks (only a table of its items) and their icons; the order
  within a group (programs started most often first); files come from Windows Search a moment after the last key
  (100 ms), grouped and pictured on one thread of their own, and are not held back until the fade ends.

## Windows 7's language button (measured 2026-12-09 on Windows 7 Ultimate SP1, `core/src/seven/mod.rs`, `platform/win/src/language.rs`)

- Sources: the Windows 7 VM with French (France) and English (United States): the bar over black and white
  backdrops at 96, 120, 144 and 192 DPI, and at 96, 120, 144 and 192 the button at rest, under the pointer,
  pressed and its menu; aero.msstyles picture 1046 (13x174, 6 states of 29 rows: normal (empty), hot, pressed,
  disabled, checked, hot checked); msctf.dll / msutb.dll's strings ("Show the Language bar").
- When: while Windows has more than one keyboard layout (GetKeyboardLayoutList); with one, no button. Its letters
  are the window in front's language (its thread's layout, followed every tick): the first two letters of the
  locale's abbreviated name (FRA, ENU, DEU: FR, EN, DE).
- The band: from the programs' band's end (their fade ends at its left) to the notification area, 35, 40, 47,
  (52), 58 wide for "FR" at 96, 120, 144, (168), 192 DPI; on the zone's own colour. Other letters: wider or
  narrower by their ink.
- The letters: white, ClearType, their ink 11, 11, 12, (12), 13 in from the band's left and their tops 13, 17, 20,
  (23), 26 rows below the bar's top. Windows 7's are a smaller Segoe UI from 120 DPI (cap height 9, 10, 12, 15
  rows at 96, 120, 144, 192, where 9 pt gives 9, 11, 13, 17); the style draws its 9 pt letters (Windows 7's
  ClearType blend): at 96 DPI 77 of the band's 1 400 pixels more than 24 units off, the ink a column narrower.
- The box under the pointer and pressed: picture 1046's states 1 and 2 (premultiplied), a nine-grid of sizing
  margins 6, 6, 15, 13; 7 in from the band's left, 20, 24, 28, (32), 36 wide and 26, 30, 34, (38), 42 high (its
  first and last rows empty), centred in the bar's height less 4 (top 5, 7, 9, (11), 13). Lower than its margins
  (26 rows at 96 DPI), the margins are squeezed in proportion (the top one to 15 x 26 / 28 rounded down, 13 rows),
  each by nearest neighbour: Windows 7's rows 0-2, 4-10, 12-14, 16-28 (each captured row within
  2 units of that row laid over the bar).
- The tooltip under the pointer: the language's English name ("French (France)").
- A left click opens the menu at the pointer: one entry per language, its two letters before its name ("FR
  French (France)", "EN English (United States)"), the window in front's checked, a separator, "Show the Language
  bar". Choosing a language switches the window that was in front (WM_INPUTLANGCHANGEREQUEST). Windows 7's menu is
  the text services' flat menu, at 96 DPI 178 x 77: border 646464, a gutter F2F2F2 38 wide (the check's ink at
  5..11, the letters' at 21), the face FDFDFD (names' ink from 45), entries 23 rows, the separator 6 (its line on
  the third), the entry under the pointer 3399FF framed C0DDFC, Segoe UI 9 pt black; at 192 DPI the gutter
  barely grows and the letters run into it.
- Not done (shortcuts): the style's menu is its Windows 7 popup menu with the names only (not the flat menu, no
  letters in the gutter, no "Show the Language bar"); a language with several layouts lists each layout ("English
  (United States) - French") where Windows 7 adds a keyboard button beside the language's; the button looks the
  same while its menu is open; the other looks (95/98/2000's indicator, XP's language bar) show nothing.
- PROVISIONAL: 168 DPI (between its neighbours); the letters' font from 120 DPI.

## Windows 7's bar tooltips (measured 2026-12-10 on Windows 7 Ultimate SP1, `platform/win/src/tip.rs`)

- Sources: the Windows 7 VM at 96 DPI (Aero): captures of the tooltips of Start, pinned Internet Explorer,
  Show desktop, the hidden icons' arrow and the clock, and films of them coming and going (about 100 ms a frame).
- Texts: "Start", a pinned program's shortcut name ("Internet Explorer"), "Show desktop", "Show hidden icons",
  the clock's long date; under Aero a running program's button shows its previews and no tooltip.
- Size: the theme's tooltip (`seven::popup`), the letters plus 13 wide and 20 high (the clock's: plus 12, 21).
  A drop shadow of 3 pixels right and below is not drawn.
- Place: at the pointer's x (Start 27 for the pointer at 27; the arrow likewise), its bottom edge on the top of
  the thing it names: Start's button stands 7 rows above the bar (the box's last row 8 above the bar), Show
  desktop's and the clock's last row just above the bar, the arrow's 2 rows into it; a pinned program's is
  centred over its button wherever the pointer is on it (x 40..138 over the button 59..118); all kept 1 inside
  the screen's right edge.
- Timing: Start, the clock and the others after the double-click time (500 ms), a pinned program after about
  1.5 s (three times it); a fade in from nothing over about 200 ms; gone at once when the pointer leaves, and
  after about 5 s (ten double-click times) if it stays.
- Not done: other DPIs (sizes scaled, PROVISIONAL); the Basic look's tooltip of a running button (its label,
  unmeasured); the shadow.

## Windows 7's network flyout (measured 2026-12-09 on Windows 7 Ultimate SP1, `core/src/seven/network.rs`)

- Sources: the contributor's Windows 7 VM's captures at 96, 120, 144, 168 and 192 DPI (wired, one network: at rest, the pointer
  on the refresh button, the button pressed, the pointer on the link); VAN.dll's markup (UIFILE 1000: the
  connected network's row, the refresh button, the links pane) and strings (2004 "Currently connected to:", 2100
  "Open Network and Sharing Center", 3011 to 3015 the access lines), VAN.dll's icon group 6 (refresh) and
  pnidui.dll 2400 (Home: a house), 2401 (Public: a park bench), 2402 (Work: office buildings), 2407 (unidentified).
  Out of the letters (below), the core's face equals the captures within a unit; each text's ink box equals
  Windows' within a column (the lighter fringes).
- The face (white, inside the flyouts' frame, placed as the volume flyout's on the network icon): 264x114,
  331x154, 397x177, 464x210, 530x232 with one network, the link band (the box of hidden icons' colours: CCD9EA,
  D9E3F0, E8EEF7, EDF2F9, F0F4FA, then F1F5FB) 41 / 54 / 65 / 78 / 86 rows from 73 / 100 / 112 / 132 / 146; no
  separator line. Each more network adds a row 48 / 68 / 74 / 88 / 96 high; with none the face keeps one row's
  height.
- "Currently connected to:" (Segoe UI 9 pt, 000000) its ink from (12, 12), (15, 16), (18, 18), (21, 22), (24, 25).
  The refresh button 24 rp square, its right edge 3 rp in from the face's and 2 rp down: (237, 2, 24), (297, 3,
  30), (356, 3, 36), (417, 4, 42), (476, 4, 48); its icon (SM_CXSMICON: 16 / 20 / 24 / 28 / 32, the 28 cut from
  the 168 capture) 4 rp in. Under the pointer the whole hot button (cut from the captures, icon included)
  replaces it; pressed, the same box with the icon one rp right and down (23 pixels at 144 DPI). A click reads the
  networks again.
- A network's row: its kind's picture (32 at 96 DPI, 48 above) at (10, 33), (13, 42), (15, 51), (18, 64), (20,
  74); its name in Segoe UI 9 pt bold, ink from (50, 37), (71, 51), (76, 56), (81, 66), (85, 74); its access
  ("Internet access", "No Internet access", "Internet and domain access", "Domain access only", "No network
  access") in Segoe UI 9 pt, ink from (50, 52), (71, 71), (75, 82), (80, 97), (84, 107). From Windows' Network
  List Manager: the connected networks, their category (Public, Private as Home, Domain) and connectivity.
- "Open Network and Sharing Center": Segoe UI 9 pt in 0066CC, ink from 41 / 52 / 62 / 72 / 80 and 17 / 23 / 27 /
  33 / 36 rows down the band; under the pointer underlined 27 / 35 / 43 / 51 / 56 rows down the band from its
  first ink column to its last but one. A click opens the Network and Sharing Center.
- The letters are the 7 style's ClearType letters (Windows 7's ClearType blend, below).
- No network connected: "Not connected" for the header and, at the access line's place, "Connections are
  available" or "No connections are available" (van.dll.mui 2005, 2002, 2001); Windows 7's picture beside it
  (VAN.dll 3 and 4) and its Troubleshoot link are left out.
- The Wi-Fi list (PROVISIONAL as a whole: the contributor's VM has no Wi-Fi adapter, so it is van.dll's markup (UIFILE 1000:
  AvailableAdapterListEntry, AvailableNetworkListEntry, NetworkExpandoConnect and NetworkExpandoDisconnect) put
  together with the pieces Windows 7 drew itself, never seen whole). Under the connected networks, when an adapter
  sees networks (`wifi::available`, read on a thread of its own, after a scan when refresh is pressed): rp is
  MulDiv(n, dpi, 96); T the letters' height (15 / 20 / 25 / 30 / 32).
  - The adapter's entry, 32 / 41 / 51 / 60 / 66 high: a 1 rp line of CCCCCC (gtc(CONTROLPANEL, 17, 0)), then
    "Wireless Network Connection" (Windows 7's name for it) in 575757 at 11 rp, 8 rp down, and LISTVIEW 9's
    expanded expando button (15 / 19 / 23 / 23 / 23) 8 rp in from the right, centred on the letters.
  - A network's row, 30 / 40 / 46 / 58 / 60 high (3 rp + max(24 rp, max(4 rp + T, I)) + 3 rp): its name in the
    link colour (bold when connected) at 8 rp, (24 rp - T) / 2 below 3 rp; WlanMM.dll's signal picture (I = 24 /
    32 / 32 / 48 / 48; 3132 + bars secured, 3142 + bars open) 10 rp in from the right; "Connected" (WlanMM 208)
    6 rp left of it, 4 rp below the picture's top; the bars none at quality 0, else 5 x quality / 100 + 1, at
    most 5. Explorer::LISTVIEW 1 under it: state 2 under the pointer, 3 selected, 6 selected under the pointer
    (7x74 at every DPI, its 3-pixel edges kept, the middle sampled nearest at pixel centres; within a level of
    Windows' stretch at 20 to 120 rows).
  - The selected row opens 32 / 42 / 51 / 60 / 66 rows more: 3 rp down, Button 3's check box (13 / 16 / 20 / 20 /
    20) at 9 rp and "Connect automatically" 3 rp right of it (not for the connected network), and Button 1 (state
    5, default; 2 hot, 3 pressed) 10 rp in from the right, the words' width + 24 rp wide and T + 8 rp high (69x23
    / 84x30 / 101x37 / 119x44 / 137x48 for Connect), its words centred; 6 rp below. Connect connects with the
    network's saved profile; without one, an open network gets a profile at once and a WPA, WPA2, WPA3-SAE or
    WEP one through "Connect to a Network" (below), the box giving the new profile's connectionMode (auto or
    manual); an 802.1X network opens Windows 11's own list. Disconnect disconnects. Both close the flyout
    (Windows 7 keeps it open); for a profile that exists the box is not written. A network two adapters hear is
    one row: the connected adapter's, else the one with the profile, else the strongest, so Connect and
    Disconnect go to that adapter.
  - Folding: a click on the adapter's entry (van.dll's VanUiAdapterTileButton, the whole line below its rule;
    the expando inside it is no button) folds its networks away, the entry alone left, and shows LISTVIEW 8 (the
    collapsed expando); a second click unfolds (LISTVIEW 9). Under the pointer the line wears Explorer::LISTVIEW
    1 state 2 and the expando state 2; held, state 6 and the expando state 3 (van.dll's AeroStyle). Folded until
    the flyout closes (whether Windows 7 remembered it is not known). PROVISIONAL: the expando's hot and pressed
    states following the line's (the markup gives the expando its own).
  - The radio off (a deliberate addition, PROVISIONAL places): Windows 7 left an adapter with its radio off out
    of the list, and offered "Turn on wireless capability" only from Network Diagnostics (WLanHC.dll.mui 1009,
    1608), which Windows 11 has not. With every Wi-Fi radio off (`wifi::radio_off`, WlanQueryInterface's radio
    state) the adapter's entry shows, then 8 rp down at its name's x "Wireless capability is turned off" in black
    and, 4 rp under, "Turn on wireless capability" in the link colour, underlined under the pointer; 8 rp below.
    The link turns the radio on with Windows' Radio Management API (Windows.Devices.Radios, RequestAccessAsync
    then SetStateAsync; no administrator needed, unlike WlanSetInterface's radio state), then scans.
  - Location access denied (Bevel95's own, PROVISIONAL places): Windows 11 counts the network list as location
    use and refuses it (WlanGetAvailableNetworkList: access denied) while location is off for desktop apps. The
    adapter's entry then shows, at the radio-off lines' places, "No list: location access is off" in black and
    "Open Windows' network list" in the link colour, which opens Windows 11's own list.
  - Shift+click on the network icon opens Windows 11's own list instead of the flyout.
  - As many networks show as fit above the bar (Windows 7 scrolls the rest). Left out: the warning block of an
    open network (van.dll.mui 2012), the connection's own name (Windows 11's "Wi-Fi").
- "Connect to a Network" (`core/src/seven/key_dialog.rs`, `platform/win/src/key_dialog.rs`; PROVISIONAL as a
  whole: never shown by the contributor's VM, which has no Wi-Fi adapter). Words: VAN.dll.mui 4030 (title),
  wlandlg.dll.mui 260 ("Type the network security key") and DIALOG 301 (a 226 x 55 page: "&Security key:" at 10,
  10; the box 119 x 14 at 70, 10; "&Hide characters" at 70, 25), WLanConn.dll.mui 1001 ("Connecting to %1 . . ."),
  1006 ("Windows was unable to connect to %1"), 1000 ("C&lose"). Dialog units of Segoe UI 9 pt; the 7 frame and
  controls of `aero_controls`; the main instruction in 003399 (Segoe UI 12 pt; the stored 15-pixel letters), 7
  units in, the page 7 units under it, a F0F0F0 command area with a DFDFDF line, OK and Cancel 50 x 14 units, 4
  apart, 7 in. Hide characters starts ticked: the key shows as dots.
  - The key passes through and is not kept: the box is `secret::Secret` (no Undo, no Cut or Copy, hidden or
    not, its room reserved up front, wiped on drop, painted from its length when hidden); the IME is off on the
    dialog; the dialog is left out of the glass reads (`glass::leave_out`), so the
    magnifier never sees it, and it has no picture taken for the close animation (it shows and goes at once).
  - OK (grey while empty) moves the key out of the box and starts one attempt (no other until it ends): the
    profile (WLANProfile v1: the name XML-escaped, the SSID's bytes in hex, ESS, authentication and encryption
    from what the adapter heard, sharedKey passPhrase or networkKey) is written for the current user only
    (WLAN_PROFILE_USER), its XML and UTF-16 copy wiped once WlanSetProfile has them, then it connects; on failure
    the profile is removed. Cancel or Close while connecting, the session's end or a change of look cancels the
    attempt: WlanDisconnect, then WlanDeleteProfile, then the key's memory is wiped; an answer that comes after
    is dropped (each answer belongs to its attempt). The key is never logged.
  - Left out: the progress bar while connecting, the Troubleshoot link after a failure, the USB flash drive line
    (wlandlg 270); Windows 7 had no WPS line.
- PROVISIONAL: the Work, Public and unidentified pictures were not seen on the contributor's VM (only Home), and a domain
  network wears Work's; the refresh button's hover switches at once (the captures are stills) and does not keep
  its hot look while it holds the focus after a click, as Windows' does; the rows of several networks (the
  markup's, not measured).

## Windows 7's property sheets: Bevel95 Settings and Taskbar Properties under the 7 style (2026-12-09, `core/src/aero_controls.rs`)

Under the 7 style's Aero look both sheets wear Windows 7's look; Windows 7 Basic, 95, 98, 2000 and XP draw them as
before (their goldens unchanged). The window host gives them `theme::WIN7_DIALOGS` (`platform/win/src/kit.rs`
`sheet_look`); the other kit windows keep the bar's look (Connect to a Network, which exists only under the 7 style,
wears Windows 7's look under Aero and Basic alike: `open_seven_window`).

Under Windows 7 Basic the bar stays as it was before Aero came (2026-12-12): the notification icons' wider boxes and
the lit boxes over them, the clock and the language button, the language button itself, the parts' fading light and
the Start menu's cross-fade are Aero's only.

- **Layout**: 2000's, unchanged. Windows 7's own Taskbar and Start Menu Properties (explorer.exe.mui DIALOG 6,
  205, 10) are 252 x 218 dialog units in MS Shell Dlg 8 pt with DS_SHELLFONT, which Windows 7 maps to Tahoma 8 pt
  (11 px), 2000's font: the same pixels for the same dialog units. Their own pages are not reproduced: the sheets
  keep Bevel95's pages.
- **Colours** (`WIN7_DIALOGS`): face F0F0F0, 3D light E3E3E3, highlight FFFFFF, shadow A0A0A0, dark shadow
  696969, selection 3399FF with white; a grayed label is not etched.
- **Controls** (`aero_controls`, aero.msstyles' own 96-DPI pictures drawn by the theme rule `xp::paint_part`):
  Button part 1 (push button: 6 states of 23 rows, sizing margins 6, 6, 5, 5, the default button's state 5,
  text black, grayed 838383), 2 (radio button, 8 states of 13), 3 (check box, 20 states of 13; their grayed text
  6D6D6D), 4 (group box: 5 x 6, margins 2, 2, 2, 3, tiled, line D5DFE5, caption black on a gap in the line);
  ComboBox part 5 (a drop-down list: 4 states of 21, margins 3, 3, 4, 4) with part 6's glyph (a 7 x 4 arrow,
  black, AFAFAF grayed); Tab part 1 (5 states of 19, margins 2, 2, 13, 4; the tab in front its state 3, one row
  taller so that it opens into the page, the first tab keeping the pane's left line as part 2 does); the pane
  (part 9) an 898C95 line round a white page (part 10), the line 2 columns short of the page's right edge and 1
  row short of its bottom (white beyond). The pictures hold premultiplied colours (the combo's corners prove it:
  5C5C5C at alpha C8 over white gives 939393); DWM's atlas holds straight ones. The focus rectangle is
  DrawFocusRect's: every other pixel XORed with F0F0F0, one row taller than the text above and below. The lists: ListView's 828790 border with a white line
  inside. Hot states follow the pointer as under XP.
- **Frame, Aero**: DWM's frame (`seven::flyout::paint_around`, the flyouts' measured nine-grid, round the client
  rather than the frame's inside so the caption is glass too) over the glass behind the window (with Enable
  transparency, the screen behind it blurred and coloured, see "The glass follows" below; without, or until it
  is read, one colour: the opaque colour); the caption (rows 6 to 27) is glass as the frame's side is below its corner,
  with the side's glow and the reflection, the top's two inner lines then just above the client (matched to 1 level
  over the contributor's VM's own desktop); the title in Segoe UI 9 pt ClearType black (the contributor's VM's GDI letters,
  `text::segoe_caption`, laid out at Segoe UI's unrounded design advances, 12 px to the em, each letter
  at the next whole pixel: GDI's rounded advances run 3 pixels short over the title) on a white glow, a blurred box round the
  title's line rather than round each letter (fitted within 0.05: 0.42 inside, Gaussian edges 8.2 pixels across
  and 2.5 down, from 4.1 left of the title to 0.6 past it, 1.3 above its cell to 2.4 below); the sheet's icon
  (imageres.dll group 80, 16 x 16) at (8, 7). The X alone is DWMWindow part 9 (part 7 is the X of a group; its
  left edge differs), part 10 when the window is not in front, glyph 12 from the DWM atlas (STREAM 971), states
  normal, hot, pressed, and its glow when hot (part 11). No "?": Windows 7's sheet has none.
- **Dialog letters**: ClearType Tahoma 11 px (`text::tahoma_cleartype`, captured black on white on the contributor's VM); GDI
  clips the first letter's left fringe at the text's left edge, and where two letters' cells overlap their
  levels add (they are not maxed). The advances are the aliased Tahoma 11's.
- **Measured** (Windows 7's Taskbar and Start Menu Properties, 96 DPI): window 414 x 461, client from (8, 30)
  398 x 423 (frame 8 left, right and below; 30 rows above); the X 49 x 21 over x 359 to 407 (6 from the right
  edge), rows 0 to 20, its picture's padding column and row clipped, the glyph at (19, 3) in it; the title's ink
  from x 29 (after the sheet's 16-pixel icon at (8, 7)), capitals on rows 10 to 18.
- **Frame, Basic** (Aero off): uxtheme's Window parts from aero.msstyles: the caption 934, the frame's sides 941 and
  942 and bottom 940, the close button 936 with its 96-DPI glyph 937; their second state (the X's last four) when
  the window is not in front. Measured on the contributor's VM's sheet with DWM's frame turned off for it
  (DWMWA_NCRENDERING_POLICY): the X 31 x 17 at 10 from the right and 10 down; the icon at (10, 10), lighter than
  DWM's (solved from the sheet in front and behind); the title at (30, 11) at GDI's whole-pixel advances, no glow,
  434E54 when not in front. Active and hot: 20 frame pixels differ (the icon's solved edges); behind: 865 (the
  title's 434E54 ClearType blend, `cleartype.rs`).
- **Open drop-down list** (`open_list`, the contributor's VM's Taskbar location list): top line ABADB3 (corners EAEBEC),
  sides DBDCE3, bottom E3E9EF (corners F6F6F8), rows of 13, the one under the pointer 3399FF with white text,
  the text two pixels in and clipped at the row (its first ClearType edge shows); the drop shadow black at 0.443
  at most, fading out over 5 pixels right and below, in over 5 from 5 in from the left and top.
- **Scroll bar** (`scroll_bar`, ScrollBar parts 1 with glyph image 718, 3 with gripper 9, and track 6): exact
  on the contributor's VM's Customize Start Menu list at 17 wide; Bevel95's bars are 16 wide, so the pictures' middle column
  is left out (PROVISIONAL).
- **Motion** (measured 2026-12-10 on a clone of the contributor's VM: Taskbar and Start Menu Properties at 96 DPI, films of
  full-screen frames at about 30 a second; `core/src/aero_motion.rs`): Windows 7's controls cross-fade, linearly,
  from what they showed to their new state's picture (uxtheme's buffered-paint animations), over the time
  aero.msstyles gives for that pair of states: its TRANSITIONDURATIONS (TMT 6000, an INTLIST: the number of
  states, then milliseconds from each state, row, to each state, column), read as data from the VARIANT NORMAL
  table. Button part 1 (push button; normal, hot, pressed, disabled, defaulted, defaulted animating):
  normal to hot 225, hot to normal 1000, to pressed 150, pressed to normal or hot 225, disabled to normal 375,
  defaulted to hot 225, hot to defaulted 1000, defaulted to defaulted animating 1000. Part 2 (radio button):
  hover 225 both ways, pressed 150 or 225, checking at once (unchecked pressed to checked hot 0), the
  unchecked one fading 225. Part 3 (check box): hover 225, pressed 100, checked 100 (unchecked pressed to
  checked hot). ComboBox part 0 (the drop-down list's): 225 in, 635 out, 150 pressed. Filmed: the push button
  in about 225 and out about 1000 (16 even steps), the check box pressed and checked in about 100 each, the
  drop-down list in 225 and out about 640. The default button at rest pulses between its state and the next,
  1000 ms each way (linear; 2 seconds round, filmed), while its window is in front. The tabs change at once
  (filmed: in and out the same frame; their theme data says 750 ms for every pair, which the tab control does
  not use). Not faded (no durations, or not filmed): the group box, the scroll bar, the caption's X (DWM's own
  fade, not measured). A change during a fade starts again from what shows then; the button's label is drawn
  over the fade, not in it. Bevel95 paints a frame every 15 ms while anything fades (about 1 ms a paint at 96
  DPI with the frame kept: `PropertiesWindow` paints DWM's frame again only when its glass or the X
  changes), and not otherwise. The pulse is painted in steps of 100 ms, the default button alone
  (`PropertiesWindow::pulse_at`).
- **Hot area** (the contributor's VM, 2026-12-10): a check box or radio button lights (hot, pressed) while the pointer is
  anywhere on the control, its label too, not only on the box (`aero_controls::lit_by`).
- **The caption's X, measured again** (the contributor's VM at 96 DPI, 2026-12-10, `xcmp` of the X's 49 x 21 against
  Bevel95's): its row 0 is the frame's dark top line (the picture shows from row 1); the glyph's picture
  repeats its outer columns, DWM shows the 11 middle ones (ink from column 20 to 30); the glow lies under
  the button both hot and held. Within 7 levels on average at rest, hot and held (the rest is the glass
  behind, which differs); not in front, the X's shape matches and only the inactive glass differs (as
  above). DWM fades it: hot in about 100 ms, out about 175 (filmed: the glow goes at once, the rest in
  about 150), held at once (`aero_motion`, "caption close").
- **Corners**: the window is shaped (a region, `Form::cut_rows`) to the frame's own round corners, the
  pixels where DWM's frame has no glass (`seven::flyout::cut_rows`: 5, 3, 2, 1, 1, 1 columns at the top
  corners and the same at the bottom ones), so what is behind shows there, as on Windows 7; Windows 11's own
  rounding is turned off for it (DWMWCP_DONOTROUND). Not compared with the contributor's VM pixel by pixel.
- **Opening and closing** (`core/src/seven/window_anim.rs`, `platform/win/src/window_anim.rs`): DWM's
  animation, filmed on the contributor's VM: opening, the window grows from 0.9 to its size and fades in, linearly, in
  about 160 ms (145 at 96 DPI, 170 at 200%), about its middle column and a point about a fifth of the way
  down (23%, 17%); closing, it shrinks to about 0.93 by the square of the time towards a point 77% down and
  fades out late (1 - t^6), in about 190 ms (filmed at 200% only). Drawn by a see-through picture of the
  window over it (the window unseen until it has grown in) or where it was; Windows 11's own animation is
  turned off for the window (DWMWA_TRANSITIONS_FORCEDISABLED) under the 7 style only. Under Aero only:
  Windows 7 Basic had no such animation (its windows show and go at once), and other looks keep Windows' own.
  PROVISIONAL (few films at the contributor's VM's pace); minimizing not measured (the sheets have no minimize).
- **The glass follows** (`platform/win/src/properties_window.rs` `ask_glass`): only under Aero with Enable
  transparency (never under Basic, nor with transparency off). The screen round the window (the bar and the
  window itself left out) is read on the bar's glass thread (`glass::read_later`), never waited for: the frame
  keeps its last glass meanwhile. A read is asked when the window opens or moves, the look or colour changes,
  or another window moves, shows, hides or comes to the front (the bar's window-event hooks, `glass::follow`);
  one at a time, asked again meanwhile it reads once more. The glass is made again only when the screen, the
  window's place or the colour changed, and then only the frame's four strips are blurred (the client covers
  the rest: about a quarter of the window's area, each strip starting on a column of the blur's phase, so the
  pixels are the whole blur's); a new glass is read once more, until two reads agree. Nothing changes: nothing
  is read.
- Other sizes: drawn at 96 DPI and enlarged with the window, as XP's skin is.
- **Compared** (`core/tests/seven_sheets.rs`, ignored tests `compare_windows_7s_taskbar_page` with `VM_PAGE`
  and `VM_MODE`, and `compare_windows_7s_scroll_bar`: Windows 7's pages drawn with these painters at the contributor's VM's
  own control rectangles, over the contributor's VM's desktop). Taskbar page: client 1500 of 164,000 pixels differ (the
  default OK button pulses, about 1340 caught mid-pulse; Apply's grey ClearType blend, 159). Start Menu page:
  1560 (the same two). With the list open: 1640. Aero frame: most pixels within 1 to 2 levels; what differs
  more is in the caption (the title's letters: Windows 7 places each at a fraction of a pixel, our letters are
  whole-pixel captures; the glow's corners) and 1 to 3 levels in the side glow.
- PROVISIONAL: the Aero frame when not in front (paler glass, a channel fit: Windows 7's inactive frame is not
  the active one's glass with other balances, nor an affine of it; still far off); the Toolbars page (its tree
  view) not compared; other DPIs enlarge the 96-DPI pictures; the fades' frames are 15 ms timer ticks (Windows 7's
  own steps came at about 16 a second on the contributor's VM, which may be the VM's own pace); the radio button's and the
  combo's pressed durations taken from the theme, not filmed; the pulse's phase starts when the window opens.

## Windows 7's ClearType blend (measured 2026-12-09 on Windows 7 Ultimate SP1, `core/src/cleartype.rs`)

- The 7 style's letters (Segoe UI with ClearType: the bar, the Start menu, the menus, the flyouts, the Jump List)
  are laid over their background as a stock Windows 7 lays them: ClearType contrast 1200, Windows' default
  (white on black 0, 58, 102, 144, 182, 219, 255 for the levels 0 to 6), measured on the contributor's Windows 7
  VM. Until 2026-12-09 they followed the maintainers' Windows 7 Reference PC, which has the stock values but whose
  emulator draws them differently (114, 155, 186, 212, 234): black on the menus' F0F0F0 gave 221, 200, 175, 145,
  106 for the levels 1 to 5, a stock Windows 7 206, 171, 135, 96, 54.
- The Vista look uses the same table (its Segoe UI letters and the Start menu's bold words), so its letters
  changed with it. Vista has no golden pictures; only its private comparison sees the change.
- The table (`art/assets/fonts/cleartype-blend.bin`): for each of the twelve inks the style draws with (00, FF, 6D,
  57, 28, 45, 4B, 02, 15, 71, 70, C0, each as a grey), every background grey 0..=255 and every level, the value
  GDI itself gave in the VM, drawing Segoe UI 12 px "WMag" into a 32-bit DIB (the levels from the same words white
  on black); the value seen most often where a level gave two (0.7% of the readings). Checked on 144 coloured
  backgrounds: 99.6% of 133 000 channels as the table says, the rest a step off.

## The look's mouse pointers (read 2026-12-08 from each Windows' own files; `art/src/system_pointers.rs`)
Each Windows' default pointers, cut to their visible pixels: width x height and the hot spot (x, y) inside that cut,
at 1x. Sources: 95's and 98's USER.EXE and 2000's and XP's user32.dll (CURSOR resources, 32 x 32, one bit; group
numbers below), Windows 7's default scheme "Windows Aero" (`Cursors\aero_*`, 32 and 48 pixels with alpha) and 7's
user32.dll for the I-beam and the cross (which that scheme leaves empty). "= 95" means identical in pixels, mask and
hot spot to Windows 95's; such pointers are stored once. Above size 1 each is enlarged by the size's nearest whole
number (halfway up), the hot spot in the middle of its block; 7's 48-pixel pictures are not used.

| Role (OCR_) | 95 (USER.EXE) | 98 | 2000 (user32) | XP | 7 (32-pixel picture) |
|---|---|---|---|---|---|
| Arrow (NORMAL) | 11x19, (0, 0), group 100 | = 95 | 12x21, (0, 0), group 100 | = 2000 | aero_arrow.cur 12x19, (0, 0) |
| I-beam (IBEAM) | 7x16, (3, 8), group 101 | = 95 | = 95 | = 95 | user32 101: 7x16, (1, 7) |
| Hourglass (WAIT) | 13x22, (6, 10), group 102 | = 95 | = 95 | = 95 | aero_busy.ani 23x22, (11, 11), 18 frames, 3/60 s each |
| Cross (CROSS) | 17x17, (8, 8), group 103 | = 95 | = 95 | = 95 | user32 103: 24x24, (12, 12) |
| Up arrow (UP) | 9x19, (4, 0), group 104 | = 95 | = 95 | = 95 | aero_up.cur 9x19, (3, 0) |
| NW-SE (SIZENWSE) | 15x15, (7, 7), group 105 | = 95 | = 95 | = 95 | aero_nwse.cur 17x17, (8, 8) |
| NE-SW (SIZENESW) | 15x15, (7, 7), group 106 | = 95 | = 95 | = 95 | aero_nesw.cur 17x17, (8, 8) |
| W-E (SIZEWE) | 21x9, (10, 4), group 107 | = 95 | = 95 | = 95 | aero_ew.cur 23x9, (11, 4) |
| N-S (SIZENS) | 9x20, (4, 9), group 108 | = 95 | 9x21, (4, 10), group 108 | = 2000 | aero_ns.cur 9x23, (4, 11) |
| Four-headed (SIZEALL) | 21x21, (10, 10), group 109 | = 95 | 21x21, (10, 10), group 109 (other pixels) | = 2000 | aero_move.cur 23x23, (11, 11) |
| No (NO) | 20x20, (9, 9), group 110 | = 95 | = 95 | = 95 | aero_unavail.cur 16x16, (8, 8) |
| Hand (HAND) | none: the arrow shows | 17x22, (5, 0), group 114 | 17x22, (5, 1), group 114 | = 2000 | aero_link.cur 17x22, (4, 0) |
| Arrow + hourglass (APPSTARTING) | 22x19, (0, 0), group 111 | = 95 | 22x21, (0, 0), group 111 | = 2000 | aero_working.ani 24x27, (0, 8), 18 frames, 2/60 s each |
| Arrow + ? (HELP) | 22x19, (0, 0), group 112 | = 95 | = 95 | = 95 | aero_helpsel.cur 21x23, (0, 0) |

The 95 to XP pointers are black, white, see-through and inverted (the I-beam and the cross invert the screen); 7's
I-beam and cross too; 7's others have alpha. The pictures side by side: `core/tests/golden/pointers-*.png`.

## Windows Vista Basic's taskbar (measured 2026-12-09 on the Vista Reference PC, 800x600, 96 DPI; `core::vista`, `core/tests/vista_pc.rs`)

| Part | Value |
|---|---|
| Bar | 30 rows; the theme's 1x30 picture (TaskBar part 1) repeated across, no fades; rows 545454, B4B5B5, a gradient 8B8C8C..48494A, 1B1D1F..17191A, last 131415 |
| Orb | the theme's picture at x 0, 8 rows above the bar (Windows' own window); its part inside the bar x 0..59 |
| Start button (for pointing) | x 0..53 |
| Quick Launch | locked: buttons 23 wide over the bar's height from x 62; icon 3 in, 7 down; hot and pressed: TaskBar::Toolbar part 1 (6 states of 29, margins 6, 6, 15, 13); the task buttons from x 160 whatever the icons; the chevron 17 wide ending 2 before x 160 |
| Task button | TaskBand::Toolbar part 1 (134x29, 6 states: normal, hot, pressed, -, front, front hot), margins 5, 5, 15, 13, laid over the bar's 30 rows from its top (rows by Windows' row rule, columns from the source column under each one's centre); its first and last columns see-through |
| Task widths | 151 while there is room; else the room shared, the columns left over one each to the last buttons (471 columns: five of 94, 94, 94, 94, 95; four of 117, 118, 118, 118); 41 at least (the icon alone, no label), then pages with the arrows 17 wide before the notification area |
| Button content | icon 16x16 10 in and 7 down; label 30 in, white Segoe UI 9 pt ClearType, capitals rows 10..18; cut short with "..." to 14 before the picture's right edge; pressed and in front: icon and label 1 right and 1 down |
| Group | label "10 Notepad" (Vista's count bold); a white arrow of 7, 5, 3, 1 columns on rows 13..16, its right column 5 before the picture's right edge |
| Notification area | no picture of its own; the arrow for hidden icons (19x20, 3 states) at its left edge, 5 down; icons 18 apart, 7 down, from 2 in (20 after the arrow); the system's icons (network, speaker) after a gap of 10 |
| Clock | one line, white Segoe UI 9 pt ClearType, capitals rows 10..18, ending 13 before the screen's edge; its part the widest time and 18 |
| Popup menus | Windows 7's at 100% (border 3, gutter 28, entries 22, separators 8) with Vista's own entry under the pointer (13x21, margins 6, 6, 4, 4), separator (144x6) and check background; unavailable letters 808080; shortcut texts end 9 before the edge |
| Group list | dark (TaskBandGroupMenu part 0, margins 2, 3, 2, 3); entries 26 apart, no room above or below; icon 12 in, centred; letters 7 after it, white; 25 right of the longest name |
| Tooltip | Tooltip part 1 (margins 4), the letters' width and 13, 20 high, letters 575757 6 in |

### Windows Vista Basic's Start menu (measured 2026-12-09, `core::vista_start`)

| Part | Measured |
|---|---|
| Window | 406 x 569 at 800x600, from the screen's left edge, its foot on the bar; shaped by its pictures' alpha (below 10 of 255 see-through), painted over black; at 100%, enlarged whole above size 1 |
| Left part | x 0..260: StartPanel part 4 (20x360, margins 13, 6, 13, 0) to All Programs' rows; those 30 rows part 2 (20x23, margins 13, 6, 4, 18); then the search band, 37 rows: black, a 737373 line in column 1 and on the row above the foot, column 0 and the foot black |
| Right part | x 261..405: StartPanel part 6 (8x427, margins 0, 7, 7, 2) over the whole height |
| Pane line | part 5 (232x2) at x 20, two rows above All Programs' rows; separators part 7 (133x2) at x 269, 3 rows each |
| Program rows | from row 11, 38 apart, the box x 11, 246 x 36; picture 32x32 2 in; name pen at x 49, its cell 10 below the box's top, 282828; at most 9 programs |
| Right entries | from row 75 (11 without the user tile), 35 apart, +3 at a separator; box x 268, 132 x 33; name pen at x 276, cell 9 below, white; Recent Items' arrow a white triangle of 1, 2, 3, 4, 3, 2, 1 columns 12 in from the box's right and top |
| Under the pointer | StartMenuHover::TreeView part 1 state 2 (7x74, margins 3) over the row's box, both columns and the tree; All Programs: part 12 state 1 (5x23 a state, margins 2, 2, 11, 6) at x 11, 3 below its rows' top, 246 x 23 |
| All Programs | arrow part 3 (18x18 at 96 DPI) at x 13; "All Programs" Segoe UI bold 9 pt ClearType, ink box 71x12 at x 49, 10 below its rows' top; Back: part 17's arrow, "Back" 28x9 likewise |
| Tree (All Programs in place) | rows 19 apart from row 11, its window as tall as its whole rows (25 rows at 569); picture 16x16 at x 13 + 19 a step, name 5 after it, its cell 2 below the row, black; scroll bar 17 wide at the pane's right edge (Windows 7's pictures) |
| Search box | SearchBox part 1 state 4 (9x23, margins 3, 5, 5, 5) at x 7, 6 below the band's top, 254 x 24; magnifier 17x17 at the box's x + 233, y + 3; hint "Start Search" Segoe UI italic in 575757 at x + 9, y + 8 (its ink box) |
| Buttons | explorer.exe 7051/7052/7053 (53x24 a button: normal, pressed, under the pointer; straight alpha): power at x 266, lock at x 319, 6 below the band's top; the arrow button part 19 (23x30, 3 states, margins 3) at x 372, 23 x 24, its glyph part 19's 7x9 centred |
| User tile | its frame and picture 62x62 at x 303, row 5 || Orb above the bar | StartBottom::Button 872 (60x46 a state) laid at x 0, 8 rows above the bar's top: its 8 rows above the bar shown over what is behind with their own alpha (a window of its own, as Vista's), above the Start menu's foot |

## Windows 3.1 (measured 2026-12-10 on the 3.1 Reference PC, VGA 640x480, 16 colors; `core::win31`, `core/tests/win31_pc.rs`)

Windows' logical 16 colors throughout (the captures' emulated VGA palette is translated back: navy
0000A8 -> 000080, gray C0C7C8 -> C0C0C0, dark gray 87888F -> 808080, as for the 95 look's 16-color
captures). The Windows Default scheme: desktop C0C0C0, application workspace, window and menu FFFFFF,
active caption 000080 with white text, inactive caption FFFFFF with black text, borders C0C0C0, frame
000000, button face C0C0C0, shadow 808080, highlight 000080 with white text, gray text 808080.

| Part | Value |
|---|---|
| Sizable frame | 1 black, 2 border color, 1 black; black ticks across the border 22 px from each corner |
| Caption | 18 rows + 1 black row; title in the System font (VGASYS.FON, 16 px), centred between the system box's line and the buttons, its cell 1 below the caption's top |
| System box | 18 x 18 (VGA.DRV OBM_CLOSE: top-level bar 13 x 3, MDI child's 7 x 3), a black column right of it |
| Minimize / maximize | 19 x 18 each including a black column at the left (VGA.DRV OBM_REDUCE/ZOOM/RESTORE) |
| Menu bar | 18 rows + 1 black row; a title is its letters + 8 on each side, rounded to whole steps of 8 (Program Manager: File 40, Options 64, Window 72, Help 48 for letters 24, 50, 52, 30), the letters 8 in, their cell at the bar's top; chosen: navy, white letters; access key underlined one row under the baseline, as wide as the letter's advance and the bold's overhang |
| Dialog frame | 1 black, the caption color 4 wide (3 at the top), a 1 px white line; caption at +6, +5 |
| Drop-down menu | white, 1 px black border, 1 px C0C0C0 shadow right and below (from 1 in); items 18 rows, the label's pen 16 from the border, shortcuts 8 after the widest label, the border 15 after the widest line; separator 7 rows, black line on the 4th across the whole menu; grayed items gray and selectable |
| Push button | 1 black outline, corners cut; default: a second full outline inside; 2 white rows/columns at the top and left, 2 gray at the bottom and right; label x = (w - text - 3) / 2; focus dots from 3 left / 1 above the label's cell to 3 right / 1 below it |
| Dialog letters | a template's named font: MS Sans Serif 8 BOLD (Exit Windows, the Task List); a message box: the System font |
| Exit Windows | 290 x 110; icon (VGA.DRV's information icon) at client +8,+8; text at client +52, its cell 8 below the icon's top; OK and Cancel 70 x 23, 35 apart, centred, 49 below the client's top |
| Task List | 290 x 203; list box 9,28 272 x 93 (rows 13, 7 shown; dotted focus by palette inversion); Switch To 7,138 / End Task 96,138 (79 x 23) / Cancel 185,138 (96 x 23); a 2-row black line at 165; Cascade, Tile, Arrange Icons at y 170 |
| Desktop icons | cells 75 x 72 from the bottom-left; picture at x = 75 i + 23, the bottom row's picture 70 above the screen's bottom; label MS Sans Serif 8, its first cell 2 below the picture; wrap at 72 px; the selected label's navy box the widest line + 4, the letters 1 in from its left |
| Wrapped labels | a line broken at a space counts that space: the widest line with its space sets the width, each line is centred in it with its space ("Clipboard " 47 wide, "Viewer" 7 in) |
| Long labels (3.1 itself) | Wrap Title on: wrapped at spaces only, as many lines as the title needs (five seen), running down over the row below; a word wider than the cell stays on one line over its neighbours, its left kept at the screen's edge; each later icon's label covers the earlier one's; the selected label whole on navy, on top (captures L01 to L06; Program Manager's items the same, clipped at the group window's edge) |
| Long labels (Bevel95) | lines of at most 72 px, a wider word broken where the line is full; unselected at most 3 lines, the last ending in "..." when cut; the selected label whole, drawn last, kept on the screen; the desktop's rows 73 apart and the bottom row's picture 73 above the screen's bottom (3.1: 72 and 70), so 32 + 2 + 3 x 13 = 73 rows fit; only the rows the screen holds are drawn (the rest through the Task List) |
| Scroll bar | 17 wide, both black edges counted; arrows VGA.DRV's 17 x 17; in a window its black edges lie over the lines round the inside (a group's vertical bar over the frame's inner line and the caption's line; the horizontal one over the frame's inner line; the corner between them silver in a black line): each bar takes 16 from the view |
| Program Manager | first start 68,48 512 x 336 on 640 x 480; the MDI client 4,42 (in the window) 504 x 290, white; menu titles File / Options / Window / Help |
| Group window | the sizable frame with the child's system box; first start Main at 0,0 416 x 202 in the client; Cascade: each 22 right of and below the one behind, the client less 22 per window (four: 416 x 202); Tile: columns as Windows' MDI tiling (four: 2 x 2 of 252 x 145, the first column the one in front) |
| Group items | cells 75 x 72; picture 23 from the cell's left, 2 from its top; label MS Sans Serif 8, its first cell 33 below the picture's top, centred on the picture's middle by the wrapped-label rule; chosen (in the active group only): navy box from 2 left of the letters to 2 right of the widest line, from the first cell's top to 2 rows under the last |
| Group icons | the desktop icons' grid inside the client, from its bottom-left (Accessories' picture 23,220 in the client) |
| Group maximized | caption "Program Manager - [Main]"; the group's system box (child bar) 18 wide at the menu bar's left, a black column after it, the titles from 19; the group's restore button (19 x 18) at the menu bar's right; the group's inside the whole client |
| Run (3.1) | 378 x 161; "Command Line:" (MS Sans Serif 8 bold) at 10,44; field 10,61 235 x 20, black 1 px border, text 3 in, its cell 3 down; Run Minimized's box 10,95, its letters 18 right of the box, a row under its top; OK 294,34, Cancel 294,61, Browse... 294,89, Help 294,123, each 70 x 23; OK shown as the default only once something is typed (captures 11, 30b); at 36,51 from Program Manager's corner |
| Menu check | VGA.DRV's check 1 in from the menu's border, 2 below the item's top |
| Quick Search (3.1 dress, Bevel95's own) | Run's dialog 378 x 211: "Search for:" at 10,44, Run's field, a list box 10,89 235 x 106 (rows 13, 8 shown, MS Sans Serif 8 bold, no pictures), Run (default) and Cancel where Run has OK and Cancel; centred on the screen |

## Windows 7's task buttons: progress and flashing (measured 2026-12-09 on a clone of the contributor's VM, `core/src/seven/mod.rs`)

**Receiving progress.** ITaskbarList3 in each program finds the first `Shell_TrayWnd` and sends to
the window in its `TaskbandHWND` property `WM_USER+64` (SetProgressValue: wParam the window,
lParam done of 65534) and `WM_USER+65` (SetProgressState: 0 none, 1 indeterminate, 2 normal, 4
error, 8 paused). Bevel95's stand-in tray carries that property pointing at its bar, so progress
arrives with no injection; each message is passed on to Explorer's own taskband. A value turns a
none or indeterminate state normal.

**Progress** (100% and 125%), under the button's light and frame, over the bar: aero.msstyles
TaskBand2 pictures 1018 (green, normal), 1020 (yellow, paused), 1019 (red, error), 1021 (the
marquee), each 42x5 premultiplied, laid opaque as stored, rows stretched with margins 2 and 2,
columns with 2 and 3 (yellow 2 and 2, the marquee 0 and 0). The fill is round(button width x done
/ 65534) wide, at least 4; a fill narrower than the side margins draws them, ending at the fill's
end (0 to 7% show the same 3-column sliver; 8% is 5 wide). The marquee is as wide as the button and
crosses it from fully left to fully right in 1500 ms, linearly, again and again. Under the
pointer and pressed, the button's light is laid over the fill; the front window's frame lies over
it too. Checked within 2 levels outside the icon for green, yellow and red at 50% and 100%,
inactive and in front.

**Flashing** (100%). Windows sends HSHELL_FLASH and HSHELL_REDRAW in turn every 530 ms (the caret
blink time; FlashWindowEx count n: n flashes then a last HSHELL_FLASH; FLASHW_STOP: one
HSHELL_REDRAW; ForegroundFlashCount 7). Explorer draws a flashing button as the theme's orange
(1014 state 7) laid under the running frame (state 1, also under the pointer and pressed: no frame
change, no pointer light), with a light of 0xFFE466 (the measured hot light's shape, its middle
one column right of the button's) between them. Each HSHELL_FLASH lights orange and light within
50 ms; they hold 1050 ms; after the last one the button dims five times 2020 ms each (down, up,
down, up, down) to half the orange and a sixth of the light, then in 2000 ms the light goes out
and the orange becomes whole, and stays until the window comes to the front. An HSHELL_REDRAW
lights both, then puts the light out in about 400 ms and the orange in 560 ms. PROVISIONAL: the
mid-fade colours are within about 5 levels (two curves stand for Explorer's own fade), the flash at
other scales, a progress and a flash together (Explorer showed one or the other; Bevel95 lays the
orange over the fill).

## Windows 7's task buttons: launch feedback, pin and unpin (measured 2026-12-10 on a clone of the contributor's VM at 100%, `core/src/seven/mod.rs`, `core/src/tasks.rs`)

- **Launch feedback.** A pinned program that is not running, clicked: its slot shows the frame of
  the button in front (state 4; same light top-down fill, measured row by row within a few levels),
  fading in from about 250 ms after the click, nearly whole at 890 ms, slowing down
  (`launch_look`). Its program's first window ends it (the slot becomes that window's button,
  which wears the same frame). With no window (a pinned `wscript.exe` that shows none), it holds
  until 5050 ms after the click, then goes out evenly in 1050 ms. Internet Explorer's warm start
  showed its window at about 470 ms. Not measured at other scales: the frame is the theme's,
  laid at each scale like the other states.
- **Pin and unpin of a running program** (Calculator, after Notepad, both running and not pinned;
  pinned and unpinned through the shell's verb): nothing on the bar changes, not a pixel of its
  slots; the button keeps its place and its look (`seven_bar::keep_places`: its slot's id turns
  from its program file to its shortcut and back, in the same place). Bevel95 announces the new
  shortcut before writing it (`create_named_shortcut`'s `naming`, `seven_store::pinned_now`), so
  no paint ever sees it as a slot of its own: it is its program, with its program's picture,
  until the store reads it whole; a shortcut without a picture of its own shows its program's
  before the default one; a shortcut deleted (unpinned) is not read again, so it never shows the
  default picture while Quick Launch's list still holds it. Before (2026-12-09), the shortcut was a
  slot of its own with the default program's picture until its target was read, and then it
  vanished into the running button.
- **Unpin** of a pinned program that is not running: its slot goes at once (no fade), and the slots
  after it slide back to their places in about 250 ms, as after a drag (`SEVEN_SLIDE_MS`,
  `Motion::seed`).

## Display Properties' Settings tab (measured 2026-12-12 on the 95, 98 and 2000 Reference PCs, True Color, 800x600; `core::display::settings`)

In the 404x448 window's own pixels (the page's dialog template from 13,51; 1.5 pixels across and 1.625 down per
dialog unit).

| | 95 (measured) | 98 (dialog 159) | 2000 (dialog 157) |
|---|---|---|---|
| Monitor picture's corner | 110,60 | 110,76 | 110,64 |
| "Display:" / its line | none | 24,253 / 24,269 | 24,253 / 24,269 |
| Colours group (frame) | 24,241 173x59 "Color palette" | 24,307 173x59 "Colors" | 24,302 173x64 "Colors" |
| List field | 33,251 155x21 | 33,318 155x21 | 33,313 155x21 |
| Colour bar (sunken line) | 33,277 155x15 | 33,344 155x15 | 33,342 155x15 |
| Screen-area group (frame) | 207,241 173x59 "Desktop area" | 207,307 173x59 "Screen area" | 207,302 173x64 "Screen area" |
| Slider (control) | 247,251 87x24 | 247,318 87x24 | 247,313 87x28 |
| Buttons | Advanced Properties 238,376 141x23 | Advanced... 301,376 78x23 | Troubleshoot... 205,376 84x23; Advanced... 295,376 84x23 |
| Other | Font size group 24,309 356x59, its list 33,319 338x21, "Normal size (96 dpi)" at 33,348; box at 24,380 | grayed ticked box at 24,380 | - |

- The slider: its channel a 2-pixel sunken line 71x4 at the control's +8,+9; the thumb 11 wide and 21 high at
  +13,+2 (95, 98) or +12,+2 (2000): highlight top and left, light inside them, shadow and dark shadow right, its
  point the last 5 rows; 2000 draws 18 ticks in black at +24 (3 rows, the two ends 4), at +13 + round(i x 60 / 17).
  95 and 98 draw none.
- The colour bar: 153x13 inside a 1-pixel sunken line (shadow top and left, highlight bottom and right), every row
  alike; 95's and 98's the same pixels, 2000's its own (shifted one pixel).
- The list's words, from each PC's desk.cpl string table: 98 "16 Color", "256 Color", "True Color (32 bit)";
  2000 "16 Colors", "256 Colors", "True Color (32 bit)".
- The list's focus: dots with black between, as on the Background page's Display list.
> **NOTE:** Bevel95 currently gets wrongly flagged as a virus by antivirus software because it is new and hides your taskbar. If you don't like this, come back later when it has stopped getting flagged.

<p align="center">
  <img src="docs/img/bevel95_logo_github_v1.gif" width="500" alt="Bevel95" />
</p>

<p align="center">
    <a href="https://github.com/madkmedia/Bevel95/releases">Download</a> | 
    <a href="https://madkmedia.github.io/Bevel95/">Website</a> | 
    <a href="https://patreon.com/madkmedia">Patreon</a>
</p>

<h1 align="center">Bevel95</h1>

<p align="center">
    Transform Windows 10/11 into pixel-perfect classic Windows (<b>3.1</b> / <b>95</b> / <b>98</b> / <b>2000</b> / <b>XP</b> / <b>Vista</b> / <b>7</b>) <b>without modifying a single system file!</b> Gone are the days where you had to spend hours nervously tweaking your system.
</p>
<p align="center">
    If you enjoy the nostalgia, consider <b>donating</b> <a href="https://patreon.com/madkmedia">here</a> to support the project.
</p>
<p align="center">
Bevel95 is an art project for nostalgia / educational purposes only. It is not affiliated with or endorsed by Microsoft. It is not an operating system and does not contain any original Microsoft software.
</p>

# Screenshots

<p align="center">
    <picture>
      <source media="(min-resolution: 1.9dppx)" srcset="docs/img/bevel95-2x.gif" width="600">
      <source media="(min-resolution: 1.4dppx)" srcset="docs/img/bevel95-2x.gif" width="800">
      <source media="(min-resolution: 1.2dppx)" srcset="docs/img/bevel95.gif" width="480">
      <img src="docs/img/bevel95.gif" width="600" alt="Windows 11 with its own taskbar, then the same desktop turned into the Windows 98 look by Bevel95: the Start menu opened out to Minesweeper, Minesweeper and the Calculator, then the same desktop in the Windows 2000 and Windows 95 looks">
    </picture>
</p>

# Classic Features

- Makes your system look like Windows **3.1**, **95**, **98**, **2000**, **XP**, **Vista**, or **7**.
- Includes classic-looking **taskbar** and **start menu**.
- Includes classic-looking **desktop** including wallpapers, icons, & display properties in 95/98/2000 themes.
- Includes classic-looking apps like **Windows Explorer**, **Internet Explorer**, and **calculator** (Windows Explorer also in XP; the rest not in XP/7 yet).
- Includes classic-looking games like **Minesweeper**, **Solitaire**, and **Hearts** (not in XP/7 yet; Hearts only in 95/98, like the originals).
- **Does not change ANY system files.** Draws over your screen only. **Ctrl+Win+T** toggles it off.
- It's more faithful pixel perfect than any other theming method. Try to spot a difference!

# Modern Features

- Find program and settings fast with **"Quick Search"** (Win key).
- Taskbar supports optionally **grouping buttons by program**.
- Classic Windows Explorer supports **tabs**.
- Optional make your screen look and feel like an old **CRT** monitor ("Monitor Lines").
- Browse the modern web in a browser that looks like the classic IE 4/5.

# Basic Usage

1. Download the newest installer or portable zip on the [releases](https://github.com/madkmedia/Bevel95/releases) page.
2. Use **Ctrl+Win+T** to toggle between Windows 11 and Bevel95.
3. Adjust settings such as scale (2x recommended on most systems) by right clicking the taskbar and selecting Bevel95 > Settings.
4. To **update** Bevel95, right click the taskbar and select Bevel95 > About, then "Check for updates".
5. To **exit** Bevel95, right click the taskbar and select Bevel95 > Exit.
6. To **support** Bevel95, right click the taskbar and select Bevel95 > Support Bevel 95.
7. To **report a bug** or **request a feature**, make a post on the [issues](https://github.com/madkmedia/Bevel95/issues) page.

# How does it work and is it safe?

Bevel95 was written to be as easy and safe as possible. Unlike many other methods for theming your system, Bevel95 **does not modify or replace a single system file or app on your computer**. Instead, Bevel95 merely hides your system task bar (only while it runs) and **draws over your screen**, just like a game would. When you exit Bevel95, your system is still there waiting for you underneath. You can also fast toggle back and forth between your default interface and Bevel95 using **Ctrl + Win + T**.

Additional FAQs:

**Why do I see warnings when I download or open the installer?**
  - Because the program is new, your browser may warn that the file "isn't commonly downloaded". Choose **Keep** if it asks. 
  - Bevel95 is not yet "signed" (because that costs money). When you start it, a blue box labled **Windows protected your PC** ("Unknown publisher") may appear. Click **More info**, then **Run anyway**. On a PC with **Smart App Control** switched on, Windows blocks unsigned programs outright: Bevel95 cannot run there unless Smart App Control is off.

**Why does my anti-virus software warn about Bevel95?** 
- Some anti-virus programs warn about Bevel95. None of them has found an actual virus in it. Their warnings carry names like "Generic" or "Suspicious", which means the program guessed from what the file looks like, not from what it does. Bevel95 gets these guesses because it is new, small, and replaces your taskbar, which is something anti-virus programs are wary of. Each release is reported to the anti-virus makers, which should eventually lead them to stop flagging it. If yours blocks Bevel95, you will have to explicitly allow it in your AV software, or simply don't install it until they stop falsely flagging it in the future when the program is less new. Bevel95 is open source, so anyone can read exactly what it does.

# Other things to know

### Shortcuts

- **Ctrl+Win+T**: switch between Bevel95 and your normal Windows taskbar.
- **Ctrl+Win+W**: switch the classic desktop on or off.
- **Win key**: opens the Start menu or Quick Search (your choice in Bevel95 Settings).
- In folder windows: **Ctrl+T** opens a new tab, **Ctrl+W** closes one, **Ctrl+Tab** goes to the next. A middle click on a folder opens it in a new tab.

### Important options and settings

Everything is under **Bevel95** in the taskbar's right-click menu.

- **Theme and size**: Bevel95 > Settings. Size 2x suits most screens. Sizes between whole numbers (1.25x, 1.5x, ...) can be chosen too, but only whole numbers are pixel-exact.
- **Classic desktop, tabs, grouping, what the Win key opens, starting with Windows**: also in Bevel95 > Settings.
- **Switching off for a moment**: **Ctrl+Win+T**. While your normal taskbar shows, a small silver **B** near the clock (perhaps behind the little arrow) says Bevel95 still runs. Click it to switch back.
- **Exiting**: Bevel95 > Exit, or the **Exit Bevel95 - Return to Windows 11** shortcut on your desktop ("Windows 10" on Windows 10).
- **Updating**: Bevel95 checks for a new version by itself. When there is one, the taskbar's right-click menu shows **Updated version available!** at the top. Download the new installer and run it: it updates your copy and keeps your settings (a portable copy is updated with the new portable zip instead, see below). The check can be switched off in Bevel95 > Settings > General.
- **Monitor Lines**: Bevel95 > Monitor Lines, at sizes 2x and up.

### Files and logging

All files and settings are stored in `%LOCALAPPDATA%\Bevel95`, except for portable copies which keep them next to `bevel95.exe`. Every file Bevel95 keeps there, and what each one is for, is listed in [docs/files.md](docs/files.md).

Bevel95 also keeps a log in `bevel95.log` that is useful to include when reporting bugs. It logs everying Bevel95 does and writes, and anything Windows refuses to do that is asked of it.

### Uninstalling Bevel95

Open Windows' Settings > Apps > Installed apps > **Bevel95** > **Uninstall**. It removes the programs, the shortcuts and your Bevel95 settings. If you used its Internet Explorer, it asks first whether to delete that browser's history, cookies and cache too. If any of Bevel95's programs are open, it asks before closing them. A copy installed by 0.1.10 to 0.1.13 and not updated since removes itself the way that version did. If an antivirus removed `bevel95.exe`, Uninstall says so and offers to remove the rest of the program files while keeping your settings; running the installer again repairs the copy instead. Only a copy whose files were copied into the folder by hand, without the installer, removes everything but its own `bevel95.exe`, then opens its folder so you can delete that last file yourself.

A portable copy is removed by exiting it and deleting its folder.

# More detailed installation notes

**What you need**: Windows 11, 64-bit. Windows 10 is reported to work but is not tested by us.

**The installer** is one file, `Bevel95-<version>.exe`, an ordinary installer (made with Inno Setup) that holds all of Bevel95's programs. Double-click it and click **Install**:

- **The first time**, it copies the programs to `%LOCALAPPDATA%\Bevel95`, puts two shortcuts on your desktop (**Bevel95** and **Exit Bevel95 - Return to Windows 11**) and adds Bevel95 to Windows' list of installed apps. When Bevel95 first starts, a welcome window over the taskbar asks for the look, the size, whether to show the classic desktop, what the Win key opens, whether Bevel95 starts with Windows and whether to check for new versions; the taskbar changes as you choose, and **OK** keeps your choices.
- **Over an installed copy**, it updates it and keeps your settings. It closes the running Bevel95 taskbar (your Windows taskbar comes back meanwhile) and starts it again afterwards, and it asks before it closes any other Bevel95 program that is open.

**The portable zip**, `Bevel95-<version>-portable.zip`, is Bevel95 as a portable copy that runs from its own folder and keeps its settings and log there, such as on a USB stick. Unzip the whole zip first, into a folder of its own (right-click the zip, **Extract All**), then start `bevel95.exe` from that folder. Do not open the zip and double-click `bevel95.exe` inside it: Windows then runs it without its other files, and Bevel95 says so and does not start. To update it, exit Bevel95 and unzip the new portable zip over the same folder; when Windows asks, keep your own settings.txt.

**Checking the download**: each release lists the SHA-256 fingerprint of its files. To compare, run `Get-FileHash Bevel95-<version>.exe` in PowerShell.

**What Bevel95 changes on your PC**:

- It hides your Windows taskbar while it runs and always gives it back: when you exit, when Bevel95 crashes, even when it is ended from Task Manager.
- It writes to the registry for two things only: "Start Bevel95 when Windows starts" (if you tick it) and its line in Windows' list of installed apps (if you install it).
- It does not patch or replace Explorer, does not inject anything into other programs and does not change Windows' system colors.

**What goes on the internet**, two things only:

- **The check for a new version.** A little after Bevel95 starts, and then once a day, it asks github.com which release is the latest. It sends nothing about you or your PC, and nothing is downloaded or installed by itself. As with any connection, GitHub sees your internet address. Without internet nothing shows. With the check switched off, no request is made at all.
- **Internet Explorer**, only when you open it. Its pages are shown by Windows' own web engine (WebView2, the engine of Microsoft Edge), which also talks to Microsoft by itself and sends the addresses you visit to Microsoft's SmartScreen to check them for known dangers.

**If your Windows taskbar is ever missing** after Bevel95 has ended:

1. Open **Settings > Personalization > Taskbar > Taskbar behaviors** and untick **Automatically hide the taskbar**. (A taskbar set to hide itself only slides up when the pointer touches the bottom of the screen.)
2. If it still does not show, open Task Manager (**Ctrl+Shift+Esc**), right-click **Windows Explorer** and choose **Restart**.
3. You can also press **Win+R** and run `%LOCALAPPDATA%\Bevel95\bevel95.exe --restore` (for a portable copy, its own `bevel95.exe` with `--restore`).

# Roadmap

Bevel95 is young and incomplete. Many more details and apps are planned. XP and 7 are currently the most new and incomplete.

# Development

### Building from source

To build Bevel95 yourself from source, you'll need Windows, [Rust](https://www.rust-lang.org/tools/install) (stable, with the MSVC
toolchain), and Git.

```
cargo test --workspace
cargo build --workspace --release
cargo run --release -p bevel-core --example artfile -- target\release\bevel95.dat target\release\bevel95.exe
```

The programs are in the build folder's `release` folder: `bevel95.exe` and the eleven other
programs (`bevel-help.exe`, `folders.exe`, `minefield.exe`, `solitaire.exe`, `hearts.exe`, `calculator.exe`,
`explorer-web.exe`, `paint.exe`, `notepad.exe`, `mail.exe`, `progman.exe`), with the shared art file
`bevel95.dat` that the last command makes beside them (the programs do not start without it).

For everyday use, `tools\install.ps1` builds and installs them into `%LOCALAPPDATA%\Bevel95` with
the two desktop shortcuts. `tools\release.ps1` builds the files of a release: the installer
`Bevel95-<version>.exe` (made with [Inno Setup](https://jrsoftware.org/isinfo.php) 6, which must be installed), which holds all twelve programs and the art file, and the portable zip.

## Contributing

Contributions are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) first.

# Supporting Bevel95

Bevel95 is free and will stay free. If you have enjoyed it and would like to support its development, there is a [Patreon page](https://patreon.com/madkmedia).

# License

Bevel95's own code and upscaled interface components are released under GPL-3.0-or-later ([LICENSE](LICENSE)). The Windows artwork (its pictures, sounds and the letters of its screen fonts) belongs to Microsoft and is not covered by it.

# See also

Other projects that keep the classic Windows look alive:

- [RetroBar](https://github.com/dremin/RetroBar): a classic taskbar in the Windows 95 to Vista styles
- [Open-Shell](https://github.com/Open-Shell/Open-Shell-Menu): the classic Start menu
- [ExplorerPatcher](https://github.com/valinet/ExplorerPatcher): the Windows 10 taskbar and more on Windows 11
- [Cairo Desktop](https://github.com/cairoshell/cairoshell): a desktop environment for Windows
- [windows95](https://github.com/felixrieseberg/windows95): Windows 95 itself, running in an app
- [98.css](https://github.com/jdan/98.css): the Windows 98 look for web pages
- [ReactOS](https://github.com/reactos/reactos): a free Windows-compatible operating system

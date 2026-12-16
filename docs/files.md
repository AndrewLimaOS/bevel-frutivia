# Files Bevel95 uses

All in `%LOCALAPPDATA%\Bevel95` (a portable copy keeps them next to its `bevel95.exe`, except
`windows-taskbar-state.txt` and `windows-taskbar-seen.txt`, which belong to your Windows and not to
one copy). Remove
(Windows' list of installed apps, or `bevel95.exe --setup`; installed copy only; a portable copy is never touched by it) deletes every one of them,
and asks first about two folders, each kept unless you answer Yes: `Web data` (the web browser's
data: sites you are signed in to) and `Mail` (Outlook Express's play mailbox). It also takes away
the two desktop shortcuts it made ("Bevel95" and "Exit Bevel95 - Return to Windows 11", or 10;
"Restore Windows taskbar" in earlier versions), the Start with
Windows entry and its line in Windows' list of installed apps. Before anything is deleted, Remove
puts Windows' own taskbar setting back from `windows-taskbar-state.txt`; if it cannot, it says how
to do that by hand and keeps that file (and the folder). Files you put there yourself stay, and
so does the folder then.

An installed copy is removed by the installer's own uninstaller (`unins000.exe`, below): it lets
Bevel95 ask its questions and remove the files above first, then deletes the programs. A silent
removal (`unins000.exe /VERYSILENT`) asks nothing, removes nothing while one of Bevel95's programs
is open, and keeps your settings, scores and the two folders (only the programs, the shortcuts,
the log and the taskbar files go). If `bevel95.exe` itself is missing (an antivirus may have
removed it), the uninstaller cannot ask Bevel95's questions: it says so and offers to remove only
the program files and the entry, keeping your settings and data (No is the default; running the
installer again repairs the copy instead). If a program file cannot be deleted (something holds
it), the uninstaller names it and keeps Bevel95's line in Windows' list of installed apps, marked
"not removed completely", so that Uninstall there can finish later.

Every copy installed or updated by a version after 0.1.13 has that uninstaller. A copy installed by 0.1.10
to 0.1.13 and never updated since removes itself the way that version did. Only a copy that has no
uninstaller at all (one whose files were copied into the folder by hand instead of by the
installer) removes everything but its own `bevel95.exe`, which cannot delete itself while it runs:
it says so and opens the folder for you to delete it.

- `bevel95.exe` and the `programs` folder: the programs.
- `restore-taskbar.exe`: a very small program beside `bevel95.exe` that only brings Windows' own
  taskbar back; the desktop shortcut "Exit Bevel95 - Return to Windows 11" starts it. It asks a
  running Bevel95 to close and lets `bevel95.exe --restore` do the rest; when `bevel95.exe` is
  missing (an antivirus may have removed it), it puts the taskbar's own setting back from
  `windows-taskbar-state.txt` itself. It needs no other file of Bevel95's, writes nothing, and shows
  a message only if the taskbar could not be brought back. (Shortcuts of earlier versions start
  `bevel95.exe --restore`; an update points them at it.)
- `bevel95.dat`: the pictures and letters all the programs share (Windows XP's and 7's, the
  larger letters, the wallpapers), kept once instead of inside each program. Every running
  program maps it read-only (Windows then keeps one copy in memory for all of them and reads only
  the parts that are drawn). The installer puts it in place as it is in the portable zip. It belongs to its version: a program that finds it missing or from
  another version says so and does not start; run the Bevel95 installer again to put it right.
  The desktop shortcut "Exit Bevel95 - Return to Windows 11" works without it.
- `unins000.exe` and `unins000.dat`: the uninstaller the installer (Inno Setup) makes, and its list
  of what it removes; Windows' list of installed apps runs it. It is Inno Setup's standard
  uninstaller, the same file every Inno Setup installer leaves; it deletes itself when it is done.
  A portable copy has none.
- `bevel95.old.<16 letters and digits>.dat`: only after an update that left a program as it was
  because it was open (the installer names it), or one that did not finish: the `bevel95.dat` that update replaced, renamed aside, so
  that program still starts in its old version once it is closed. The letters and digits are that
  file's fingerprint: a program whose `bevel95.dat` does not fit tries the old file with its own
  fingerprint before it says so; nothing else reads them. The next update that leaves no program
  behind takes them away, and so does Remove.
- `settings.txt`: the look, the size and every other setting (Bevel95 Settings and Taskbar
  Properties change it; it explains each line). It is first written when the welcome window of the
  first start is closed with OK (until then Bevel95 shows the welcome at every start); a new portable
  copy's has the line `welcome = show`, which that OK takes away. Edit it in Notepad if you like and save it as UTF-8. A
  file Bevel95 cannot read (UTF-16, say) is left exactly as it is: Bevel95 runs on its defaults
  until it can read it again, and saves no setting into it. Two lines are yours only, written by
  no window: `icon_style = modern` shows today's programs' icons as Windows draws them instead of
  in the old style (the default, `classic`; the 95, 98 and 2000 looks at True Color only); it
  takes effect at the next start. `xp_folders = windows` makes the XP style open Windows' own
  Explorer instead of Bevel95's XP folder windows (`own`, the default). The other keys, each
  explained in the file itself: `era` (the look) and `bar_style` (`classic`, `xp` or `7`),
  `scale`, `scale_xp` and `scale_7` (each style keeps its own size), `xp_drawn` and
  `seven_thick_lines` (how XP and 7 are drawn above size 1), `folder_tabs` and
  `folder_tabs_close` (Bevel95's tabs in folder windows), `windows_display_settings` (the
  desktop's Properties opens Windows' own settings).
- `programs.txt` and `programs.old.txt`: the programs you ticked for the Start menu, and a
  safety copy of that list.
- `desktop.txt` and `folders.txt`: where the classic desktop's icons lie (the Windows XP
  desktop's on its own lines, beginning with "xp "), and each folder window's place, size and
  view, and where the icons you moved in a folder lie.
- `background.txt`: the wallpaper and pattern chosen for each look in Display Properties.
- `undo.txt`, `task-order.txt`, `run-history.txt`, `quick-search.txt`: the folder windows' list
  of recent file operations, the order of the task buttons, the commands typed into Run, the
  width of Quick Search's Name column.
- `seven-order.txt`: the order you dragged the Windows 7 taskbar's buttons into (each named by its
  shortcut or program file).
- `often.txt`: the programs you start most often, for the Start menu of the Windows XP and
  Windows 7 styles (names and shortcuts only; counted only while one of those styles is in use).
- `notification-icons.txt`: which other programs' notification icons you chose to show or hide
  (each icon by its program's file and the icon's own number or GUID, with the program's name);
  an icon left to the look's own rule has no line. Never written to the log.
- `style-failed.txt`: written only if the Windows XP or Windows 7 style stopped with an error; the
  next start then shows the classic look until you choose a look again, and the file goes.
- `quick-launch.txt`: the built-in Quick Launch icons you took off the band (your own shortcuts
  stay in Windows' own Quick Launch folder), and the band's width once you have dragged it.
- `minefield.txt`, `solitaire.txt`, `hearts.txt`, `calculator.txt`: the games' and the Calculator's options
  and scores.
- `progman.txt`: Program Manager's window, its three options and where its groups are (the Windows
  3.1 look), written when it closes while Options > Save Settings on Exit is ticked.
- `paint.txt`: where Paint's window was, how big, and whether maximized; the size of the last
  picture (a new picture takes it); which of the tool box, color box and status bar show; the
  four recent pictures (their full paths) and the folder the last one was opened from or saved in.
- `notepad.txt`: where Notepad's window was, how big, and whether maximized; Word Wrap on or off;
  the folder a file was last opened from or saved in (its full path). Never the text or a file's name.
- `mail.txt`: where Outlook Express's window was, how big, and whether maximized; the folder list's width,
  the message list's height and whether the status bar shows. Never a message.
- `Mail\`: Outlook Express's play mailbox: one folder for each of its folders (Inbox, Outbox, Sent
  Items, Deleted Items, Drafts) and one plain text file for each message (`<n>.mail`). Nothing in it is
  sent or fetched: real mail is not connected.
- `explorer-web.txt`: where the Internet Explorer window was and how big, and its View menu's
  Status Bar and Classic Scroll Bars.
- `favorites.txt`: Internet Explorer's favorites (the Favorites menu, and the Links band's
  pages in its `Links` folder), one a line. Delete it (with the browser closed) to get the
  favorites a first run starts with; an empty file means none.
- `history.txt`: the pages Internet Explorer visited, newest first, one a line with when and
  how often. It stays in this folder and is not sent anywhere. Delete it (with the browser
  closed) to forget the history.
- `update-check.txt`: the newer version the check for a new version found, so that the menu
  can say so at the next start (forgotten once you run that version, or when the check is off).
- `desktop-shortcuts.txt`: only in a portable copy's folder; the desktop shortcuts that copy
  made for itself, so that it changes or removes only its own and never yours.
- `Web data\`: what Windows' web engine keeps of the sites you visit with Internet Explorer: the
  history of pages and downloads, cookies (you stay signed in to sites), cache, the sites' own
  stored data, site permissions, and crash reports (kept here, not sent). Bevel95's own
  history is `history.txt` above. Delete the folder (with the browser closed) to forget all
  of the engine's part.
- `bevel95.log` and `bevel95.old.log`: the log, the first thing to attach when you report a
  problem (it holds no window titles or file names, only what Bevel95 itself did).
- `windows-taskbar-state.txt`: exists only while Bevel95 runs; it remembers how Windows' taskbar
  was, so it can always be put back. It belongs to your Windows, not to one copy: every copy,
  portable ones too, keeps it in `%LOCALAPPDATA%\Bevel95` (since the release after 0.1.13; that
  folder is made for it if needed), so it is never lost with a portable folder. A portable copy of 0.1.13 or before
  kept it in its own folder; such a file is still read there, and goes once the taskbar is back.
- `windows-taskbar-seen.txt`: only in `%LOCALAPPDATA%\Bevel95`, one line, written once: the first
  time Bevel95 started and found Windows' taskbar already set to hide itself (with no record of
  Bevel95's), it kept that as your own setting and noted it here. A later start that finds it no
  longer set to hide itself deletes this file again. While it is there, Bevel95's log calls a
  taskbar that hides itself after an exit your own setting, not a fault. If your taskbar keeps hiding
  itself after you exit Bevel95, untick "Automatically hide the taskbar" in Settings >
  Personalization > Taskbar > Taskbar behaviors.
- `windows-taskbar-used.txt`: only in the folder of a portable copy of 0.1.13 or before (no longer
  written); it notes that the copy had put Windows' taskbar back from the installed copy's record
  once, so that old record is not used again by that copy.

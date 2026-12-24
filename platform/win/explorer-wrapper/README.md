# wrp64.dll -- wrapper beside the real Vista/7 Explorer

The real explorer.exe extracted locally from the person's own ISO
(Vista Ultimate SP2 x64 / 7 Ultimate SP1 x64) runs from
`<era>/explorer-real/` with its SHLWAPI/OLE32/EXPLORERFRAME
(Vista: BROWSEUI) and, when its imported names fit, DUI70 imports
renamed to this DLL by `tools/dev/extract-era-assets.py`. Bevel
keeps its own bar and Start menu and asks this Explorer only for a
folder window (`/separate,/root,...`). No system file and no
registry value is changed, and no Microsoft binary or asset is in
this folder or the package.

## Build

From this folder, with mingw-w64:

```
x86_64-w64-mingw32-gcc -O2 -Wall -Wextra -shared -o wrp64.dll \
    wrp64.c wrp64_ordinals.c wrp64.def -luser32 -lgdi32
x86_64-w64-mingw32-objdump -p wrp64.dll   # check the exports
```

Expected exports: 78 explicit ordinals, 87 named exports, 82 of
them forwarders to the system DLLs; `CoCreateInstance`,
`CoRegisterClassObject`, `CoRevokeClassObject`, `SHOpenRegStream2W`
and `InitProcessPriv` are our own code, as are ordinals 110/111
(WinListInit/Uninit), 118 (UEMRegisterNotify, void no-op), 135
(GetInfoTip, E_NOTIMPL), 171 (SHIsSameObject, BOOL implemented --
E_NOTIMPL would read as TRUE), 176 (IUnknown_QueryService), 559
(SHGetSignature) and 571 (SHInvokeCommandWithFlagsAndSite).

The built `wrp64.dll` ships beside the bar's executable; at launch
the bar copies it beside the extracted `explorer.exe`
(`platform/win/src/real_explorer.rs`).

## What it does

Behaviour ported from studying explorer7
(world-windows-federation/explorer7, GPL-3.0) read-only; no code
copied, GUIDs and byte patterns credited in `wrp64.c`:

- logs to `wrp64.log` beside itself: attach, host version/build,
  era, command line, every hook installed or failed, unresolved
  ordinals by name, failed CoCreateInstance CLSID/IID pairs;
- neutralises shunimpl.dll's DllMain by pattern (retried until
  the module appears) and adds the global atom
  `FailObsoleteShellAPIs` shunimpl requires in order to load at
  all -- the bar adds it before the spawn too, since it must
  stand before any static DllMain in the child runs (host build
  26300 died 0xC0000142 after attach, 2026-12-24, with the patch
  landed); attach also logs every mapped module and registers
  LdrRegisterDllNotification, naming each later DLL load;
- CoCreateInstance fixes: RegTreeOptions old IID -> new IID
  behind a forwarding wrapper, UserAssist 7 -> 10 IID, AuthUI
  logon sound 7 -> 10 IID, PersonalStartMenu IShellItemFilter
  supplied locally (include-all);
- DUI70 `InitProcessPriv` called with the host's five arguments
  (Vista/7 pass four);
- era version answers in explorer.exe's own IAT
  (Vista 6.0.6002 SP2, 7 6.1.7601 SP1; `WRP64_ERA` set by the
  bar, `WRP64_VERSION_SPOOF=0` disables);
- local `theme/aero.msstyles` loaded through uxtheme's
  inactive-theme loader and served through OpenThemeData/Ex/ForDpi:
  IAT entries (normal and delay-import) of the folder-window
  modules, plus a process-wide inline hook with our own minimal
  x64 trampoline (no MinHook; bails to the IAT hooks on any doubt,
  `WRP64_INLINE_THEME=0` disables), host theme as per-class
  fallback; no HKCU theme value touched;
- pattern patches: uxtheme GetClassIdForShellTarget (msstyles
  load), CanApplyOwnerDrawToMenu in shell32/explorerframe
  (immersive context menus), SHIsFileExplorerInTabletMode and
  appresolver StartDocked_IsPinnedToStart on Windows 11;
- explorer.exe IAT: SHCoCreateInstance (ShellURL old IID -> new
  IID wrapper), ILIsEqual via desktop-folder CompareIDs, shell32
  @902 IsSearchEnabled -> TRUE, SetErrorMode setting the
  Microsoft.Windows.Explorer AUMID, SHCreateDesktop/
  SHDesktopMessageLoop log-only (a shell-mode attempt names
  itself in the log);
- shell32 IAT: SystemParametersInfoW answering
  SPI_GETSCREENREADER=TRUE, ResolveDelayLoadedAPI routing
  shell32's delay-loaded CoCreateInstance through our fixes and
  SHGetValueW through the pin-to-start verb filter;
- CoCreateInstance also: Auto/CustomDestList old IIDs -> 10 IIDs
  behind forwarding wrappers, IShellTaskScheduler wrapped for the
  Settings7 -> Settings8 QI remap, ShellURL retry;
- CoRegisterClassObject/CoRevokeClassObject and SHOpenRegStream2W
  log and forward (TrayNotify registration = shell-mode attempt);
- an unhandled-exception filter logs code/address/module and
  chains the previous filter;
- BROWSEUI ordinals resolve lazily from ensure_hooks, never by
  LoadLibrary inside DllMain (loader lock).

Deliberately not ported from explorer7 (shell/Start/tray/logoff
only, Bevel keeps its own bar and Start menu): immersive/UWP
stack and CreateWindowInBand hooks, TrayNotify/SysTray wrappers,
AppResolver/StartMenuResolver, PinnedList, AuthUI shutdown
choices, TrayClock, ProgramsFolder merged shell folder,
CreateShellFolder/EnsureWindowColorization registry writes,
taskbar/thumbnail/orb/flyout/Alt-Tab/TaskView/Win+X hooks.
explorer7's SHOpenRegStream2WNEW body is in a UTF-16 source file
we could not read as plain text, so ours logs its arguments
instead of guessing a redirect.

## Reading a failure

The bar's watcher logs the exit code in hex with its NTSTATUS
meaning (0 = delegated to the running host shell, 0xC0000135 DLL
not found, 0xC0000139 entry point not found, 0xC0000142 DLL init
failed), the tail of `wrp64.log` from that launch, and a named
probable cause, then opens the recreated folder window. A pack
extracted before the DUI70 rename must be re-extracted from the
ISO; the launch log says so. Full context and named limits:
`docs/windows-parity.md`, "Real Explorer from the person's ISO".

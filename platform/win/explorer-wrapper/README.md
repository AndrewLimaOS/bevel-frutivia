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

Expected exports: 78 explicit ordinals, 87 named exports, 85 of
them forwarders to the system DLLs; `CoCreateInstance` and
`InitProcessPriv` are our own code, as are ordinals 110/111
(WinListInit/Uninit), 176 (IUnknown_QueryService), 559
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
  the module appears);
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
  inactive-theme loader and served to the folder-window modules'
  OpenThemeData/Ex/ForDpi IAT entries, host theme as per-class
  fallback; no HKCU theme value touched.

## Reading a failure

The bar's watcher logs the exit code in hex with its NTSTATUS
meaning (0 = delegated to the running host shell, 0xC0000135 DLL
not found, 0xC0000139 entry point not found, 0xC0000142 DLL init
failed), the tail of `wrp64.log` from that launch, and a named
probable cause, then opens the recreated folder window. A pack
extracted before the DUI70 rename must be re-extracted from the
ISO; the launch log says so. Full context and named limits:
`docs/windows-parity.md`, "Real Explorer from the person's ISO".

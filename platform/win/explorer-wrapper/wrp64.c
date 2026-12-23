/* wrp64.dll -- the Bevel Frutivia wrapper beside the real Explorer.
 *
 * Athrio's decision (2026-12-22): no recreated Explorer for Vista/7;
 * the real explorer.exe extracted locally from the person's own ISO
 * (Vista Ultimate SP2 x64 / 7 Ultimate SP1 x64, the tested editions)
 * runs from the pack folder, the way explorer7
 * (world-windows-federation/explorer7, GPL-3.0, studied read-only)
 * runs Windows 7's explorer on modern Windows: the local copy's
 * SHLWAPI/OLE32/EXPLORERFRAME (Vista: BROWSEUI) imports are renamed
 * to wrp64.dll by the extractor, and this DLL stands beside it.
 *
 * This first wrapper is forwarding-only, written here, no explorer7
 * code copied: every export in wrp64.def forwards to the real system
 * DLL of the same name, so the real Explorer loads with its own
 * mui/theme files beside it and no system file is changed. The
 * compatibility hooks explorer7 carries (shell class fixes, theme
 * manager, tray/start fixes for running as the whole shell) are not
 * in here yet; Bevel Frutivia keeps its own bar and Start menu and
 * asks the real Explorer only for folder windows. What only the
 * owner's Windows can prove is named in docs/windows-parity.md.
 */
#include <windows.h>

void wrp64_resolve_ordinals(void);

BOOL WINAPI DllMain(HINSTANCE instance, DWORD reason, LPVOID reserved)
{
    (void)instance;
    (void)reserved;
    if (reason == DLL_PROCESS_ATTACH) wrp64_resolve_ordinals();
    return TRUE;
}

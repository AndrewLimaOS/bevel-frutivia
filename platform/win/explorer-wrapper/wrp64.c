/* wrp64.dll -- the Bevel Frutivia wrapper beside the real Explorer.
 *
 * Athrio's decision (2026-12-22): no recreated Explorer for Vista/7;
 * the real explorer.exe extracted locally from the person's own ISO
 * (Vista Ultimate SP2 x64 / 7 Ultimate SP1 x64, the tested editions)
 * runs from the pack folder, the way explorer7
 * (world-windows-federation/explorer7, GPL-3.0) runs Windows 7's
 * explorer on modern Windows: the local copy's SHLWAPI/OLE32/
 * EXPLORERFRAME (Vista: BROWSEUI) and DUI70 imports are renamed to
 * wrp64.dll by the extractor, and this DLL stands beside it. No
 * system file and no registry value is changed; Bevel keeps its own
 * bar and Start menu and asks the real Explorer only for a folder
 * window (/separate,/root,...).
 *
 * The 2026-12-23 real test fell back to the recreated window in both
 * eras with a forwarding-only wrapper, so this file now carries the
 * compatibility behaviour a folder window needs, written here in C
 * after studying explorer7 read-only (behaviour ported, no code
 * copied; GUIDs and byte patterns are the facts explorer7 documents,
 * credited here under the same GPL-3.0 family):
 *
 *  - a log beside the DLL (wrp64.log): attach, host version, era,
 *    every hook installed or failed, every failed CoCreateInstance.
 *    The bar's watcher reads its tail and names the likely cause.
 *  - PatchShunimpl: shunimpl.dll's DllMain is neutralised by pattern
 *    (explorer7: "basically this allows explorer to actually work on
 *    builds >9200"). Retried lazily until the module is present.
 *  - CoCreateInstance is our export, not a forward: RegTreeOptions
 *    old IID -> new IID with a forwarding wrapper (StartPanel ->
 *    StartPanel7 in InitTree), UserAssist 7 -> 10 IID, AuthUI logon
 *    sound 7 -> 10 IID, PersonalStartMenu IShellItemFilter supplied
 *    locally (include-all; explorer7's exclusion list is Start-menu
 *    only and Bevel never asks this Explorer for a Start menu).
 *  - Ordinals whose signature/semantics changed after 7 are ours,
 *    not forwards: EXPLORERFRAME 110/111 (WinListInit/Uninit),
 *    SHLWAPI 176 (IUnknown_QueryService, ICommDlgBrowser refused),
 *    559 (SHGetSignature -> E_NOTIMPL), 571
 *    (SHInvokeCommandWithFlagsAndSite, extra argument appended).
 *  - DUI70 InitProcessPriv is ours: the Vista/7 call has four
 *    arguments, the host DUI70 expects five; calling the host one
 *    directly (the old pack did not rename DUI70) hands it garbage.
 *    UnInitProcessPriv/InitThread/UnInitThread forward to DUI70.
 *  - Version answers: explorer.exe's own IAT entries for
 *    GetVersion/GetVersionExA/W and RtlGetVersion report the era
 *    (Vista 6.0.6002 SP2, 7 6.1.7601 SP1), detected from
 *    WRP64_ERA (set by the bar) or the pack path (\vista\, \win7\).
 *    WRP64_VERSION_SPOOF=0 disables it for diagnosis. Other modules
 *    still see the host version -- named limit, and explorer7 does
 *    not spoof at all, so this is the first knob to flip if the
 *    folder window misbehaves in a new way.
 *  - Theme: theme\aero.msstyles beside the DLL is loaded through
 *    uxtheme's own loader (ordinals 7/92/16, the explorer7 inactive
 *    -theme mechanism) after the animation-map pattern patch that
 *    lets Vista/7 msstyles load on modern uxtheme, and
 *    OpenThemeData/Ex/ForDpi IAT entries of the modules a folder
 *    window uses are pointed at it, falling back to the host theme
 *    per class. No HKCU theme value is touched. explorer7 inline
 *    -hooks uxtheme process-wide with MinHook; we patch IATs of a
 *    named module list and retry as modules load, so a module
 *    outside the list keeps the host theme -- named limit. The DWM
 *    window frame itself is the host's either way.
 *
 * 2026-12-23, second pass after the real test still fell back in
 * both eras: function-by-function comparison against explorer7
 * (dllmain.cpp, MinhookImports.h, PatternImports.cpp,
 * AddressImports.h, shell32_wrappers.cpp, forwards.h) added the
 * folder-window-relevant hooks we were missing, all written here
 * in C, behaviour/GUIDs/patterns credited to explorer7 (GPL-3.0):
 *
 *  - uxtheme OpenThemeData/Ex/ForDpi are now also inline-hooked
 *    process-wide (our own minimal x64 trampoline, no MinHook:
 *    length decoder for common prologues, near stub, other threads
 *    suspended while patching, bail to the IAT hooks on any doubt;
 *    WRP64_INLINE_THEME=0 disables). explorer7 gates the local
 *    theme to the tray thread so its file windows keep the host
 *    theme; we have no tray and the folder window is the point, so
 *    no gate. IAT patching also covers delay-import tables now.
 *  - Pattern patches: uxtheme GetClassIdForShellTarget (msstyles
 *    load), CanApplyOwnerDrawToMenu in shell32/explorerframe
 *    (immersive context-menu leftovers), SHIsFileExplorerInTablet
 *    Mode in explorerframe on 11 (search box), StartDocked_Is
 *    PinnedToStart in appresolver on 11 (context-menu freeze).
 *  - explorer.exe IAT: SHCoCreateInstance (ShellURL old IID ->
 *    new IID behind a forwarding wrapper; address-bar/search
 *    parsing), ILIsEqual (desktop-folder CompareIDs), shell32
 *    @902 IsSearchEnabled -> TRUE (search box), SetErrorMode
 *    (sets the Microsoft.Windows.Explorer AUMID first), and
 *    SHCreateDesktop/SHDesktopMessageLoop (@200/@201) wrapped
 *    log-only: if this Explorer tries to become the shell, the
 *    log says so -- that is a named probable cause of a fall.
 *  - shell32 IAT: SystemParametersInfoW answering SPI_GETSCREEN
 *    READER=TRUE (immersive menus off), and ResolveDelayLoadedAPI
 *    so shell32's delay-loaded CoCreateInstance routes through
 *    our CoCreateInstance fixes and its delay-loaded SHGetValueW
 *    drops the pin-to-start verb, as explorer7 does.
 *  - CoCreateInstance: AutoDestinationList and CustomDestList
 *    old IIDs -> 10 IIDs behind forwarding wrappers (GetList
 *    gains an argument), IShellTaskScheduler wrapped so its
 *    Settings7 QI answers with Settings8 remapped, ShellURL
 *    retry as above. Start/tray/logoff-only classes (AppResolver,
 *    PinnedList, AuthUI shutdown, TrayClock, SysTray factory,
 *    immersive/UWP stack) are deliberately not ported: Bevel
 *    keeps its own bar and Start menu.
 *  - CoRegisterClassObject/CoRevokeClassObject and SHOpenReg
 *    Stream2W are our exports now (log + forward; TrayNotify
 *    registration is logged loudly as a shell-mode attempt).
 *    explorer7's SHOpenRegStream2WNEW body lives in a UTF-16
 *    source file we could not read as plain text, so we log its
 *    arguments instead of guessing its redirect.
 *  - An unhandled-exception filter logs code/address/module and
 *    chains the previous filter, so a crash names its module.
 *
 * 2026-12-24, from Athrio's DIAGNOSTICO on host build 26300: the
 * wrapper attached, shunimpl's pattern patch landed, and the
 * process still died 250 ms in with 0xC0000142
 * (STATUS_DLL_INIT_FAILED) before its first CoCreateInstance, no
 * FATAL EXCEPTION line. A DllMain returned FALSE after ours. The
 * known one is shunimpl.dll itself: it refuses to load unless the
 * global atom "FailObsoleteShellAPIs" exists (the atom XP
 * compatibility mode adds; without it its DllMain fails the whole
 * process, with it the retired functions merely return errors).
 * The pattern patch only helps if it lands before shunimpl's
 * DllMain runs and the pattern still matches that function on the
 * host build -- neither is guaranteed on 26300. So the atom is
 * added by the bar before the spawn (real_explorer.rs, kept for
 * the session) and again here at attach for any later load; the
 * patch stays as the second line. The attach log now also lists
 * every module already mapped (PEB loader list, no LoadLibrary
 * under the loader lock) and registers LdrRegisterDllNotification
 * so each later load/unload is named -- if it falls again, the
 * last dll-load line plus the mapped list name the frontier.
 * Ordinals BROWSEUI @118/@135 and SHLWAPI @171, unresolved on
 * that host, are implemented below with their real signatures:
 * UEMRegisterNotify is void, GetInfoTip returns HRESULT, and
 * SHIsSameObject returns BOOL -- E_NOTIMPL there was a non-zero
 * "TRUE" waiting to poison a caller. (The win7 explorer.exe
 * imports none of the three; Vista's imports the BROWSEUI pair.
 * BROWSEUI "unresolved" at attach also just meant not loaded yet:
 * we no longer LoadLibrary anything inside DllMain.)
 *  - Ordinals: BROWSEUI is no longer LoadLibrary'd inside DllMain
 *    (loader lock); unresolved ordinals re-resolve from
 *    ensure_hooks, outside the lock. See wrp64_ordinals.c.
 *
 * Build (mingw-w64, from this folder):
 *   x86_64-w64-mingw32-gcc -O2 -Wall -Wextra -shared -o wrp64.dll \
 *       wrp64.c wrp64_ordinals.c wrp64.def -luser32 -lgdi32
 * Check exports with: x86_64-w64-mingw32-objdump -p wrp64.dll
 */
#include <windows.h>
#include <tlhelp32.h>
#include <stdarg.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>

/* ------------------------------------------------------------------ */
/* Log beside the DLL                                                  */
/* ------------------------------------------------------------------ */

static HINSTANCE g_self;
static CRITICAL_SECTION g_log_lock;
static int g_log_lock_ready;
static WCHAR g_log_path[MAX_PATH];
/* Second, findable log: the bar passes WRP64_LOG pointing into its
 * data folder (beside bevel95.exe in a portable run, %LOCALAPPDATA%\
 * Bevel95 installed) as wrp64-<era>.log, creates that file before the
 * spawn and shows its full path in the fallback warning. Athrio
 * could not find the pack-folder log on 2026-12-23; every line now
 * goes to both places and is flushed to disk at once. */
static WCHAR g_log_path2[MAX_PATH];
static WCHAR g_dir[MAX_PATH]; /* folder holding wrp64.dll / explorer.exe */

static void log_write_one(const WCHAR *path, const char *line, int n)
{
    HANDLE h;
    DWORD written;
    if (!path[0])
        return;
    h = CreateFileW(path, FILE_APPEND_DATA,
                    FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                    NULL, OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (h == INVALID_HANDLE_VALUE)
        return;
    {
        LARGE_INTEGER size;
        /* Keep the log bounded: past 1 MiB it starts over, named. */
        if (GetFileSizeEx(h, &size) && size.QuadPart > 1024 * 1024) {
            CloseHandle(h);
            h = CreateFileW(path, GENERIC_WRITE,
                            FILE_SHARE_READ | FILE_SHARE_WRITE |
                                FILE_SHARE_DELETE,
                            NULL, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL,
                            NULL);
            if (h != INVALID_HANDLE_VALUE) {
                const char *note = "wrp64.log rotated at 1 MiB\r\n";
                WriteFile(h, note, (DWORD)strlen(note), &written, NULL);
            }
        }
    }
    if (h != INVALID_HANDLE_VALUE) {
        WriteFile(h, line, (DWORD)n, &written, NULL);
        /* Flush every line: if the process dies on the next call,
         * this line is already on disk -- it is the frontier. */
        FlushFileBuffers(h);
        CloseHandle(h);
    }
}

static void log_line(const char *fmt, ...)
{
    char body[1024];
    char line[1200];
    va_list ap;
    SYSTEMTIME st;
    int n;

    va_start(ap, fmt);
    vsnprintf(body, sizeof(body), fmt, ap);
    va_end(ap);
    GetLocalTime(&st);
    n = snprintf(line, sizeof(line),
                 "%04d-%02d-%02d %02d:%02d:%02d.%03d pid=%lu tid=%lu %s\r\n",
                 st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute,
                 st.wSecond, st.wMilliseconds,
                 (unsigned long)GetCurrentProcessId(),
                 (unsigned long)GetCurrentThreadId(), body);
    if (n < 0)
        return;
    if (n >= (int)sizeof(line))
        n = (int)sizeof(line) - 1;

    if (g_log_lock_ready)
        EnterCriticalSection(&g_log_lock);
    log_write_one(g_log_path, line, n);
    if (wcscmp(g_log_path, g_log_path2) != 0)
        log_write_one(g_log_path2, line, n);
    if (g_log_lock_ready)
        LeaveCriticalSection(&g_log_lock);
    OutputDebugStringA(line);
}

/* Called by wrp64_ordinals.c for every ordinal it cannot resolve,
 * and again if Explorer actually calls one of those. */
void wrp64_log_unresolved(const char *dll, int ordinal)
{
    log_line("ordinal UNRESOLVED: %s @%d has no target on this host; "
             "calls to it return E_NOTIMPL instead of jumping to NULL",
             dll, ordinal);
}

void wrp64_log_reresolved(const char *dll, int ordinal)
{
    log_line("ordinal RESOLVED late: %s @%d now points at the host "
             "function (was E_NOTIMPL until ensure_hooks)",
             dll, ordinal);
}

void wrp64_log_unresolved_called(int ordinal)
{
    log_line("ordinal CALLED but unresolved: @%d answered E_NOTIMPL",
             ordinal);
}

/* ------------------------------------------------------------------ */
/* Era and host version                                                */
/* ------------------------------------------------------------------ */

enum { ERA_UNKNOWN = 0, ERA_VISTA = 60, ERA_SEVEN = 61 };
static int g_era = ERA_UNKNOWN;
static DWORD g_host_major, g_host_minor, g_host_build;

typedef LONG(WINAPI *RtlGetVersionFn)(OSVERSIONINFOEXW *);
static RtlGetVersionFn g_real_rtl_get_version;

static int contains_ci(const WCHAR *hay, const WCHAR *needle)
{
    size_t hn = wcslen(hay), nn = wcslen(needle), i, j;
    if (nn > hn)
        return 0;
    for (i = 0; i + nn <= hn; i++) {
        for (j = 0; j < nn; j++) {
            WCHAR a = hay[i + j], b = needle[j];
            if (a >= L'A' && a <= L'Z') a = (WCHAR)(a - L'A' + L'a');
            if (b >= L'A' && b <= L'Z') b = (WCHAR)(b - L'A' + L'a');
            if (a != b)
                break;
        }
        if (j == nn)
            return 1;
    }
    return 0;
}

static void detect_era(void)
{
    WCHAR env[32];
    WCHAR exe[MAX_PATH];
    DWORD n = GetEnvironmentVariableW(L"WRP64_ERA", env, 32);
    if (n > 0 && n < 32) {
        if (contains_ci(env, L"vista"))
            g_era = ERA_VISTA;
        else if (contains_ci(env, L"win7") || contains_ci(env, L"seven") ||
                 wcscmp(env, L"7") == 0)
            g_era = ERA_SEVEN;
    }
    if (g_era == ERA_UNKNOWN &&
        GetModuleFileNameW(NULL, exe, MAX_PATH) > 0) {
        if (contains_ci(exe, L"\\vista\\") || contains_ci(exe, L"/vista/"))
            g_era = ERA_VISTA;
        else if (contains_ci(exe, L"\\win7\\") || contains_ci(exe, L"/win7/"))
            g_era = ERA_SEVEN;
    }
}

static const char *era_name(void)
{
    return g_era == ERA_VISTA ? "vista (6.0)"
           : g_era == ERA_SEVEN ? "win7 (6.1)"
                                : "unknown";
}

/* ------------------------------------------------------------------ */
/* Pattern scan and code patch                                         */
/* ------------------------------------------------------------------ */

/* Pattern like "48 83 EC ?? 83 FA 01". Scans executable sections. */
static unsigned char *find_pattern(HMODULE module, const char *pattern)
{
    unsigned char bytes[64], mask[64];
    int count = 0;
    const char *p = pattern;
    IMAGE_DOS_HEADER *dos;
    IMAGE_NT_HEADERS *nt;
    IMAGE_SECTION_HEADER *sec;
    int i;

    while (*p && count < 64) {
        while (*p == ' ')
            p++;
        if (!*p)
            break;
        if (p[0] == '?' && p[1] == '?') {
            bytes[count] = 0;
            mask[count] = 0;
            p += 2;
        } else {
            char tmp[3] = { p[0], p[1], 0 };
            bytes[count] = (unsigned char)strtoul(tmp, NULL, 16);
            mask[count] = 0xFF;
            p += 2;
        }
        count++;
    }
    if (!module || count == 0)
        return NULL;
    dos = (IMAGE_DOS_HEADER *)module;
    if (dos->e_magic != IMAGE_DOS_SIGNATURE)
        return NULL;
    nt = (IMAGE_NT_HEADERS *)((unsigned char *)module + dos->e_lfanew);
    if (nt->Signature != IMAGE_NT_SIGNATURE)
        return NULL;
    sec = IMAGE_FIRST_SECTION(nt);
    for (i = 0; i < nt->FileHeader.NumberOfSections; i++, sec++) {
        unsigned char *start, *end, *at;
        if (!(sec->Characteristics & IMAGE_SCN_MEM_EXECUTE))
            continue;
        start = (unsigned char *)module + sec->VirtualAddress;
        end = start + sec->Misc.VirtualSize;
        if (end - start < count)
            continue;
        for (at = start; at + count <= end; at++) {
            int j, ok = 1;
            for (j = 0; j < count; j++) {
                if ((at[j] & mask[j]) != bytes[j]) {
                    ok = 0;
                    break;
                }
            }
            if (ok)
                return at;
        }
    }
    return NULL;
}

static int patch_bytes(void *at, const unsigned char *bytes, size_t count)
{
    DWORD old;
    if (!VirtualProtect(at, count, PAGE_EXECUTE_READWRITE, &old))
        return 0;
    memcpy(at, bytes, count);
    VirtualProtect(at, count, old, &old);
    FlushInstructionCache(GetCurrentProcess(), at, count);
    return 1;
}


/* shunimpl.dll refuses to load unless this global atom exists
 * (see the header note, 2026-12-24). The bar adds it before the
 * spawn so it stands before any static DllMain runs; adding it
 * here too covers a shunimpl loaded later and launches that did
 * not come from the bar. Never deleted: one atom, session-wide,
 * and deleting it while a child still initialises would reopen
 * the failure. */
static void ensure_obsolete_atom(const char *where)
{
    static LONG done;
    ATOM atom = GlobalFindAtomW(L"FailObsoleteShellAPIs");
    if (!atom)
        atom = GlobalAddAtomW(L"FailObsoleteShellAPIs");
    if (InterlockedExchange(&done, 1) == 0)
        log_line("frontier: FailObsoleteShellAPIs atom %s at %s "
                 "(atom 0x%04x); shunimpl's DllMain refuses to load "
                 "without it",
                 atom ? "present" : "FAILED to add", where,
                 (unsigned)atom);
}

/* Every module already mapped when we attach, from the PEB loader
 * list: no LoadLibrary, no snapshot, nothing that takes the loader
 * lock we are already under. Names only, packed into few lines.
 * If the process then dies with 0xC0000142 and no dll-load line
 * follows, the DLL whose DllMain returned FALSE is one of these
 * that had not initialised yet -- the list is the frontier. */
static void log_mapped_modules(void)
{
    /* PEB (x64): Ldr at +0x18; PEB_LDR_DATA InLoadOrderModuleList
     * at +0x10; LDR_DATA_TABLE_ENTRY: InLoadOrderLinks +0x00,
     * DllBase +0x30, BaseDllName (UNICODE_STRING) +0x58. */
    unsigned char *peb;
    __asm__ volatile ("mov %%gs:0x60, %0" : "=r" (peb));
    unsigned char *ldr, *head, *entry;
    char line[1000];
    int used, count = 0;
    if (!peb)
        return;
    ldr = *(unsigned char **)(peb + 0x18);
    if (!ldr)
        return;
    head = ldr + 0x10;
    used = snprintf(line, sizeof(line),
                    "frontier: modules mapped at attach:");
    for (entry = *(unsigned char **)head; entry && entry != head;
         entry = *(unsigned char **)entry) {
        unsigned short bytes = *(unsigned short *)(entry + 0x58);
        const WCHAR *name = *(const WCHAR **)(entry + 0x60);
        char narrow[128];
        int i, chars = bytes / 2;
        if (!name || chars <= 0)
            continue;
        if (chars > 120)
            chars = 120;
        for (i = 0; i < chars; i++)
            narrow[i] = name[i] < 128 ? (char)name[i] : '?';
        narrow[chars] = '\0';
        if (used + chars + 2 >= (int)sizeof(line)) {
            log_line("%s", line);
            used = snprintf(line, sizeof(line),
                            "frontier: modules mapped (cont.):");
        }
        used += snprintf(line + used, sizeof(line) - used, " %s",
                         narrow);
        if (++count >= 200)
            break;
    }
    log_line("%s (%d modules)", line, count);
}

/* LdrRegisterDllNotification: name every DLL loaded or unloaded
 * after attach, so a later 0xC0000142 names its DLL instead of
 * leaving a silent frontier. The callback runs under the loader
 * lock; log_line's file IO is the same work DllMain already does,
 * and the log lock is never held across a load. */
typedef struct {
    ULONG size;
    ULONG flags;
    const void *full_name; /* UNICODE_STRING* */
    const void *base_name; /* UNICODE_STRING* */
    void *base;
    ULONG image_size;
} LdrDllNotificationData;

static void CALLBACK dll_notification(ULONG reason,
                                      const LdrDllNotificationData *data,
                                      void *context)
{
    char narrow[128];
    int i, chars;
    const unsigned short *name;
    (void)context;
    if (!data || !data->base_name)
        return;
    chars = *(const unsigned short *)data->base_name / 2;
    name = *(const unsigned short *const *)((const unsigned char *)
                                            data->base_name + 8);
    if (!name || chars <= 0)
        return;
    if (chars > 120)
        chars = 120;
    for (i = 0; i < chars; i++)
        narrow[i] = name[i] < 128 ? (char)name[i] : '?';
    narrow[chars] = '\0';
    log_line("frontier: dll-%s %s at %p",
             reason == 1 ? "load" : reason == 2 ? "unload" : "?",
             narrow, data->base);
}

static void install_dll_notification(void)
{
    typedef LONG(WINAPI * RegisterFn)(ULONG, void *, void *, void **);
    static LONG done;
    HMODULE ntdll;
    RegisterFn reg;
    void *cookie = NULL;
    LONG status;
    if (InterlockedExchange(&done, 1) != 0)
        return;
    ntdll = GetModuleHandleW(L"ntdll.dll");
    reg = ntdll ? (RegisterFn)(void *)GetProcAddress(
                      ntdll, "LdrRegisterDllNotification")
                : NULL;
    if (!reg) {
        log_line("frontier: LdrRegisterDllNotification absent; "
                 "later DLL loads will not be named");
        return;
    }
    status = reg(0, (void *)dll_notification, NULL, &cookie);
    log_line("frontier: dll-load notification %s (status 0x%08lx); "
             "each later load/unload is named in this log",
             status >= 0 ? "registered" : "FAILED",
             (unsigned long)status);
}

/* shunimpl: explorer7's PatchShunimpl, retried until it lands. */
static int g_shunimpl_state; /* 0 unknown, 1 patched, 2 pattern absent */
static void patch_shunimpl(void)
{
    HMODULE module;
    unsigned char *at;
    static const unsigned char ret_true[3] = { 0xB0, 0x01, 0xC3 };
    if (g_shunimpl_state != 0)
        return;
    module = GetModuleHandleW(L"shunimpl.dll");
    if (!module) {
        static LONG logged;
        if (InterlockedIncrement(&logged) == 1)
            log_line("hook shunimpl: not loaded yet, will retry");
        return;
    }
    at = find_pattern(module, "48 83 EC 28 83 FA 01");
    if (!at) {
        g_shunimpl_state = 2;
        log_line("hook shunimpl: FAILED, DllMain pattern not found in "
                 "shunimpl.dll (host build %lu); old Explorer may die "
                 "with 0xC0000142 when shunimpl initialises",
                 (unsigned long)g_host_build);
        return;
    }
    if (patch_bytes(at, ret_true, sizeof(ret_true))) {
        g_shunimpl_state = 1;
        log_line("hook shunimpl: installed (DllMain neutralised at %p; "
                 "FailObsoleteShellAPIs atom %s, so its DllMain is "
                 "allowed to load even if this patch landed late)",
                 (void *)at,
                 GlobalFindAtomW(L"FailObsoleteShellAPIs")
                     ? "present"
                     : "ABSENT");
    } else {
        g_shunimpl_state = 2;
        log_line("hook shunimpl: FAILED, VirtualProtect refused at %p",
                 (void *)at);
    }
}

/* uxtheme animation map: explorer7's RemoveLoadAnimationDataMap, so
 * Vista/7 msstyles load on modern uxtheme. */
static int g_amap_state;
static void patch_uxtheme_amap(HMODULE uxtheme)
{
    unsigned char *at, *target;
    static const unsigned char ret_zero[3] = { 0x31, 0xC0, 0xC3 };
    if (g_amap_state != 0 || !uxtheme)
        return;
    at = find_pattern(uxtheme,
                      "48 8B 53 20 48 8B ?? E8 ?? ?? ?? ?? 8B ?? 48 8B");
    if (!at) {
        g_amap_state = 2;
        log_line("hook uxtheme-amap: FAILED, LoadAnimationDataMap "
                 "pattern not found (host build %lu); the local "
                 "aero.msstyles may refuse to load",
                 (unsigned long)g_host_build);
        return;
    }
    at += 7; /* the E8 call */
    target = at + 5 + *(int *)(at + 1);
    if (patch_bytes(target, ret_zero, sizeof(ret_zero))) {
        g_amap_state = 1;
        log_line("hook uxtheme-amap: installed at %p", (void *)target);
    } else {
        g_amap_state = 2;
        log_line("hook uxtheme-amap: FAILED, VirtualProtect refused");
    }
}

/* ------------------------------------------------------------------ */
/* IAT patching                                                        */
/* ------------------------------------------------------------------ */

/* Delay-load descriptor (winnt.h shape, spelled out so mingw header
 * vintage does not matter). RVAs, not VAs, in modern images. */
typedef struct {
    DWORD attributes;
    DWORD name_rva;
    DWORD module_handle_rva;
    DWORD import_address_table_rva;
    DWORD import_name_table_rva;
    DWORD bound_import_address_table_rva;
    DWORD unload_information_table_rva;
    DWORD time_date_stamp;
} WrpDelayDescriptor;

static int write_iat_slot(IMAGE_THUNK_DATA *iat, void *replacement)
{
    DWORD old;
    if ((void *)iat->u1.Function == replacement)
        return 0;
    if (!VirtualProtect(&iat->u1.Function, sizeof(void *),
                        PAGE_READWRITE, &old))
        return 0;
    iat->u1.Function = (ULONG_PTR)replacement;
    VirtualProtect(&iat->u1.Function, sizeof(void *), old, &old);
    return 1;
}

static IMAGE_NT_HEADERS *nt_headers(HMODULE module)
{
    IMAGE_DOS_HEADER *dos;
    IMAGE_NT_HEADERS *nt;
    if (!module)
        return NULL;
    dos = (IMAGE_DOS_HEADER *)module;
    if (dos->e_magic != IMAGE_DOS_SIGNATURE)
        return NULL;
    nt = (IMAGE_NT_HEADERS *)((unsigned char *)module + dos->e_lfanew);
    if (nt->Signature != IMAGE_NT_SIGNATURE)
        return NULL;
    return nt;
}

/* Points every IAT slot of `module` importing `func` (from `dll`, or
 * any DLL when dll is NULL) at `replacement`, in both the normal
 * import table and the delay-import table. A delay slot we claim
 * never runs the delay-load helper for that function; our hook
 * calls the real function through a GetProcAddress pointer, so
 * nothing is lost. Returns slots patched. */
static int patch_iat(HMODULE module, const char *dll, const char *func,
                     void *replacement)
{
    IMAGE_NT_HEADERS *nt = nt_headers(module);
    IMAGE_IMPORT_DESCRIPTOR *desc;
    WrpDelayDescriptor *delay;
    DWORD rva;
    int patched = 0;

    if (!nt)
        return 0;
    rva = nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT]
              .VirtualAddress;
    if (rva) {
        desc = (IMAGE_IMPORT_DESCRIPTOR *)((unsigned char *)module + rva);
        for (; desc->Name; desc++) {
            const char *name = (const char *)module + desc->Name;
            IMAGE_THUNK_DATA *ilt, *iat;
            if (dll && _stricmp(name, dll) != 0)
                continue;
            if (!desc->OriginalFirstThunk)
                continue; /* no lookup table: names unreadable */
            ilt = (IMAGE_THUNK_DATA *)((unsigned char *)module +
                                       desc->OriginalFirstThunk);
            iat = (IMAGE_THUNK_DATA *)((unsigned char *)module +
                                       desc->FirstThunk);
            for (; ilt->u1.AddressOfData; ilt++, iat++) {
                IMAGE_IMPORT_BY_NAME *by_name;
                if (ilt->u1.Ordinal & IMAGE_ORDINAL_FLAG)
                    continue;
                by_name = (IMAGE_IMPORT_BY_NAME *)((unsigned char *)module +
                                                   ilt->u1.AddressOfData);
                if (strcmp((const char *)by_name->Name, func) != 0)
                    continue;
                patched += write_iat_slot(iat, replacement);
            }
        }
    }
    rva = nt->OptionalHeader
              .DataDirectory[IMAGE_DIRECTORY_ENTRY_DELAY_IMPORT]
              .VirtualAddress;
    if (rva) {
        delay = (WrpDelayDescriptor *)((unsigned char *)module + rva);
        for (; delay->name_rva; delay++) {
            const char *name = (const char *)module + delay->name_rva;
            IMAGE_THUNK_DATA *ilt, *iat;
            if (dll && _stricmp(name, dll) != 0)
                continue;
            if (!delay->import_name_table_rva ||
                !delay->import_address_table_rva)
                continue;
            ilt = (IMAGE_THUNK_DATA *)((unsigned char *)module +
                                       delay->import_name_table_rva);
            iat = (IMAGE_THUNK_DATA *)((unsigned char *)module +
                                       delay->import_address_table_rva);
            for (; ilt->u1.AddressOfData; ilt++, iat++) {
                IMAGE_IMPORT_BY_NAME *by_name;
                if (ilt->u1.Ordinal & IMAGE_ORDINAL_FLAG)
                    continue;
                by_name = (IMAGE_IMPORT_BY_NAME *)((unsigned char *)module +
                                                   ilt->u1.AddressOfData);
                if (strcmp((const char *)by_name->Name, func) != 0)
                    continue;
                patched += write_iat_slot(iat, replacement);
            }
        }
    }
    return patched;
}

/* explorer7's ChangeImportedAddress, widened: every normal-IAT slot
 * of `module` (importing from `dll`, or any DLL when NULL) whose
 * resolved address equals `original` is pointed at `replacement`.
 * This is how ordinal imports (shell32 @200/@201/@902) and the
 * delay-load resolver itself are hooked. Delay slots are skipped:
 * unresolved ones hold a stub address, not the real function. */
static int patch_iat_by_address(HMODULE module, const char *dll,
                                void *original, void *replacement)
{
    IMAGE_NT_HEADERS *nt = nt_headers(module);
    IMAGE_IMPORT_DESCRIPTOR *desc;
    DWORD rva;
    int patched = 0;

    if (!nt || !original)
        return 0;
    rva = nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT]
              .VirtualAddress;
    if (!rva)
        return 0;
    desc = (IMAGE_IMPORT_DESCRIPTOR *)((unsigned char *)module + rva);
    for (; desc->Name; desc++) {
        const char *name = (const char *)module + desc->Name;
        IMAGE_THUNK_DATA *iat;
        if (dll && _stricmp(name, dll) != 0)
            continue;
        iat = (IMAGE_THUNK_DATA *)((unsigned char *)module +
                                   desc->FirstThunk);
        for (; iat->u1.Function; iat++) {
            if ((void *)iat->u1.Function == original)
                patched += write_iat_slot(iat, replacement);
        }
    }
    return patched;
}

/* ------------------------------------------------------------------ */
/* Version answers                                                     */
/* ------------------------------------------------------------------ */

static void fill_era_version(OSVERSIONINFOEXW *info)
{
    if (g_era == ERA_VISTA) {
        info->dwMajorVersion = 6;
        info->dwMinorVersion = 0;
        info->dwBuildNumber = 6002;
        info->wServicePackMajor = 2;
        info->wServicePackMinor = 0;
        lstrcpynW(info->szCSDVersion, L"Service Pack 2", 128);
    } else if (g_era == ERA_SEVEN) {
        info->dwMajorVersion = 6;
        info->dwMinorVersion = 1;
        info->dwBuildNumber = 7601;
        info->wServicePackMajor = 1;
        info->wServicePackMinor = 0;
        lstrcpynW(info->szCSDVersion, L"Service Pack 1", 128);
    }
    info->dwPlatformId = VER_PLATFORM_WIN32_NT;
}

typedef BOOL(WINAPI *GetVersionExWFn)(OSVERSIONINFOEXW *);
typedef BOOL(WINAPI *GetVersionExAFn)(OSVERSIONINFOEXA *);
typedef DWORD(WINAPI *GetVersionFn)(void);
static GetVersionExWFn g_real_get_version_ex_w;
static GetVersionExAFn g_real_get_version_ex_a;
static GetVersionFn g_real_get_version;

static BOOL WINAPI hook_get_version_ex_w(OSVERSIONINFOEXW *info)
{
    BOOL ok = g_real_get_version_ex_w
                  ? g_real_get_version_ex_w(info)
                  : FALSE;
    if (ok && info && info->dwOSVersionInfoSize >= sizeof(OSVERSIONINFOW)) {
        DWORD size = info->dwOSVersionInfoSize;
        if (size < sizeof(OSVERSIONINFOEXW)) {
            /* Plain OSVERSIONINFOW: fill the shared head only. */
            OSVERSIONINFOEXW full;
            memset(&full, 0, sizeof(full));
            full.dwOSVersionInfoSize = sizeof(full);
            fill_era_version(&full);
            info->dwMajorVersion = full.dwMajorVersion;
            info->dwMinorVersion = full.dwMinorVersion;
            info->dwBuildNumber = full.dwBuildNumber;
            info->dwPlatformId = full.dwPlatformId;
            lstrcpynW(info->szCSDVersion, full.szCSDVersion, 128);
        } else {
            fill_era_version(info);
        }
    }
    return ok;
}

static BOOL WINAPI hook_get_version_ex_a(OSVERSIONINFOEXA *info)
{
    BOOL ok = g_real_get_version_ex_a
                  ? g_real_get_version_ex_a(info)
                  : FALSE;
    if (ok && info) {
        OSVERSIONINFOEXW full;
        memset(&full, 0, sizeof(full));
        full.dwOSVersionInfoSize = sizeof(full);
        fill_era_version(&full);
        info->dwMajorVersion = full.dwMajorVersion;
        info->dwMinorVersion = full.dwMinorVersion;
        info->dwBuildNumber = full.dwBuildNumber;
        info->dwPlatformId = full.dwPlatformId;
        if (info->dwOSVersionInfoSize >= sizeof(OSVERSIONINFOEXA)) {
            info->wServicePackMajor = full.wServicePackMajor;
            info->wServicePackMinor = full.wServicePackMinor;
        }
        lstrcpynA(info->szCSDVersion,
                  g_era == ERA_VISTA ? "Service Pack 2" : "Service Pack 1",
                  128);
    }
    return ok;
}

static DWORD WINAPI hook_get_version(void)
{
    if (g_era == ERA_VISTA)
        return (6002u << 16) | (0u << 8) | 6u;
    if (g_era == ERA_SEVEN)
        return (7601u << 16) | (1u << 8) | 6u;
    return g_real_get_version ? g_real_get_version() : 0;
}

static LONG WINAPI hook_rtl_get_version(OSVERSIONINFOEXW *info)
{
    LONG status = g_real_rtl_get_version
                      ? g_real_rtl_get_version(info)
                      : (LONG)0xC0000001;
    if (status >= 0 && info &&
        info->dwOSVersionInfoSize >= sizeof(OSVERSIONINFOW)) {
        if (info->dwOSVersionInfoSize >= sizeof(OSVERSIONINFOEXW))
            fill_era_version(info);
        else {
            OSVERSIONINFOEXW full;
            memset(&full, 0, sizeof(full));
            full.dwOSVersionInfoSize = sizeof(full);
            fill_era_version(&full);
            info->dwMajorVersion = full.dwMajorVersion;
            info->dwMinorVersion = full.dwMinorVersion;
            info->dwBuildNumber = full.dwBuildNumber;
            info->dwPlatformId = full.dwPlatformId;
            lstrcpynW(info->szCSDVersion, full.szCSDVersion, 128);
        }
    }
    return status;
}

static void install_version_hooks(void)
{
    HMODULE exe = GetModuleHandleW(NULL);
    HMODULE kernel32 = GetModuleHandleW(L"kernel32.dll");
    WCHAR env[8];
    int total = 0;

    if (g_era == ERA_UNKNOWN) {
        log_line("hook version: skipped, era unknown (set WRP64_ERA or "
                 "run from a \\vista\\ / \\win7\\ pack folder)");
        return;
    }
    if (GetEnvironmentVariableW(L"WRP64_VERSION_SPOOF", env, 8) > 0 &&
        env[0] == L'0') {
        log_line("hook version: disabled by WRP64_VERSION_SPOOF=0");
        return;
    }
    if (kernel32) {
        g_real_get_version_ex_w = (GetVersionExWFn)(void *)GetProcAddress(
            kernel32, "GetVersionExW");
        g_real_get_version_ex_a = (GetVersionExAFn)(void *)GetProcAddress(
            kernel32, "GetVersionExA");
        g_real_get_version =
            (GetVersionFn)(void *)GetProcAddress(kernel32, "GetVersion");
    }
    total += patch_iat(exe, NULL, "GetVersionExW",
                       (void *)hook_get_version_ex_w);
    total += patch_iat(exe, NULL, "GetVersionExA",
                       (void *)hook_get_version_ex_a);
    total += patch_iat(exe, NULL, "GetVersion", (void *)hook_get_version);
    total += patch_iat(exe, NULL, "RtlGetVersion",
                       (void *)hook_rtl_get_version);
    log_line("hook version: %s, %d IAT slot(s) in explorer.exe now "
             "report %s; other modules still see host %lu.%lu.%lu",
             total ? "installed" : "FAILED (no version import found)",
             total, era_name(), (unsigned long)g_host_major,
             (unsigned long)g_host_minor, (unsigned long)g_host_build);
}

/* ------------------------------------------------------------------ */
/* Theme: local aero.msstyles through uxtheme's inactive-theme loader  */
/* ------------------------------------------------------------------ */

typedef struct {
    char header[7]; /* "thmfile" */
    void *sharable_view;
    HANDLE sharable_section;
    void *ns_view;
    HANDLE ns_section;
    char end[3]; /* "end" */
} WrpThemeFile;

typedef HRESULT(WINAPI *GetThemeDefaultsFn)(LPCWSTR, LPWSTR, DWORD, LPWSTR,
                                            DWORD);
typedef HRESULT(WINAPI *LoaderLoadThemeFn)(HANDLE, HINSTANCE, LPCWSTR,
                                           LPCWSTR, LPCWSTR, HANDLE *,
                                           LPWSTR, int, HANDLE *, LPWSTR,
                                           int, void *, HANDLE *, int, int,
                                           BOOL);
typedef HRESULT(WINAPI *LoaderLoadTheme11Fn)(HANDLE, HINSTANCE, LPCWSTR,
                                             LPCWSTR, LPCWSTR, HANDLE *,
                                             LPWSTR, int, HANDLE *, LPWSTR,
                                             int, void *, HANDLE *, int,
                                             int);
typedef HANDLE(WINAPI *OpenThemeDataFromFileFn)(WrpThemeFile *, HWND,
                                                LPCWSTR, DWORD);
typedef HANDLE(WINAPI *OpenThemeDataFn)(HWND, LPCWSTR);
typedef HANDLE(WINAPI *OpenThemeDataExFn)(HWND, LPCWSTR, DWORD);
typedef HANDLE(WINAPI *OpenThemeDataForDpiFn)(HWND, LPCWSTR, UINT);
typedef BOOL(WINAPI *IsThemeActiveFn)(void);

static WrpThemeFile *g_theme_file;
static int g_theme_state; /* 0 untried, 1 loaded, 2 failed for good */
static OpenThemeDataFromFileFn g_open_theme_from_file;
static OpenThemeDataFn g_real_open_theme;
static OpenThemeDataExFn g_real_open_theme_ex;
static OpenThemeDataForDpiFn g_real_open_theme_for_dpi;
static IsThemeActiveFn g_is_theme_active;
static LONG g_theme_fallback_logs;

static void load_local_theme(void)
{
    HMODULE uxtheme;
    GetThemeDefaultsFn get_defaults;
    LoaderLoadThemeFn loader;
    WCHAR path[MAX_PATH];
    WCHAR color[MAX_PATH], size[MAX_PATH];
    HANDLE sharable = NULL, nonsharable = NULL;
    HRESULT hr;

    if (g_theme_state != 0)
        return;
    uxtheme = GetModuleHandleW(L"uxtheme.dll");
    if (!uxtheme) {
        static LONG logged;
        if (InterlockedIncrement(&logged) == 1)
            log_line("hook theme: uxtheme.dll not loaded yet, will retry");
        return;
    }
    log_line("frontier: theme step uxtheme present, amap patch begin");
    patch_uxtheme_amap(uxtheme);
    log_line("frontier: theme step ordinals 7/92/16 resolve begin");
    get_defaults = (GetThemeDefaultsFn)(void *)GetProcAddress(
        uxtheme, MAKEINTRESOURCEA(7));
    loader = (LoaderLoadThemeFn)(void *)GetProcAddress(uxtheme,
                                               MAKEINTRESOURCEA(92));
    g_open_theme_from_file = (OpenThemeDataFromFileFn)(void *)GetProcAddress(
        uxtheme, MAKEINTRESOURCEA(16));
    g_real_open_theme =
        (OpenThemeDataFn)(void *)GetProcAddress(uxtheme, "OpenThemeData");
    g_real_open_theme_ex =
        (OpenThemeDataExFn)(void *)GetProcAddress(uxtheme, "OpenThemeDataEx");
    g_real_open_theme_for_dpi = (OpenThemeDataForDpiFn)(void *)GetProcAddress(
        uxtheme, "OpenThemeDataForDpi");
    g_is_theme_active =
        (IsThemeActiveFn)(void *)GetProcAddress(uxtheme, "IsThemeActive");
    if (!get_defaults || !loader || !g_open_theme_from_file) {
        g_theme_state = 2;
        log_line("hook theme: FAILED, uxtheme ordinals 7/92/16 missing "
                 "(defaults=%p loader=%p fromfile=%p); host theme stays",
                 (void *)get_defaults, (void *)loader,
                 (void *)g_open_theme_from_file);
        return;
    }
    wsprintfW(path, L"%s\\theme\\aero.msstyles", g_dir);
    if (GetFileAttributesW(path) == INVALID_FILE_ATTRIBUTES) {
        g_theme_state = 2;
        log_line("hook theme: FAILED, %ls not beside the wrapper "
                 "(re-extract the era ISO); host theme stays",
                 path);
        return;
    }
    log_line("frontier: theme step GetThemeDefaults @7 begin");
    hr = get_defaults(path, color, MAX_PATH, size, MAX_PATH);
    log_line("frontier: theme step GetThemeDefaults returned hr=0x%08lx", (unsigned long)hr);
    if (hr != S_OK) {
        g_theme_state = 2;
        log_line("hook theme: FAILED, GetThemeDefaults hr=0x%08lx for "
                 "%ls; host theme stays",
                 (unsigned long)hr, path);
        return;
    }
    log_line("frontier: theme step LoaderLoadTheme @92 begin (build %lu)", (unsigned long)g_host_build);
    if (g_host_build >= 20000)
        hr = ((LoaderLoadTheme11Fn)(void *)loader)(NULL, NULL, path, color, size,
                                           &sharable, NULL, 0,
                                           &nonsharable, NULL, 0, NULL,
                                           NULL, 0, 0);
    else
        hr = loader(NULL, NULL, path, color, size, &sharable, NULL, 0,
                    &nonsharable, NULL, 0, NULL, NULL, 0, 0, FALSE);
    if (hr != S_OK || !sharable || !nonsharable) {
        g_theme_state = 2;
        log_line("hook theme: FAILED, LoaderLoadTheme hr=0x%08lx "
                 "(build %lu signature); host theme stays",
                 (unsigned long)hr, (unsigned long)g_host_build);
        if (sharable)
            CloseHandle(sharable);
        if (nonsharable)
            CloseHandle(nonsharable);
        return;
    }
    log_line("frontier: theme step LoaderLoadTheme returned hr=0x%08lx; map views next", (unsigned long)hr);
    g_theme_file = (WrpThemeFile *)calloc(1, sizeof(WrpThemeFile));
    if (!g_theme_file) {
        g_theme_state = 2;
        log_line("hook theme: FAILED, out of memory");
        CloseHandle(sharable);
        CloseHandle(nonsharable);
        return;
    }
    memcpy(g_theme_file->header, "thmfile", 7);
    memcpy(g_theme_file->end, "end", 3);
    g_theme_file->sharable_section = sharable;
    g_theme_file->ns_section = nonsharable;
    g_theme_file->sharable_view = MapViewOfFile(sharable, 4, 0, 0, 0);
    g_theme_file->ns_view = MapViewOfFile(nonsharable, 4, 0, 0, 0);
    g_theme_state = 1;
    log_line("hook theme: installed, local %ls loaded "
             "(color=%ls size=%ls)",
             path, color, size);
}

static HANDLE theme_from_local(HWND hwnd, LPCWSTR class_list, DWORD flags)
{
    HANDLE theme;
    if (g_theme_state != 1 || !class_list)
        return NULL;
    /* explorer7: this class breaks SearchFolder on Windows 11. */
    if (lstrcmpW(class_list, L"ItemsViewAccessible::Header") == 0)
        return NULL;
    if (g_is_theme_active && !g_is_theme_active())
        return NULL; /* host classic/high-contrast: pass through */
    theme = g_open_theme_from_file(g_theme_file, hwnd, class_list, flags);
    if (!theme &&
        InterlockedIncrement(&g_theme_fallback_logs) <= 20)
        log_line("hook theme: class %ls absent from local aero, host "
                 "theme used for it",
                 class_list);
    return theme;
}

static DWORD theme_flags(void)
{
    HDC dc = GetDC(NULL);
    int dpi = dc ? GetDeviceCaps(dc, LOGPIXELSX) : 96;
    if (dc)
        ReleaseDC(NULL, dc);
    return 2u | (dpi != 96 ? 1u : 0u);
}

static HANDLE WINAPI hook_open_theme(HWND hwnd, LPCWSTR class_list)
{
    HANDLE theme = theme_from_local(hwnd, class_list, theme_flags());
    if (theme)
        return theme;
    return g_real_open_theme ? g_real_open_theme(hwnd, class_list) : NULL;
}

static HANDLE WINAPI hook_open_theme_ex(HWND hwnd, LPCWSTR class_list,
                                        DWORD flags)
{
    HANDLE theme =
        theme_from_local(hwnd, class_list, flags | theme_flags());
    if (theme)
        return theme;
    return g_real_open_theme_ex
               ? g_real_open_theme_ex(hwnd, class_list, flags)
               : NULL;
}

static HANDLE WINAPI hook_open_theme_for_dpi(HWND hwnd, LPCWSTR class_list,
                                             UINT dpi)
{
    DWORD flags = 2u | (dpi != 96 ? 1u : 0u);
    HANDLE theme = theme_from_local(hwnd, class_list, flags);
    if (theme)
        return theme;
    return g_real_open_theme_for_dpi
               ? g_real_open_theme_for_dpi(hwnd, class_list, dpi)
               : NULL;
}

/* Modules a folder window draws through. IAT-patched as they appear;
 * anything else keeps the host theme (named limit vs MinHook). */
static const WCHAR *const g_theme_modules[] = {
    NULL, /* explorer.exe itself */
    L"explorerframe.dll", L"browseui.dll", L"shell32.dll",
    L"dui70.dll",         L"shlwapi.dll",  L"comctl32.dll",
    L"duser.dll",         L"propsys.dll",  L"comdlg32.dll",
    L"shcore.dll",        L"windows.storage.dll",
};
static HMODULE g_theme_patched[24];
static int g_theme_patched_count;

static void install_theme_iat_hooks(void)
{
    size_t i;
    if (g_theme_state != 1)
        return;
    for (i = 0; i < sizeof(g_theme_modules) / sizeof(g_theme_modules[0]);
         i++) {
        HMODULE module = g_theme_modules[i]
                             ? GetModuleHandleW(g_theme_modules[i])
                             : GetModuleHandleW(NULL);
        int j, seen = 0, slots = 0;
        if (!module)
            continue;
        for (j = 0; j < g_theme_patched_count; j++)
            if (g_theme_patched[j] == module)
                seen = 1;
        if (seen)
            continue;
        slots += patch_iat(module, "uxtheme.dll", "OpenThemeData",
                           (void *)hook_open_theme);
        slots += patch_iat(module, "uxtheme.dll", "OpenThemeDataEx",
                           (void *)hook_open_theme_ex);
        slots += patch_iat(module, "uxtheme.dll", "OpenThemeDataForDpi",
                           (void *)hook_open_theme_for_dpi);
        if (g_theme_patched_count < 24)
            g_theme_patched[g_theme_patched_count++] = module;
        log_line("hook theme: %ls IAT OpenThemeData* -> local aero "
                 "(%d slot(s))",
                 g_theme_modules[i] ? g_theme_modules[i]
                                    : L"explorer.exe",
                 slots);
    }
}

/* ------------------------------------------------------------------ */
/* Minimal x64 inline hook (our own trampoline, no MinHook)            */
/*                                                                     */
/* explorer7 MinHooks uxtheme's OpenThemeData* process-wide; IAT       */
/* patching alone misses callers outside our module list, callers      */
/* that resolved the address with GetProcAddress, and modules that     */
/* load after our last retry. This steals >=5 prologue bytes (whole    */
/* instructions only, via the length decoder below), writes a rel32    */
/* jmp to a near stub that absolute-jmps to our hook, and builds a     */
/* trampoline (stolen bytes + absolute jmp back) the hook calls as     */
/* the real function. Any doubt -- unknown opcode, relative branch     */
/* in the stolen bytes, no near allocation, a thread executing inside  */
/* the stolen range -- bails out and the IAT hooks remain the cover.   */
/* Other threads are suspended while the 5 bytes change, the way       */
/* MinHook does it. Installed from ensure_hooks, never in DllMain.     */
/* ------------------------------------------------------------------ */

/* Length of one instruction at p, or 0 if we do not trust our decode.
 * Covers the prologue shapes MSVC emits; RIP-relative operands are
 * reported through *rip_disp_off (offset of the disp32 in the
 * instruction, -1 when none) so the trampoline copy can be fixed up. */
static int insn_length(const unsigned char *p, int *rip_disp_off)
{
    int i = 0, rex = 0, opcode;
    *rip_disp_off = -1;
    for (;;) {
        unsigned char b = p[i];
        if (b >= 0x40 && b <= 0x4F) { rex = b; i++; }
        else if (b == 0x66 || b == 0x67 || b == 0xF2 || b == 0xF3 ||
                 b == 0x2E || b == 0x3E)
            i++;
        else
            break;
        if (i > 4)
            return 0;
    }
    opcode = p[i++];
    if (opcode >= 0x50 && opcode <= 0x57) /* push r64 */
        return i;
    if (opcode >= 0x58 && opcode <= 0x5F) /* pop r64 */
        return i;
    if (opcode == 0x90 || opcode == 0xCC) /* nop / int3 pad */
        return i;
    if (opcode == 0x33 || opcode == 0x85 || opcode == 0x84 ||
        opcode == 0x39 || opcode == 0x3B || opcode == 0x38 ||
        opcode == 0x3A || opcode == 0x2B || opcode == 0x03 ||
        opcode == 0x01 || opcode == 0x29 || opcode == 0x21 ||
        opcode == 0x23 || opcode == 0x09 || opcode == 0x0B ||
        opcode == 0x87 || opcode == 0x8B || opcode == 0x89 ||
        opcode == 0x88 || opcode == 0x8A || opcode == 0x8D ||
        opcode == 0x63 || opcode == 0xFF || opcode == 0x8F ||
        opcode == 0x83 || opcode == 0x81 || opcode == 0xC7 ||
        opcode == 0xC6 || opcode == 0x80 || opcode == 0xF6 ||
        opcode == 0xF7 || opcode == 0x69 || opcode == 0x6B ||
        opcode == 0xC1 || opcode == 0xD1 || opcode == 0xD3) {
        unsigned char modrm = p[i++];
        int mod = modrm >> 6, rm = modrm & 7, reg = (modrm >> 3) & 7;
        if (mod != 3 && rm == 4) { /* SIB */
            unsigned char sib = p[i++];
            if (mod == 0 && (sib & 7) == 5)
                i += 4; /* disp32, no base (absolute, not RIP-rel) */
            else if (mod == 1)
                i += 1;
            else if (mod == 2)
                i += 4;
        } else if (mod == 0 && rm == 5) {
            *rip_disp_off = i;
            i += 4; /* RIP-relative disp32 */
        } else if (mod == 1)
            i += 1;
        else if (mod == 2)
            i += 4;
        if (opcode == 0x83 || opcode == 0x80 || opcode == 0x6B ||
            opcode == 0xC1)
            i += 1; /* imm8 */
        else if (opcode == 0x81 || opcode == 0x69)
            i += 4; /* imm32 */
        else if (opcode == 0xC7)
            i += 4;
        else if (opcode == 0xC6)
            i += 1;
        else if ((opcode == 0xF6 && reg == 0) ||
                 (opcode == 0xF7 && reg == 0))
            i += (opcode == 0xF6) ? 1 : 4; /* TEST imm */
        (void)rex;
        return i;
    }
    if (opcode == 0x0F) {
        int op2 = p[i++];
        if (op2 == 0x1F || op2 == 0xB6 || op2 == 0xB7 ||
            op2 == 0xBE || op2 == 0xBF || op2 == 0xAF) {
            unsigned char modrm = p[i++];
            int mod = modrm >> 6, rm = modrm & 7;
            if (mod != 3 && rm == 4) {
                unsigned char sib = p[i++];
                if (mod == 0 && (sib & 7) == 5)
                    i += 4;
                else if (mod == 1)
                    i += 1;
                else if (mod == 2)
                    i += 4;
            } else if (mod == 0 && rm == 5) {
                *rip_disp_off = i;
                i += 4;
            } else if (mod == 1)
                i += 1;
            else if (mod == 2)
                i += 4;
            return i;
        }
        return 0;
    }
    if (opcode == 0xB8) /* mov eax, imm32 (not REX.W here) */
        return rex & 8 ? 0 : i + 4;
    return 0;
}

/* Allocate one executable page within rel32 reach of `near`. */
static unsigned char *alloc_near(void *near_addr)
{
    SYSTEM_INFO si;
    ULONG_PTR base = (ULONG_PTR)near_addr & ~(ULONG_PTR)0xFFFF;
    ULONG_PTR step;
    GetSystemInfo(&si);
    for (step = 0x10000; step < 0x70000000; step += 0x10000) {
        unsigned char *p;
        p = (unsigned char *)VirtualAlloc(
            (void *)(base + step), si.dwPageSize,
            MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
        if (p)
            return p;
        if (base > step) {
            p = (unsigned char *)VirtualAlloc(
                (void *)(base - step), si.dwPageSize,
                MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
            if (p)
                return p;
        }
    }
    return NULL;
}

static void write_abs_jmp(unsigned char *at, void *target)
{
    at[0] = 0xFF;
    at[1] = 0x25;
    at[2] = at[3] = at[4] = at[5] = 0;
    memcpy(at + 6, &target, sizeof(target));
}

/* Suspend every other thread; returns count, handles in `out`.
 * If a suspended thread is executing inside [lo,hi), *busy is set
 * and the caller must resume and bail. */
static int suspend_others(HANDLE *out, int max_out, const void *lo,
                          const void *hi, int *busy)
{
    HANDLE snap;
    THREADENTRY32 te;
    DWORD self = GetCurrentThreadId(), pid = GetCurrentProcessId();
    int count = 0;
    *busy = 0;
    snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
    if (snap == INVALID_HANDLE_VALUE)
        return -1;
    te.dwSize = sizeof(te);
    if (Thread32First(snap, &te)) {
        do {
            HANDLE thread;
            if (te.th32OwnerProcessID != pid ||
                te.th32ThreadID == self || count >= max_out)
                continue;
            thread = OpenThread(THREAD_SUSPEND_RESUME |
                                    THREAD_GET_CONTEXT,
                                FALSE, te.th32ThreadID);
            if (!thread)
                continue;
            if (SuspendThread(thread) == (DWORD)-1) {
                CloseHandle(thread);
                continue;
            }
            out[count++] = thread;
            {
                CONTEXT ctx;
                memset(&ctx, 0, sizeof(ctx));
                ctx.ContextFlags = CONTEXT_CONTROL;
                if (GetThreadContext(thread, &ctx) &&
                    ctx.Rip >= (ULONG_PTR)lo && ctx.Rip < (ULONG_PTR)hi)
                    *busy = 1;
            }
        } while (Thread32Next(snap, &te));
    }
    CloseHandle(snap);
    return count;
}

static void resume_others(HANDLE *threads, int count)
{
    int i;
    for (i = 0; i < count; i++) {
        ResumeThread(threads[i]);
        CloseHandle(threads[i]);
    }
}

/* Inline-hook `target` to `replacement`; on success *trampoline is
 * the callable original. Returns 1 installed, 0 bailed (logged). */
static int install_inline_hook(const char *name, void *target,
                               void *replacement, void **trampoline)
{
    unsigned char *code = (unsigned char *)target;
    unsigned char *page, *stub, *tramp;
    int stolen = 0, rip_offs[8], rip_at[8], rip_count = 0;
    HANDLE threads[128];
    int suspended, busy, i;
    DWORD old;

    if (!target || !replacement)
        return 0;
    if (code[0] == 0xE9 || (code[0] == 0xFF && code[1] == 0x25)) {
        log_line("hook inline %s: already hooked by someone else, "
                 "left alone", name);
        return 0;
    }
    while (stolen < 5) {
        int rip = -1;
        int len = insn_length(code + stolen, &rip);
        if (len <= 0 || stolen + len > 16) {
            log_line("hook inline %s: FAILED, prologue byte 0x%02x at "
                     "+%d not in our decoder; IAT hooks remain",
                     name, code[stolen], stolen);
            return 0;
        }
        if (rip >= 0 && rip_count < 8) {
            rip_at[rip_count] = stolen;
            rip_offs[rip_count] = rip;
            rip_count++;
        }
        stolen += len;
    }
    page = alloc_near(target);
    if (!page) {
        log_line("hook inline %s: FAILED, no page within rel32 "
                 "reach; IAT hooks remain", name);
        return 0;
    }
    stub = page;
    tramp = page + 32;
    write_abs_jmp(stub, replacement);
    memcpy(tramp, code, stolen);
    for (i = 0; i < rip_count; i++) {
        /* Recompute the RIP-relative disp32 for the trampoline copy. */
        int at = rip_at[i] + rip_offs[i];
        LONG_PTR dest = (LONG_PTR)(code + rip_at[i] +
                                   (rip_offs[i] + 4) +
                                   *(int *)(code + at));
        LONG_PTR disp = dest - (LONG_PTR)(tramp + at + 4);
        if (disp != (int)disp) {
            log_line("hook inline %s: FAILED, RIP-relative operand "
                     "out of range from trampoline", name);
            VirtualFree(page, 0, MEM_RELEASE);
            return 0;
        }
        *(int *)(tramp + at) = (int)disp;
    }
    write_abs_jmp(tramp + stolen, code + stolen);
    FlushInstructionCache(GetCurrentProcess(), page, 64);

    suspended = suspend_others(threads, 128, code, code + stolen,
                               &busy);
    if (suspended < 0 || busy) {
        if (suspended > 0)
            resume_others(threads, suspended);
        log_line("hook inline %s: FAILED, %s; IAT hooks remain", name,
                 busy ? "a thread is executing in the prologue"
                      : "thread snapshot failed");
        VirtualFree(page, 0, MEM_RELEASE);
        return 0;
    }
    *trampoline = tramp;
    if (!VirtualProtect(code, stolen, PAGE_EXECUTE_READWRITE, &old)) {
        resume_others(threads, suspended);
        log_line("hook inline %s: FAILED, VirtualProtect refused",
                 name);
        VirtualFree(page, 0, MEM_RELEASE);
        return 0;
    }
    code[0] = 0xE9;
    *(int *)(code + 1) = (int)(stub - (code + 5));
    for (i = 5; i < stolen; i++)
        code[i] = 0x90;
    VirtualProtect(code, stolen, old, &old);
    FlushInstructionCache(GetCurrentProcess(), code, stolen);
    resume_others(threads, suspended);
    log_line("hook inline %s: installed (stole %d byte(s), "
             "trampoline %p)", name, stolen, (void *)tramp);
    return 1;
}

static int g_inline_theme_state; /* 0 untried, 1 done, 2 disabled */
static void install_inline_theme_hooks(void)
{
    WCHAR env[8];
    void *tramp = NULL;
    if (g_inline_theme_state != 0 || g_theme_state != 1)
        return;
    if (GetEnvironmentVariableW(L"WRP64_INLINE_THEME", env, 8) > 0 &&
        env[0] == L'0') {
        g_inline_theme_state = 2;
        log_line("hook inline theme: disabled by "
                 "WRP64_INLINE_THEME=0, IAT hooks only");
        return;
    }
    g_inline_theme_state = 1;
    /* Point the real-function pointers at the trampolines before
     * patching, so a hook entered mid-install still reaches the
     * original code. */
    if (g_real_open_theme &&
        install_inline_hook("uxtheme.OpenThemeData",
                            (void *)g_real_open_theme,
                            (void *)hook_open_theme, &tramp))
        g_real_open_theme = (OpenThemeDataFn)tramp;
    tramp = NULL;
    if (g_real_open_theme_ex &&
        install_inline_hook("uxtheme.OpenThemeDataEx",
                            (void *)g_real_open_theme_ex,
                            (void *)hook_open_theme_ex, &tramp))
        g_real_open_theme_ex = (OpenThemeDataExFn)tramp;
    tramp = NULL;
    if (g_real_open_theme_for_dpi &&
        install_inline_hook("uxtheme.OpenThemeDataForDpi",
                            (void *)g_real_open_theme_for_dpi,
                            (void *)hook_open_theme_for_dpi, &tramp))
        g_real_open_theme_for_dpi = (OpenThemeDataForDpiFn)tramp;
}

/* ------------------------------------------------------------------ */
/* Generic forwarding COM wrapper                                      */
/*                                                                     */
/* One shape for every old-IID -> new-IID fix whose method slots line  */
/* up (ShellURL, Auto/CustomDestList, ShellTaskScheduler): our vtable  */
/* forwards slot N to the inner object's slot N with up to five        */
/* arguments (every method here fits; x64 register/stack layout makes  */
/* the extra slots harmless). QueryInterface answers IUnknown and the  */
/* requested old IID with the wrapper itself, everything else from     */
/* the inner object -- except the task scheduler, whose Settings7 QI   */
/* is answered with a remapped Settings8 wrapper, as explorer7 does.   */
/* ------------------------------------------------------------------ */

static int guid_eq(const GUID *a, const GUID *b);
HRESULT WINAPI wrp64_CoCreateInstance(const GUID *, IUnknown *, DWORD,
                                      const GUID *, void **);
void wrp64_reresolve_ordinals(void);

static const GUID IID_IUNKNOWN_GUID2 = {
    0x00000000, 0x0000, 0x0000,
    { 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46 }
};
static const GUID IID_SHELL_URL_OLD = { /* asked by Vista/7 Explorer */
    0x88df9332, 0x6adb, 0x4604,
    { 0x82, 0x18, 0x50, 0x86, 0x73, 0xef, 0x7f, 0x8a }
};
static const GUID IID_SHELL_URL_NEW = { /* provided by the host */
    0x4f33718d, 0xbae1, 0x4f9b,
    { 0x96, 0xf2, 0xd2, 0xa1, 0x6e, 0x68, 0x33, 0x46 }
};
static const GUID IID_AUTO_DEST_LIST_OLD = {
    0xBC10DCE3, 0x62F2, 0x4BC6,
    { 0xAF, 0x37, 0xDB, 0x46, 0xED, 0x78, 0x73, 0xC4 }
};
static const GUID IID_AUTO_DEST_LIST_NEW = {
    0xE9C5EF8D, 0xFD41, 0x4F72,
    { 0xBA, 0x87, 0xEB, 0x03, 0xBA, 0xD5, 0x81, 0x7C }
};
static const GUID IID_CUSTOM_DEST_LIST_OLD = {
    0x03f1eed2, 0x8676, 0x430b,
    { 0xab, 0xe1, 0x76, 0x5c, 0x1d, 0x8f, 0xe1, 0x47 }
};
static const GUID IID_CUSTOM_DEST_LIST_NEW = {
    0x507101cd, 0xf6ad, 0x46c8,
    { 0x8e, 0x20, 0xee, 0xb9, 0xe6, 0xba, 0xc4, 0x7f }
};
static const GUID IID_CUSTOM_DEST_LIST_1507 = {
    0xfebd543d, 0x1f7b, 0x4b38,
    { 0x94, 0x0b, 0x59, 0x33, 0xbd, 0x2c, 0xb2, 0x1b }
};
static const GUID IID_TASK_SCHEDULER = {
    0x6CCB7BE0, 0x6807, 0x11D0,
    { 0xB8, 0x10, 0x00, 0xC0, 0x4F, 0xD7, 0x06, 0xEC }
};
static const GUID IID_TASK_SETTINGS_OLD = {
    0x4BC6CE0A, 0x2B39, 0x4F63,
    { 0x89, 0xC1, 0x3B, 0xEA, 0xA7, 0xBD, 0xE0, 0x2A }
};
static const GUID IID_TASK_SETTINGS_NEW = {
    0xA8272E00, 0xA569, 0x40D2,
    { 0x9D, 0xAC, 0xB7, 0x75, 0x6F, 0xA0, 0x92, 0xC4 }
};
static const GUID CLSID_TRAY_NOTIFY = { /* explorer7 TrayNotify.h */
    0x25DEAD04, 0x1EAC, 0x4911,
    { 0x9E, 0x3A, 0xAD, 0x0A, 0x4A, 0xB5, 0x60, 0xFD }
};

enum { GEN_PLAIN = 0, GEN_SCHEDULER = 1, GEN_SETTINGS = 2 };
typedef struct GenWrapper {
    void **vtbl;
    LONG ref;
    IUnknown *inner;
    const GUID *self_iid;
    int kind;
} GenWrapper;

static void **gen_vtbl(IUnknown *inner)
{
    return *(void ***)inner;
}

static GenWrapper *gen_wrap(void **vtbl, IUnknown *inner,
                            const GUID *self_iid, int kind)
{
    GenWrapper *w = (GenWrapper *)calloc(1, sizeof(GenWrapper));
    if (!w)
        return NULL;
    w->vtbl = vtbl;
    w->ref = 1;
    w->inner = inner;
    w->self_iid = self_iid;
    w->kind = kind;
    return w;
}

static void *g_settings_vtbl[]; /* defined below, used by scheduler QI */

static HRESULT WINAPI gen_qi(GenWrapper *self, const GUID *riid,
                             void **ppv)
{
    if (!ppv)
        return E_POINTER;
    *ppv = NULL;
    if (guid_eq(riid, &IID_IUNKNOWN_GUID2) ||
        (self->self_iid && guid_eq(riid, self->self_iid))) {
        *ppv = self;
        InterlockedIncrement(&self->ref);
        return S_OK;
    }
    if (self->kind == GEN_SCHEDULER &&
        guid_eq(riid, &IID_TASK_SETTINGS_OLD)) {
        void *settings = NULL;
        HRESULT hr = self->inner->lpVtbl->QueryInterface(
            self->inner, &IID_TASK_SETTINGS_NEW, &settings);
        if (hr == S_OK && settings) {
            GenWrapper *w = gen_wrap(g_settings_vtbl,
                                     (IUnknown *)settings,
                                     &IID_TASK_SETTINGS_OLD,
                                     GEN_SETTINGS);
            if (w) {
                *ppv = w;
                log_line("TaskScheduler: Settings7 QI answered with "
                         "remapped Settings8");
                return S_OK;
            }
            ((IUnknown *)settings)->lpVtbl->Release((IUnknown *)settings);
        }
        log_line("TaskScheduler: Settings8 QI failed hr=0x%08lx",
                 (unsigned long)hr);
        return hr;
    }
    return self->inner->lpVtbl->QueryInterface(self->inner, riid, ppv);
}
static ULONG WINAPI gen_addref(GenWrapper *self)
{
    return (ULONG)InterlockedIncrement(&self->ref);
}
static ULONG WINAPI gen_release(GenWrapper *self)
{
    LONG ref = InterlockedDecrement(&self->ref);
    if (ref == 0) {
        self->inner->lpVtbl->Release(self->inner);
        free(self);
        return 0;
    }
    return (ULONG)ref;
}

typedef HRESULT(WINAPI *GenFn)(void *, void *, void *, void *, void *,
                               void *);
#define GEN_FWD(n)                                                     \
    static HRESULT WINAPI gen_fwd_##n(GenWrapper *s, void *a, void *b, \
                                      void *c, void *d, void *e)       \
    {                                                                  \
        return ((GenFn)gen_vtbl(s->inner)[n])(s->inner, a, b, c, d,    \
                                              e);                      \
    }
GEN_FWD(3) GEN_FWD(4) GEN_FWD(5) GEN_FWD(6) GEN_FWD(7) GEN_FWD(8)
GEN_FWD(9) GEN_FWD(10) GEN_FWD(11) GEN_FWD(12) GEN_FWD(13) GEN_FWD(14)
GEN_FWD(15) GEN_FWD(16) GEN_FWD(17) GEN_FWD(18) GEN_FWD(19) GEN_FWD(20)
GEN_FWD(21) GEN_FWD(22) GEN_FWD(23)

/* IShellURL: 21 methods after IUnknown; Set/GetUsnSource slots land
 * on the host's Set/GetRequestID, which is explorer7's mapping. */
static void *g_shellurl_vtbl[] = {
    (void *)gen_qi, (void *)gen_addref, (void *)gen_release,
    (void *)gen_fwd_3,  (void *)gen_fwd_4,  (void *)gen_fwd_5,
    (void *)gen_fwd_6,  (void *)gen_fwd_7,  (void *)gen_fwd_8,
    (void *)gen_fwd_9,  (void *)gen_fwd_10, (void *)gen_fwd_11,
    (void *)gen_fwd_12, (void *)gen_fwd_13, (void *)gen_fwd_14,
    (void *)gen_fwd_15, (void *)gen_fwd_16, (void *)gen_fwd_17,
    (void *)gen_fwd_18, (void *)gen_fwd_19, (void *)gen_fwd_20,
    (void *)gen_fwd_21, (void *)gen_fwd_22, (void *)gen_fwd_23,
};

/* IAutoDestinationList: GetList (slot 5) gained an int argument. */
static HRESULT WINAPI autodest_get_list(GenWrapper *s, void *a, void *b,
                                        void *c, void *d)
{
    typedef HRESULT(WINAPI *GetListFn)(void *, void *, void *, int,
                                       void *, void *);
    return ((GetListFn)gen_vtbl(s->inner)[5])(s->inner, a, b, 0, c, d);
}
static void *g_autodest_vtbl[] = {
    (void *)gen_qi, (void *)gen_addref, (void *)gen_release,
    (void *)gen_fwd_3, (void *)gen_fwd_4, (void *)autodest_get_list,
    (void *)gen_fwd_6, (void *)gen_fwd_7, (void *)gen_fwd_8,
    (void *)gen_fwd_9, (void *)gen_fwd_10, (void *)gen_fwd_11,
    (void *)gen_fwd_12, (void *)gen_fwd_13,
};

/* IInternalCustomDestList: 9 methods, slots line up. */
static void *g_customdest_vtbl[] = {
    (void *)gen_qi, (void *)gen_addref, (void *)gen_release,
    (void *)gen_fwd_3, (void *)gen_fwd_4, (void *)gen_fwd_5,
    (void *)gen_fwd_6, (void *)gen_fwd_7, (void *)gen_fwd_8,
    (void *)gen_fwd_9, (void *)gen_fwd_10, (void *)gen_fwd_11,
};

/* IShellTaskScheduler: 6 methods, slots line up. */
static void *g_scheduler_vtbl[] = {
    (void *)gen_qi, (void *)gen_addref, (void *)gen_release,
    (void *)gen_fwd_3, (void *)gen_fwd_4, (void *)gen_fwd_5,
    (void *)gen_fwd_6, (void *)gen_fwd_7, (void *)gen_fwd_8,
};

/* Settings7 slots 3..6 -> Settings8 slots 3,5,6,7 (the host inserted
 * GetWorkerThreadCountMax at slot 4). */
static HRESULT WINAPI settings_fwd_3(GenWrapper *s, void *a)
{
    return ((GenFn)gen_vtbl(s->inner)[3])(s->inner, a, NULL, NULL,
                                           NULL, NULL);
}
static HRESULT WINAPI settings_fwd_4(GenWrapper *s, void *a)
{
    return ((GenFn)gen_vtbl(s->inner)[5])(s->inner, a, NULL, NULL,
                                           NULL, NULL);
}
static HRESULT WINAPI settings_fwd_5(GenWrapper *s, void *a, void *b)
{
    return ((GenFn)gen_vtbl(s->inner)[6])(s->inner, a, b, NULL, NULL,
                                           NULL);
}
static HRESULT WINAPI settings_fwd_6(GenWrapper *s, void *a)
{
    return ((GenFn)gen_vtbl(s->inner)[7])(s->inner, a, NULL, NULL,
                                           NULL, NULL);
}
static void *g_settings_vtbl[] = {
    (void *)gen_qi, (void *)gen_addref, (void *)gen_release,
    (void *)settings_fwd_3, (void *)settings_fwd_4,
    (void *)settings_fwd_5, (void *)settings_fwd_6,
};

/* ------------------------------------------------------------------ */
/* Pattern patches a folder window needs (explorer7 PatternImports)    */
/* ------------------------------------------------------------------ */

static struct {
    HMODULE module;
    const char *name;
} g_pattern_attempted[32];
static int g_pattern_attempted_count;

static int pattern_attempted(HMODULE module, const char *name)
{
    int i;
    for (i = 0; i < g_pattern_attempted_count; i++)
        if (g_pattern_attempted[i].module == module &&
            strcmp(g_pattern_attempted[i].name, name) == 0)
            return 1;
    if (g_pattern_attempted_count < 32) {
        g_pattern_attempted[g_pattern_attempted_count].module = module;
        g_pattern_attempted[g_pattern_attempted_count].name = name;
        g_pattern_attempted_count++;
    }
    return 0;
}

/* Try each pattern in `module`; patch the first hit with `bytes`.
 * Retried from ensure_hooks until the module appears; once the
 * module is present the attempt is final and logged either way. */
static void pattern_patch(const WCHAR *module_name, const char *name,
                          const char *const *patterns, int count,
                          const unsigned char *bytes, size_t byte_count)
{
    HMODULE module = GetModuleHandleW(module_name);
    int i;
    if (!module || pattern_attempted(module, name))
        return;
    for (i = 0; i < count; i++) {
        unsigned char *at = find_pattern(module, patterns[i]);
        if (at) {
            if (patch_bytes(at, bytes, byte_count))
                log_line("hook pattern %s: installed in %ls at %p "
                         "(variant %d)", name, module_name, (void *)at,
                         i);
            else
                log_line("hook pattern %s: FAILED, VirtualProtect "
                         "refused in %ls", name, module_name);
            return;
        }
    }
    log_line("hook pattern %s: FAILED, no pattern matched in %ls "
             "(host build %lu)", name, module_name,
             (unsigned long)g_host_build);
}

static void install_pattern_patches(void)
{
    static const unsigned char ret_false[3] = { 0xB0, 0x00, 0xC3 };
    static const unsigned char ret_zero[3] = { 0x31, 0xC0, 0xC3 };
    static const unsigned char ret_only[1] = { 0xC3 };
    /* uxtheme GetClassIdForShellTarget: another msstyles-load gate
     * explorer7 removes unconditionally. */
    static const char *const gcid[] = {
        "4C 8B DC 4D 89 43 18 49 89 4B 08 53 48 83 EC 30",
    };
    /* CanApplyOwnerDrawToMenu: immersive context-menu leftovers.
     * shell32 variants: 24H2+, then TH1-23H2. explorerframe: 24H2+,
     * 21H2-23H2 (long form first), TH1-VB. */
    static const char *const owner_draw_new[] = {
        "48 89 5C 24 08 48 89 6C 24 10 48 89 74 24 18 57 48 83 EC "
        "70 33 DB 48 8B F2 33 FF 48 8B E9",
        "48 89 5C 24 08 48 89 6C 24 10 48 89 74 24 18 57 48 83 EC "
        "70 48 8B F2 48 8B E9 33 FF 33 D2",
    };
    static const char *const owner_draw_frame[] = {
        "48 89 5C 24 08 48 89 6C 24 10 48 89 74 24 18 57 48 83 EC "
        "70 33 DB 48 8B F2 33 FF 48 8B E9",
        "48 89 5C 24 08 48 89 6C 24 10 48 89 74 24 18 57 48 83 EC "
        "70 48 8B F2 48 8B E9 33 FF 33 D2 ?? ?? ?? ?? ?? ?? ?? ?? "
        "?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? C7 44 24 20 50 00 00 00",
        "48 89 5C 24 08 48 89 6C 24 10 48 89 74 24 18 57 48 83 EC "
        "70 48 8B F2 48 8B E9 33 FF 33 D2",
    };
    /* SHIsFileExplorerInTabletMode (11): mangles the search icon. */
    static const char *const tablet[] = {
        "40 55 48 8B EC 48 83 EC 40",
        "48 89 5C 24 20 55 48 8B EC",
    };
    /* StartDocked_IsPinnedToStart in appresolver (11): context menu
     * on an exe/shortcut freezes into startmenu.dll. Only patched
     * if appresolver is already loaded; we do not load it ourselves. */
    static const char *const start_docked[] = {
        "48 89 5C 24 18 48 89 54 24 10 48 89 4C 24 08 55 56 57 41 56",
    };

    pattern_patch(L"uxtheme.dll", "uxtheme GetClassIdForShellTarget",
                  gcid, 1, ret_zero, sizeof(ret_zero));
    pattern_patch(L"shell32.dll", "shell32 CanApplyOwnerDrawToMenu",
                  owner_draw_new, 2, ret_false, sizeof(ret_false));
    pattern_patch(L"explorerframe.dll",
                  "explorerframe CanApplyOwnerDrawToMenu",
                  owner_draw_frame, 3, ret_false, sizeof(ret_false));
    if (g_host_build >= 21996) {
        pattern_patch(L"explorerframe.dll",
                      "explorerframe SHIsFileExplorerInTabletMode",
                      tablet, 2, ret_false, sizeof(ret_false));
        pattern_patch(L"appresolver.dll",
                      "appresolver StartDocked_IsPinnedToStart",
                      start_docked, 1, ret_only, sizeof(ret_only));
    }
}

/* ------------------------------------------------------------------ */
/* explorer.exe / shell32 IAT hooks (explorer7 AddressImports +        */
/* shell32_wrappers, folder-window subset)                             */
/* ------------------------------------------------------------------ */

typedef HRESULT(WINAPI *SHCoCreateFn)(LPCWSTR, const GUID *, IUnknown *,
                                      const GUID *, void **);
static SHCoCreateFn g_real_sh_co_create;

static HRESULT WINAPI hook_sh_co_create(LPCWSTR clsid_text,
                                        const GUID *clsid,
                                        IUnknown *outer,
                                        const GUID *riid, void **ppv)
{
    HRESULT hr;
    if (!g_real_sh_co_create)
        return E_NOTIMPL;
    hr = g_real_sh_co_create(clsid_text, clsid, outer, riid, ppv);
    if (hr != S_OK && guid_eq(riid, &IID_SHELL_URL_OLD)) {
        void *inner = NULL;
        HRESULT retry = g_real_sh_co_create(clsid_text, clsid, outer,
                                            &IID_SHELL_URL_NEW, &inner);
        if (retry == S_OK && inner) {
            GenWrapper *w = gen_wrap(g_shellurl_vtbl,
                                     (IUnknown *)inner,
                                     &IID_SHELL_URL_OLD, GEN_PLAIN);
            if (w) {
                *ppv = w;
                log_line("SHCoCreateInstance: ShellURL old IID "
                         "answered with the new IID behind our "
                         "wrapper");
                return S_OK;
            }
            ((IUnknown *)inner)->lpVtbl->Release((IUnknown *)inner);
        }
        log_line("SHCoCreateInstance: ShellURL retry failed "
                 "hr=0x%08lx", (unsigned long)retry);
    }
    return hr;
}

typedef BOOL(WINAPI *ILIsEqualFn)(const void *, const void *);
static ILIsEqualFn g_real_il_is_equal;

/* Host ILIsEqual semantics changed; explorer7 compares through the
 * desktop folder with lParam 0x10000000 instead. */
static BOOL WINAPI hook_il_is_equal(const void *pidl1, const void *pidl2)
{
    typedef HRESULT(WINAPI *GetDesktopFn)(IUnknown **);
    typedef HRESULT(WINAPI *CompareIDsFn)(IUnknown *, LPARAM,
                                          const void *, const void *);
    static GetDesktopFn get_desktop;
    IUnknown *desktop = NULL;
    HRESULT hr;
    if (!get_desktop) {
        HMODULE shell32 = GetModuleHandleW(L"shell32.dll");
        if (shell32)
            get_desktop = (GetDesktopFn)(void *)GetProcAddress(
                shell32, "SHGetDesktopFolder");
    }
    if (get_desktop && get_desktop(&desktop) == S_OK && desktop) {
        CompareIDsFn compare =
            (CompareIDsFn)gen_vtbl(desktop)[7]; /* IShellFolder */
        hr = compare(desktop, 0x10000000, pidl1, pidl2);
        desktop->lpVtbl->Release(desktop);
        return hr == 0;
    }
    return g_real_il_is_equal ? g_real_il_is_equal(pidl1, pidl2) : FALSE;
}

/* shell32 @902 IsSearchEnabled: the folder window's search box. */
static BOOL WINAPI hook_is_search_enabled(void)
{
    static LONG logged;
    if (InterlockedIncrement(&logged) == 1)
        log_line("IsSearchEnabled @902: answered TRUE locally");
    return TRUE;
}

typedef void *(WINAPI *DesktopFn)(void *);
static DesktopFn g_real_create_desktop, g_real_desktop_loop;

/* Log-only: /separate folder windows must never reach these. If
 * they do, this Explorer decided to be the shell, the host shell
 * already owns the desktop, and delegation/exit is the fall. */
static void *WINAPI hook_create_desktop(void *arg)
{
    log_line("SHCreateDesktop @200 CALLED: this Explorer is trying "
             "to become the shell, not open a folder window; the "
             "host shell owning the desktop is the likely fall");
    return g_real_create_desktop ? g_real_create_desktop(arg) : NULL;
}
static void *WINAPI hook_desktop_loop(void *arg)
{
    log_line("SHDesktopMessageLoop @201 CALLED: shell desktop loop "
             "entered (see SHCreateDesktop note)");
    return g_real_desktop_loop ? g_real_desktop_loop(arg) : NULL;
}

typedef UINT(WINAPI *SetErrorModeFn)(UINT);
static SetErrorModeFn g_real_set_error_mode;

/* explorer7 sets the Explorer AUMID here; without it the folder
 * window groups/jumplists under the wrong identity. */
static UINT WINAPI hook_set_error_mode(UINT mode)
{
    typedef HRESULT(WINAPI *SetAumidFn)(LPCWSTR);
    static LONG done;
    if (InterlockedExchange(&done, 1) == 0) {
        HMODULE shell32 = GetModuleHandleW(L"shell32.dll");
        SetAumidFn set_aumid = shell32
            ? (SetAumidFn)(void *)GetProcAddress(
                  shell32, "SetCurrentProcessExplicitAppUserModelID")
            : NULL;
        if (set_aumid) {
            HRESULT hr = set_aumid(L"Microsoft.Windows.Explorer");
            log_line("SetErrorMode: AUMID set to "
                     "Microsoft.Windows.Explorer, hr=0x%08lx",
                     (unsigned long)hr);
        } else {
            log_line("SetErrorMode: shell32 AUMID setter absent");
        }
    }
    return g_real_set_error_mode ? g_real_set_error_mode(mode) : 0;
}

typedef BOOL(WINAPI *SysParamsFn)(UINT, UINT, void *, UINT);
static SysParamsFn g_real_sys_params;

/* Answering SPI_GETSCREENREADER=TRUE in shell32 keeps immersive
 * context menus out of the folder window (explorer7). */
static BOOL WINAPI hook_sys_params(UINT action, UINT param, void *pv,
                                   UINT winini)
{
    if (action == 0x0046 /* SPI_GETSCREENREADER */ && pv) {
        *(BOOL *)pv = TRUE;
        return TRUE;
    }
    return g_real_sys_params
               ? g_real_sys_params(action, param, pv, winini)
               : FALSE;
}

typedef LONG(WINAPI *SHGetValueFn)(HKEY, LPCWSTR, LPCWSTR, DWORD *,
                                   void *, DWORD *);
static SHGetValueFn g_real_sh_get_value;

/* Drop the pin-to-start verb from folder context menus: when the
 * LegacyDisable value of the @shell32.dll,-51201 verb is queried,
 * answer success without data, as explorer7 does. */
static LONG WINAPI hook_sh_get_value(HKEY key, LPCWSTR subkey,
                                     LPCWSTR value, DWORD *type,
                                     void *data, DWORD *size)
{
    typedef LONG(WINAPI *RegQueryFn)(HKEY, LPCWSTR, DWORD *, DWORD *,
                                     BYTE *, DWORD *);
    static RegQueryFn reg_query;
    if (value && lstrcmpW(value, L"LegacyDisable") == 0) {
        WCHAR buf[100];
        DWORD buf_size = sizeof(buf);
        if (!reg_query) {
            HMODULE advapi = GetModuleHandleW(L"advapi32.dll");
            if (!advapi)
                advapi = LoadLibraryW(L"advapi32.dll");
            if (advapi)
                reg_query = (RegQueryFn)(void *)GetProcAddress(
                    advapi, "RegQueryValueExW");
        }
        if (reg_query &&
            reg_query(key, L"MUIVerb", NULL, NULL, (BYTE *)buf,
                      &buf_size) == ERROR_SUCCESS &&
            lstrcmpiW(buf, L"@shell32.dll,-51201") == 0) {
            static LONG logged;
            if (InterlockedIncrement(&logged) == 1)
                log_line("SHGetValueW: pin-to-start verb hidden "
                         "(LegacyDisable answered locally)");
            return ERROR_SUCCESS;
        }
    }
    return g_real_sh_get_value
               ? g_real_sh_get_value(key, subkey, value, type, data,
                                     size)
               : ERROR_PROC_NOT_FOUND;
}

typedef void *(WINAPI *ResolveDelayFn)(void *, void *, void *, void *,
                                       void *, ULONG);
static ResolveDelayFn g_real_resolve_delay;

/* shell32 delay-loads CoCreateInstance and SHGetValueW; route the
 * first through our CoCreateInstance fixes (shell extensions and
 * context-menu handlers creating old-IID classes) and the second
 * through the pin-verb filter. Delay failures are logged by name
 * of the descriptor DLL when we can read it. */
static void *WINAPI hook_resolve_delay(void *parent, void *descriptor,
                                       void *fail_dll, void *fail_sys,
                                       void *thunk, ULONG flags)
{
    void *resolved;
    if (!g_real_resolve_delay)
        return NULL;
    resolved = g_real_resolve_delay(parent, descriptor, fail_dll,
                                    fail_sys, thunk, flags);
    if (!resolved) {
        const char *dll = "(unknown)";
        if (descriptor && parent) {
            DWORD name_rva = ((WrpDelayDescriptor *)descriptor)->name_rva;
            if (name_rva)
                dll = (const char *)parent + name_rva;
        }
        log_line("ResolveDelayLoadedAPI: FAILED to resolve a delay "
                 "import from %s in shell32; the caller gets NULL",
                 dll);
        return NULL;
    }
    {
        HMODULE combase = GetModuleHandleW(L"combase.dll");
        HMODULE ole32 = GetModuleHandleW(L"ole32.dll");
        void *co_create = combase ? (void *)GetProcAddress(
                                        combase, "CoCreateInstance")
                                  : NULL;
        void *co_create_ole = ole32 ? (void *)GetProcAddress(
                                          ole32, "CoCreateInstance")
                                    : NULL;
        if (resolved == co_create || resolved == co_create_ole) {
            static LONG logged;
            if (InterlockedIncrement(&logged) == 1)
                log_line("ResolveDelayLoadedAPI: shell32 delay-loaded "
                         "CoCreateInstance routed through wrp64");
            if (thunk)
                *(void **)thunk = (void *)wrp64_CoCreateInstance;
            return (void *)wrp64_CoCreateInstance;
        }
    }
    if (g_real_sh_get_value && resolved == (void *)g_real_sh_get_value) {
        static LONG logged;
        if (InterlockedIncrement(&logged) == 1)
            log_line("ResolveDelayLoadedAPI: shell32 delay-loaded "
                     "SHGetValueW routed through wrp64");
        if (thunk)
            *(void **)thunk = (void *)hook_sh_get_value;
        return (void *)hook_sh_get_value;
    }
    return resolved;
}

static int g_explorer_iat_done, g_shell32_iat_done;

static void install_explorer_iat_hooks(void)
{
    HMODULE exe = GetModuleHandleW(NULL);
    HMODULE shell32 = GetModuleHandleW(L"shell32.dll");
    HMODULE kernel32 = GetModuleHandleW(L"kernel32.dll");
    int slots;

    if (!g_explorer_iat_done && shell32 && kernel32) {
        g_explorer_iat_done = 1;
        g_real_sh_co_create = (SHCoCreateFn)(void *)GetProcAddress(
            shell32, "SHCoCreateInstance");
        slots = patch_iat(exe, "shell32.dll", "SHCoCreateInstance",
                          (void *)hook_sh_co_create);
        log_line("hook explorer IAT SHCoCreateInstance: %d slot(s)",
                 slots);
        g_real_il_is_equal = (ILIsEqualFn)(void *)GetProcAddress(
            shell32, "ILIsEqual");
        slots = patch_iat(exe, "shell32.dll", "ILIsEqual",
                          (void *)hook_il_is_equal);
        log_line("hook explorer IAT ILIsEqual: %d slot(s)", slots);
        slots = patch_iat_by_address(
            exe, "shell32.dll",
            (void *)GetProcAddress(shell32, MAKEINTRESOURCEA(902)),
            (void *)hook_is_search_enabled);
        log_line("hook explorer IAT shell32 @902 IsSearchEnabled: "
                 "%d slot(s)", slots);
        g_real_create_desktop = (DesktopFn)(void *)GetProcAddress(
            shell32, MAKEINTRESOURCEA(200));
        slots = patch_iat_by_address(exe, "shell32.dll",
                                     (void *)g_real_create_desktop,
                                     (void *)hook_create_desktop);
        log_line("hook explorer IAT shell32 @200 SHCreateDesktop "
                 "(log-only): %d slot(s)", slots);
        g_real_desktop_loop = (DesktopFn)(void *)GetProcAddress(
            shell32, MAKEINTRESOURCEA(201));
        slots = patch_iat_by_address(exe, "shell32.dll",
                                     (void *)g_real_desktop_loop,
                                     (void *)hook_desktop_loop);
        log_line("hook explorer IAT shell32 @201 "
                 "SHDesktopMessageLoop (log-only): %d slot(s)", slots);
        g_real_set_error_mode = (SetErrorModeFn)(void *)GetProcAddress(
            kernel32, "SetErrorMode");
        slots = patch_iat(exe, NULL, "SetErrorMode",
                          (void *)hook_set_error_mode);
        log_line("hook explorer IAT SetErrorMode (AUMID): %d slot(s)",
                 slots);
    }

    if (!g_shell32_iat_done && shell32 && kernel32) {
        HMODULE user32 = GetModuleHandleW(L"user32.dll");
        HMODULE shcore = GetModuleHandleW(L"shcore.dll");
        g_shell32_iat_done = 1;
        if (g_host_build >= 10074 && user32) {
            g_real_sys_params = (SysParamsFn)(void *)GetProcAddress(
                user32, "SystemParametersInfoW");
            slots = patch_iat(shell32, "user32.dll",
                              "SystemParametersInfoW",
                              (void *)hook_sys_params);
            log_line("hook shell32 IAT SystemParametersInfoW "
                     "(SPI_GETSCREENREADER): %d slot(s)", slots);
        }
        if (!shcore)
            shcore = LoadLibraryW(L"shcore.dll");
        if (shcore)
            g_real_sh_get_value = (SHGetValueFn)(void *)GetProcAddress(
                shcore, "SHGetValueW");
        g_real_resolve_delay = (ResolveDelayFn)(void *)GetProcAddress(
            kernel32, "ResolveDelayLoadedAPI");
        slots = patch_iat_by_address(shell32, NULL,
                                     (void *)g_real_resolve_delay,
                                     (void *)hook_resolve_delay);
        log_line("hook shell32 IAT ResolveDelayLoadedAPI: %d slot(s)",
                 slots);
    }
}

/* ------------------------------------------------------------------ */
/* Crash diagnostics                                                   */
/* ------------------------------------------------------------------ */

static LPTOP_LEVEL_EXCEPTION_FILTER g_prev_exception_filter;

static LONG WINAPI wrp64_exception_filter(EXCEPTION_POINTERS *info)
{
    if (info && info->ExceptionRecord) {
        void *at = info->ExceptionRecord->ExceptionAddress;
        HMODULE module = NULL;
        char path[MAX_PATH];
        path[0] = '\0';
        if (GetModuleHandleExA(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
                                   GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                               (LPCSTR)at, &module) &&
            module)
            GetModuleFileNameA(module, path, MAX_PATH);
        log_line("UNHANDLED EXCEPTION code=0x%08lx at %p in %s "
                 "(module base %p, offset 0x%lx); this crash is the "
                 "fall if the folder window never appeared",
                 (unsigned long)info->ExceptionRecord->ExceptionCode,
                 at, path[0] ? path : "(unknown module)",
                 (void *)module,
                 (unsigned long)((unsigned char *)at -
                                 (unsigned char *)module));
    }
    if (g_prev_exception_filter &&
        g_prev_exception_filter != wrp64_exception_filter)
        return g_prev_exception_filter(info);
    return EXCEPTION_CONTINUE_SEARCH;
}

/* Vectored handler as well: Explorer installs its own unhandled
 * filter early, which would replace ours before the fall. The VEH
 * only logs fatal codes (access violation, illegal instruction,
 * stack overflow, DLL init failure) and always continues the
 * search, so first-chance noise stays out of the log. */
static LONG WINAPI wrp64_veh(EXCEPTION_POINTERS *info)
{
    DWORD code;
    if (!info || !info->ExceptionRecord)
        return EXCEPTION_CONTINUE_SEARCH;
    code = info->ExceptionRecord->ExceptionCode;
    if (code == 0xC0000005UL || code == 0xC000001DUL ||
        code == 0xC00000FDUL || code == 0xC0000142UL ||
        code == 0xC0000139UL || code == 0xC0000135UL) {
        void *at = info->ExceptionRecord->ExceptionAddress;
        HMODULE module = NULL;
        char path[MAX_PATH];
        path[0] = '\0';
        if (GetModuleHandleExA(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
                                   GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                               (LPCSTR)at, &module) &&
            module)
            GetModuleFileNameA(module, path, MAX_PATH);
        log_line("frontier: FATAL EXCEPTION code=0x%08lx at %p in %s "
                 "(module base %p, offset 0x%lx)",
                 (unsigned long)code, at,
                 path[0] ? path : "(unknown module)", (void *)module,
                 (unsigned long)((unsigned char *)at -
                                 (unsigned char *)module));
    }
    return EXCEPTION_CONTINUE_SEARCH;
}

static void install_exception_filter(void)
{
    static LONG done;
    if (InterlockedExchange(&done, 1) != 0)
        return;
    AddVectoredExceptionHandler(1, wrp64_veh);
    g_prev_exception_filter =
        SetUnhandledExceptionFilter(wrp64_exception_filter);
    log_line("hook exception filter: installed (previous %p, chained; "
             "vectored handler first)",
             (void *)g_prev_exception_filter);
}

/* Retried from entry points the old Explorer reaches early, so hooks
 * that need a module loaded after our attach still land. Guarded
 * against re-entry: several hooks below can call back into our
 * CoCreateInstance, which calls ensure_hooks again. */
static void ensure_hooks(void)
{
    static LONG in_ensure;
    static LONG runs;
    LONG run;
    if (InterlockedExchange(&in_ensure, 1) != 0)
        return;
    /* Frontier log (Athrio, 2026-12-23): the real win7 Explorer died
     * after attach and before its first CoCreateInstance. Every early
     * step is named begin/done for the first runs, so the last line
     * in wrp64.log is the exact frontier if it falls again. */
    run = InterlockedIncrement(&runs);
#define STEP(name, call) do { \
        if (run <= 3) log_line("frontier: ensure_hooks #%ld %s begin", run, name); \
        call; \
        if (run <= 3) log_line("frontier: ensure_hooks #%ld %s done", run, name); \
    } while (0)
    /* Exception logging first: a fall inside any later step must
     * leave its code/module in the log, not silence. */
    STEP("obsolete_atom", ensure_obsolete_atom("ensure_hooks"));
    STEP("exception_filter", install_exception_filter());
    STEP("patch_shunimpl", patch_shunimpl());
    STEP("reresolve_ordinals", wrp64_reresolve_ordinals());
    STEP("load_local_theme", load_local_theme());
    STEP("theme_iat_hooks", install_theme_iat_hooks());
    STEP("inline_theme_hooks", install_inline_theme_hooks());
    STEP("pattern_patches", install_pattern_patches());
    STEP("explorer_iat_hooks", install_explorer_iat_hooks());
#undef STEP
    InterlockedExchange(&in_ensure, 0);
}

/* ------------------------------------------------------------------ */
/* Changed-signature ordinals and DUI70                                */
/* ------------------------------------------------------------------ */

/* EXPLORERFRAME @110 WinListInit (explorer7 behaviour). */
__declspec(dllexport) void WINAPI wrp64_WinListInit(void)
{
    typedef DWORD(WINAPI * SetThreadFlagsFn)(DWORD, DWORD);
    HMODULE shell32;
    SetThreadFlagsFn set_flags;
    log_line("frontier: WinListInit @110 entered; ensure_hooks next");
    ensure_hooks();
    shell32 = GetModuleHandleW(L"shell32.dll");
    set_flags = shell32 ? (SetThreadFlagsFn)(void *)GetProcAddress(
                              shell32, MAKEINTRESOURCEA(904))
                        : NULL;
    if (set_flags) {
        set_flags(1, 1);
        log_line("WinListInit: shell32 @904 SetThreadFlags(1,1) done");
    } else {
        log_line("WinListInit: shell32 @904 absent on this host, "
                 "skipped (host explorerframe @110 not called)");
    }
}

/* EXPLORERFRAME @111 WinListUninit (explorer7 behaviour). */
__declspec(dllexport) void WINAPI wrp64_WinListUninit(void)
{
    typedef void(WINAPI * SkipFn)(void);
    HMODULE dui70 = GetModuleHandleW(L"dui70.dll");
    SkipFn skip = dui70 ? (SkipFn)(void *)GetProcAddress(
                              dui70, "SkipDLLUnloadInitChecks")
                        : NULL;
    if (skip) {
        skip();
        log_line("WinListUninit: dui70 SkipDLLUnloadInitChecks done");
    } else {
        log_line("WinListUninit: dui70 SkipDLLUnloadInitChecks absent, "
                 "skipped");
    }
}

static const GUID IID_ICOMMDLG_BROWSER = {
    0x000214f1, 0x0000, 0x0000,
    { 0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46 }
};

/* SHLWAPI @176 IUnknown_QueryService: refuse ICommDlgBrowser, which
 * explorer7 notes breaks search with a stack overflow. */
__declspec(dllexport) HRESULT WINAPI wrp64_IUnknown_QueryService(
    IUnknown *punk, const GUID *guid_service, const GUID *riid, void **ppv)
{
    typedef HRESULT(WINAPI * QueryServiceFn)(IUnknown *, const GUID *,
                                             const GUID *, void **);
    static QueryServiceFn real;
    if (guid_service &&
        memcmp(guid_service, &IID_ICOMMDLG_BROWSER, sizeof(GUID)) == 0) {
        log_line("IUnknown_QueryService: ICommDlgBrowser refused "
                 "(E_NOINTERFACE)");
        if (ppv)
            *ppv = NULL;
        return E_NOINTERFACE;
    }
    if (!real) {
        HMODULE shlwapi = GetModuleHandleW(L"shlwapi.dll");
        if (!shlwapi)
            shlwapi = LoadLibraryW(L"shlwapi.dll");
        if (shlwapi)
            real = (QueryServiceFn)(void *)GetProcAddress(
                shlwapi, MAKEINTRESOURCEA(176));
    }
    if (!real) {
        log_line("IUnknown_QueryService: host shlwapi @176 absent");
        return E_NOTIMPL;
    }
    return real(punk, guid_service, riid, ppv);
}

/* SHLWAPI @559 SHGetSignature: E_NOTIMPL, as explorer7 stubs it
 * (the host one routes into shunimpl). */
__declspec(dllexport) DWORD WINAPI wrp64_SHGetSignature(DWORD a, DWORD b,
                                                        DWORD c)
{
    static LONG logged;
    (void)a; (void)b; (void)c;
    if (InterlockedIncrement(&logged) == 1)
        log_line("SHGetSignature @559: answered E_NOTIMPL locally");
    return (DWORD)E_NOTIMPL;
}

/* SHLWAPI @571: host signature gained a seventh argument after 7. */
__declspec(dllexport) HRESULT WINAPI wrp64_SHInvokeCommandWithFlagsAndSite(
    void *a, void *b, void *c, void *d, DWORD e, void *f)
{
    typedef HRESULT(WINAPI * InvokeFn)(void *, void *, void *, void *,
                                       DWORD, void *, void *);
    static InvokeFn real;
    if (!real) {
        HMODULE shlwapi = GetModuleHandleW(L"shlwapi.dll");
        if (!shlwapi)
            shlwapi = LoadLibraryW(L"shlwapi.dll");
        if (shlwapi)
            real = (InvokeFn)(void *)GetProcAddress(shlwapi,
                                            MAKEINTRESOURCEA(571));
    }
    if (!real) {
        log_line("SHInvokeCommandWithFlagsAndSite @571: host absent, "
                 "E_NOTIMPL");
        return E_NOTIMPL;
    }
    return real(a, b, c, d, e, f, NULL);
}


/* BROWSEUI @118 UEMRegisterNotify(long, long): void, retired in
 * 6.1 to a shunimpl forward; on host build 26300 the ordinal is
 * gone from browseui entirely (Athrio's DIAGNOSTICO, 2026-12-24).
 * Vista's explorer imports it; registering for user-experience
 * notifications is not needed for a folder window, so this is a
 * named no-op -- and void, where the old stub returned E_NOTIMPL
 * into a register nobody should read. */
__declspec(dllexport) void WINAPI wrp64_UEMRegisterNotify(long a, long b)
{
    static LONG logged;
    (void)a; (void)b;
    if (InterlockedIncrement(&logged) == 1)
        log_line("UEMRegisterNotify @118: answered locally (no-op; "
                 "host browseui no longer exports it)");
}

/* BROWSEUI @135 GetInfoTip(IUnknown *, long, LPWSTR, long):
 * HRESULT, retired the same way. E_NOTIMPL is the honest answer
 * (no tip), and the out buffer is left untouched: its exact form
 * (buffer vs pointer-to-pointer) is not documented well enough
 * to write through, and a caller that checks the HRESULT -- as
 * the shell does -- never reads it on failure. */
__declspec(dllexport) HRESULT WINAPI wrp64_GetInfoTip(IUnknown *punk,
                                                      long flags,
                                                      void *out,
                                                      long cch_max)
{
    static LONG logged;
    (void)punk; (void)flags; (void)out; (void)cch_max;
    if (InterlockedIncrement(&logged) == 1)
        log_line("GetInfoTip @135: answered E_NOTIMPL locally "
                 "(host browseui no longer exports it)");
    return E_NOTIMPL;
}

/* SHLWAPI @171 SHIsSameObject(IUnknown *, IUnknown *): BOOL --
 * TRUE when both interfaces belong to the same COM object
 * (identical IID_IUnknown). Retired in 6.1, absent on build
 * 26300. The old unresolved stub answered E_NOTIMPL, which as a
 * BOOL is non-zero: "same object" for any pair, poison if called.
 * Implemented properly here; neither pointer is consumed. */
__declspec(dllexport) BOOL WINAPI wrp64_SHIsSameObject(IUnknown *a,
                                                       IUnknown *b)
{
    static const GUID iid_unknown = {
        0x00000000, 0x0000, 0x0000,
        { 0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46 }
    };
    IUnknown *ua = NULL, *ub = NULL;
    BOOL same;
    if (!a || !b)
        return FALSE;
    if (a == b)
        return TRUE;
    if (FAILED(a->lpVtbl->QueryInterface(a, &iid_unknown,
                                         (void **)&ua)) || !ua)
        return FALSE;
    if (FAILED(b->lpVtbl->QueryInterface(b, &iid_unknown,
                                         (void **)&ub)) || !ub) {
        ua->lpVtbl->Release(ua);
        return FALSE;
    }
    same = ua == ub;
    ua->lpVtbl->Release(ua);
    ub->lpVtbl->Release(ub);
    return same;
}

/* DUI70 InitProcessPriv: Vista/7 call it with four arguments, the
 * host DUI70 takes five (explorer7 passes 0xE, hInst, 1, 1, 1). */
__declspec(dllexport) HRESULT WINAPI InitProcessPriv(DWORD unused,
                                                     HINSTANCE instance,
                                                     DWORD unused2,
                                                     DWORD unused3)
{
    typedef HRESULT(WINAPI * InitFn)(DWORD, HINSTANCE, DWORD, DWORD,
                                     DWORD);
    static InitFn real;
    HRESULT hr;
    log_line("frontier: InitProcessPriv entered (era args %lu, %p, %lu, %lu); "
             "host dui70 five-argument call next, hooks after",
             (unsigned long)unused, (void *)instance,
             (unsigned long)unused2, (unsigned long)unused3);
    if (!real) {
        HMODULE dui70 = GetModuleHandleW(L"dui70.dll");
        if (!dui70)
            dui70 = LoadLibraryW(L"dui70.dll");
        if (dui70)
            real = (InitFn)(void *)GetProcAddress(dui70, "InitProcessPriv");
    }
    if (!real) {
        log_line("InitProcessPriv: host dui70 absent, E_NOTIMPL; "
                 "DirectUI will not initialise");
        return E_NOTIMPL;
    }
    hr = real(0xE, instance, 1, 1, 1);
    log_line("frontier: InitProcessPriv host dui70 returned hr=0x%08lx; "
             "ensure_hooks next",
             (unsigned long)hr);
    ensure_hooks();
    log_line("frontier: InitProcessPriv returning to Explorer");
    return hr;
}

/* ------------------------------------------------------------------ */
/* CoCreateInstance                                                    */
/* ------------------------------------------------------------------ */

static const GUID CLSID_REG_TREE_OPTIONS = {
    0xAF4F6510, 0xF982, 0x11D0,
    { 0x85, 0x95, 0x00, 0xAA, 0x00, 0x4C, 0xD6, 0xD8 }
};
static const GUID IID_REG_TREE_OPTIONS_7 = {
    0xAF4F6511, 0xF982, 0x11D0,
    { 0x85, 0x95, 0x00, 0xAA, 0x00, 0x4C, 0xD6, 0xD8 }
};
static const GUID IID_REG_TREE_OPTIONS_8 = {
    0x7897ECA6, 0x1B1B, 0x452A,
    { 0x85, 0x81, 0xBB, 0x94, 0x82, 0xAE, 0xA7, 0xCC }
};
static const GUID CLSID_USER_ASSIST = {
    0xDD313E04, 0xFEFF, 0x11D1,
    { 0x8E, 0xCD, 0x00, 0x00, 0xF8, 0x7A, 0x47, 0x0C }
};
static const GUID IID_USER_ASSIST_7 = {
    0x90D75131, 0x43A6, 0x4664,
    { 0x9A, 0xF8, 0xDC, 0xCE, 0xB8, 0x5A, 0x74, 0x62 }
};
static const GUID IID_USER_ASSIST_10 = {
    0x49B36D57, 0x5FD2, 0x45A7,
    { 0x98, 0x1B, 0x06, 0x02, 0x8D, 0x57, 0x7A, 0x47 }
};
static const GUID IID_USER_ASSIST_10B = {
    0x1F052FA3, 0x7A76, 0x4BEC,
    { 0x96, 0xC4, 0xE8, 0x65, 0xCF, 0x1B, 0x55, 0xF1 }
};
static const GUID IID_AUTHUI_LOGON_SOUND_7 = {
    0x9E1AA054, 0x1F71, 0x4C1E,
    { 0xAC, 0xCC, 0x49, 0x4C, 0x05, 0x1F, 0xB3, 0x39 }
};
static const GUID IID_AUTHUI_LOGON_SOUND_10 = {
    0xC35243EA, 0x4CFC, 0x435A,
    { 0x91, 0xC2, 0x9D, 0xBD, 0xEC, 0xBF, 0xFC, 0x95 }
};
static const GUID CLSID_PERSONAL_START_MENU = {
    0x3F6953F0, 0x5359, 0x47FC,
    { 0xBD, 0x99, 0x9F, 0x2C, 0xB9, 0x5A, 0x62, 0xFD }
};
static const GUID IID_SHELL_ITEM_FILTER = {
    0x2659B475, 0xEEB8, 0x48B7,
    { 0x8F, 0x07, 0xB3, 0x78, 0x81, 0x0F, 0x48, 0xCF }
};
static const GUID CLSID_SYS_TRAY = {
    0x35CEC8A3, 0x2BE6, 0x11D2,
    { 0x87, 0x73, 0x92, 0xE2, 0x20, 0x52, 0x41, 0x53 }
};
static const GUID IID_IUNKNOWN_GUID = {
    0x00000000, 0x0000, 0x0000,
    { 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46 }
};

static int guid_eq(const GUID *a, const GUID *b)
{
    return a && b && memcmp(a, b, sizeof(GUID)) == 0;
}

static void guid_text(const GUID *g, char *out, size_t size)
{
    if (!g) {
        snprintf(out, size, "(null)");
        return;
    }
    snprintf(out, size,
             "{%08lx-%04x-%04x-%02x%02x-%02x%02x%02x%02x%02x%02x}",
             (unsigned long)g->Data1, g->Data2, g->Data3, g->Data4[0],
             g->Data4[1], g->Data4[2], g->Data4[3], g->Data4[4],
             g->Data4[5], g->Data4[6], g->Data4[7]);
}

typedef HRESULT(WINAPI *CoCreateInstanceFn)(const GUID *, IUnknown *,
                                            DWORD, const GUID *, void **);
static CoCreateInstanceFn g_real_co_create;

static CoCreateInstanceFn real_co_create(void)
{
    if (!g_real_co_create) {
        HMODULE ole32 = GetModuleHandleW(L"ole32.dll");
        if (!ole32)
            ole32 = LoadLibraryW(L"ole32.dll");
        if (ole32)
            g_real_co_create = (CoCreateInstanceFn)(void *)GetProcAddress(
                ole32, "CoCreateInstance");
        if (!g_real_co_create)
            log_line("CoCreateInstance: host ole32 unavailable");
    }
    return g_real_co_create;
}

/* --- RegTreeOptions wrapper (IUnknown + 5 methods) --- */
typedef struct RegTreeWrapper {
    void **vtbl;
    LONG ref;
    IUnknown *inner;
} RegTreeWrapper;

static HRESULT WINAPI regtree_qi(RegTreeWrapper *self, const GUID *riid,
                                 void **ppv)
{
    if (!ppv)
        return E_POINTER;
    *ppv = NULL;
    if (guid_eq(riid, &IID_IUNKNOWN_GUID) ||
        guid_eq(riid, &IID_REG_TREE_OPTIONS_7) ||
        guid_eq(riid, &IID_REG_TREE_OPTIONS_8)) {
        *ppv = self;
        InterlockedIncrement(&self->ref);
        return S_OK;
    }
    /* Anything else: ask the inner object, as explorer7 does. */
    return self->inner->lpVtbl->QueryInterface(self->inner, riid, ppv);
}
static ULONG WINAPI regtree_addref(RegTreeWrapper *self)
{
    return (ULONG)InterlockedIncrement(&self->ref);
}
static ULONG WINAPI regtree_release(RegTreeWrapper *self)
{
    LONG ref = InterlockedDecrement(&self->ref);
    if (ref == 0) {
        self->inner->lpVtbl->Release(self->inner);
        free(self);
        return 0;
    }
    return (ULONG)ref;
}
typedef HRESULT(WINAPI *RegTreeInitFn)(void *, HWND, HKEY, const char *,
                                       const char *);
typedef HRESULT(WINAPI *RegTreeWalkFn)(void *, unsigned int);
typedef HRESULT(WINAPI *RegTreeItemFn)(void *, void *);
typedef HRESULT(WINAPI *RegTreeHelpFn)(void *, void *, ULONG);
typedef HRESULT(WINAPI *RegTreeListenerFn)(void *, IUnknown *);
static void **inner_vtbl(IUnknown *inner)
{
    return *(void ***)inner;
}
static HRESULT WINAPI regtree_init(RegTreeWrapper *self, HWND hwnd,
                                   HKEY key, const char *subkey,
                                   const char *value)
{
    RegTreeInitFn fn = (RegTreeInitFn)inner_vtbl(self->inner)[3];
    /* Keep the old StartPanel settings apart from the host's, as
     * explorer7 does; every other tree passes through. */
    if (subkey &&
        strcmp(subkey,
               "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\"
               "StartMenu\\StartPanel") == 0)
        subkey = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\"
                 "StartMenu\\StartPanel7";
    return fn(self->inner, hwnd, key, subkey, value);
}
static HRESULT WINAPI regtree_walk(RegTreeWrapper *self, unsigned int cmd)
{
    return ((RegTreeWalkFn)inner_vtbl(self->inner)[4])(self->inner, cmd);
}
static HRESULT WINAPI regtree_toggle(RegTreeWrapper *self, void *item)
{
    return ((RegTreeItemFn)inner_vtbl(self->inner)[5])(self->inner, item);
}
static HRESULT WINAPI regtree_help(RegTreeWrapper *self, void *item,
                                   ULONG flags)
{
    return ((RegTreeHelpFn)inner_vtbl(self->inner)[6])(self->inner, item,
                                                       flags);
}
static HRESULT WINAPI regtree_listener(RegTreeWrapper *self,
                                       IUnknown *listener)
{
    return ((RegTreeListenerFn)inner_vtbl(self->inner)[7])(self->inner,
                                                           listener);
}
static void *g_regtree_vtbl[] = {
    (void *)regtree_qi,       (void *)regtree_addref,
    (void *)regtree_release,  (void *)regtree_init,
    (void *)regtree_walk,     (void *)regtree_toggle,
    (void *)regtree_help,     (void *)regtree_listener,
};

/* --- PersonalStartMenu filter: include-all IShellItemFilter --- */
typedef struct FilterObject {
    void **vtbl;
    LONG ref;
} FilterObject;
static HRESULT WINAPI filter_qi(FilterObject *self, const GUID *riid,
                                void **ppv)
{
    if (!ppv)
        return E_POINTER;
    *ppv = NULL;
    if (guid_eq(riid, &IID_IUNKNOWN_GUID) ||
        guid_eq(riid, &IID_SHELL_ITEM_FILTER)) {
        *ppv = self;
        InterlockedIncrement(&self->ref);
        return S_OK;
    }
    return E_NOINTERFACE;
}
static ULONG WINAPI filter_addref(FilterObject *self)
{
    return (ULONG)InterlockedIncrement(&self->ref);
}
static ULONG WINAPI filter_release(FilterObject *self)
{
    LONG ref = InterlockedDecrement(&self->ref);
    if (ref == 0) {
        free(self);
        return 0;
    }
    return (ULONG)ref;
}
static HRESULT WINAPI filter_include(FilterObject *self, void *item)
{
    (void)self;
    (void)item;
    return S_OK; /* include everything; see header note */
}
static HRESULT WINAPI filter_flags(FilterObject *self, void *item,
                                   DWORD *flags)
{
    (void)self;
    (void)item;
    (void)flags;
    return E_NOTIMPL;
}
static void *g_filter_vtbl[] = {
    (void *)filter_qi,      (void *)filter_addref,
    (void *)filter_release, (void *)filter_include,
    (void *)filter_flags,
};

/* Exported as CoCreateInstance by wrp64.def. */
HRESULT WINAPI wrp64_CoCreateInstance(
    const GUID *rclsid, IUnknown *outer, DWORD context, const GUID *riid,
    void **ppv)
{
    CoCreateInstanceFn real = real_co_create();
    HRESULT hr;
    static LONG failure_logs;
    static LONG first_call;

    if (!real)
        return E_NOTIMPL;
    if (InterlockedIncrement(&first_call) == 1)
        log_line("CoCreateInstance: first call reached the wrapper "
                 "(Explorer got past load and into COM)");
    ensure_hooks();

    hr = real(rclsid, outer, context, riid, ppv);
    if (hr == S_OK) {
        if (guid_eq(rclsid, &CLSID_SYS_TRAY))
            log_line("CoCreateInstance: SysTray created -- this "
                     "Explorer is trying to be the shell, not only a "
                     "folder window");
        if (guid_eq(riid, &IID_TASK_SCHEDULER) && ppv && *ppv) {
            /* Wrap so the Settings7 QI can be remapped to
             * Settings8; background thumbnail/search tasks in the
             * folder window go through this scheduler. */
            GenWrapper *w = gen_wrap(g_scheduler_vtbl,
                                     (IUnknown *)*ppv,
                                     &IID_TASK_SCHEDULER,
                                     GEN_SCHEDULER);
            if (w) {
                *ppv = w;
                log_line("CoCreateInstance: IShellTaskScheduler "
                         "wrapped (Settings7 QI remap armed)");
            }
        }
        return hr;
    }

    /* The folder-window-relevant retries explorer7 carries. */
    if (guid_eq(rclsid, &CLSID_REG_TREE_OPTIONS) &&
        guid_eq(riid, &IID_REG_TREE_OPTIONS_7)) {
        void *inner = NULL;
        HRESULT retry = real(rclsid, outer, context,
                             &IID_REG_TREE_OPTIONS_8, &inner);
        if (retry == S_OK && inner) {
            RegTreeWrapper *wrapper =
                (RegTreeWrapper *)calloc(1, sizeof(RegTreeWrapper));
            if (wrapper) {
                wrapper->vtbl = g_regtree_vtbl;
                wrapper->ref = 1;
                wrapper->inner = (IUnknown *)inner;
                *ppv = wrapper;
                log_line("CoCreateInstance: RegTreeOptions old IID "
                         "answered with the new IID behind our wrapper");
                return S_OK;
            }
            ((IUnknown *)inner)->lpVtbl->Release((IUnknown *)inner);
        }
        log_line("CoCreateInstance: RegTreeOptions retry failed "
                 "hr=0x%08lx",
                 (unsigned long)retry);
        return hr;
    }
    if (guid_eq(rclsid, &CLSID_USER_ASSIST) &&
        guid_eq(riid, &IID_USER_ASSIST_7)) {
        HRESULT retry = real(rclsid, outer, context, &IID_USER_ASSIST_10,
                             ppv);
        if (retry != S_OK)
            retry = real(rclsid, outer, context, &IID_USER_ASSIST_10B,
                         ppv);
        log_line("CoCreateInstance: UserAssist 7 IID answered with the "
                 "10 IID, hr=0x%08lx",
                 (unsigned long)retry);
        return retry == S_OK ? retry : hr;
    }
    if (guid_eq(riid, &IID_AUTHUI_LOGON_SOUND_7)) {
        HRESULT retry = real(rclsid, outer, context,
                             &IID_AUTHUI_LOGON_SOUND_10, ppv);
        log_line("CoCreateInstance: AuthUI logon sound 7 IID answered "
                 "with the 10 IID, hr=0x%08lx",
                 (unsigned long)retry);
        return retry == S_OK ? retry : hr;
    }
    if (guid_eq(rclsid, &CLSID_PERSONAL_START_MENU) &&
        guid_eq(riid, &IID_SHELL_ITEM_FILTER) && g_host_build >= 10074) {
        FilterObject *filter =
            (FilterObject *)calloc(1, sizeof(FilterObject));
        if (filter) {
            filter->vtbl = g_filter_vtbl;
            filter->ref = 1;
            *ppv = filter;
            log_line("CoCreateInstance: PersonalStartMenu filter "
                     "supplied locally (include-all)");
            return S_OK;
        }
    }

    if (guid_eq(riid, &IID_AUTO_DEST_LIST_OLD)) {
        void *inner = NULL;
        HRESULT retry = real(rclsid, outer, context,
                             &IID_AUTO_DEST_LIST_NEW, &inner);
        if (retry == S_OK && inner) {
            GenWrapper *w = gen_wrap(g_autodest_vtbl,
                                     (IUnknown *)inner,
                                     &IID_AUTO_DEST_LIST_OLD,
                                     GEN_PLAIN);
            if (w) {
                *ppv = w;
                log_line("CoCreateInstance: AutoDestinationList old "
                         "IID answered with the 10 IID behind our "
                         "wrapper (GetList argument inserted)");
                return S_OK;
            }
            ((IUnknown *)inner)->lpVtbl->Release((IUnknown *)inner);
        }
        log_line("CoCreateInstance: AutoDestinationList retry "
                 "failed hr=0x%08lx", (unsigned long)retry);
        return hr;
    }
    if (guid_eq(riid, &IID_CUSTOM_DEST_LIST_OLD)) {
        void *inner = NULL;
        HRESULT retry = real(rclsid, outer, context,
                             &IID_CUSTOM_DEST_LIST_NEW, &inner);
        if (retry != S_OK || !inner)
            retry = real(rclsid, outer, context,
                         &IID_CUSTOM_DEST_LIST_1507, &inner);
        if (retry == S_OK && inner) {
            GenWrapper *w = gen_wrap(g_customdest_vtbl,
                                     (IUnknown *)inner,
                                     &IID_CUSTOM_DEST_LIST_OLD,
                                     GEN_PLAIN);
            if (w) {
                *ppv = w;
                log_line("CoCreateInstance: CustomDestList old IID "
                         "answered with the 10/1507 IID behind our "
                         "wrapper");
                return S_OK;
            }
            ((IUnknown *)inner)->lpVtbl->Release((IUnknown *)inner);
        }
        log_line("CoCreateInstance: CustomDestList retry failed "
                 "hr=0x%08lx", (unsigned long)retry);
        return hr;
    }
    if (guid_eq(riid, &IID_SHELL_URL_OLD)) {
        void *inner = NULL;
        HRESULT retry = real(rclsid, outer, context,
                             &IID_SHELL_URL_NEW, &inner);
        if (retry == S_OK && inner) {
            GenWrapper *w = gen_wrap(g_shellurl_vtbl,
                                     (IUnknown *)inner,
                                     &IID_SHELL_URL_OLD, GEN_PLAIN);
            if (w) {
                *ppv = w;
                log_line("CoCreateInstance: ShellURL old IID "
                         "answered with the new IID behind our "
                         "wrapper");
                return S_OK;
            }
            ((IUnknown *)inner)->lpVtbl->Release((IUnknown *)inner);
        }
        log_line("CoCreateInstance: ShellURL retry failed "
                 "hr=0x%08lx", (unsigned long)retry);
        return hr;
    }

    if (InterlockedIncrement(&failure_logs) <= 100) {
        char clsid[64], iid[64];
        guid_text(rclsid, clsid, sizeof(clsid));
        guid_text(riid, iid, sizeof(iid));
        log_line("CoCreateInstance FAILED hr=0x%08lx clsid=%s iid=%s "
                 "context=0x%lx",
                 (unsigned long)hr, clsid, iid, (unsigned long)context);
    }
    return hr;
}

/* Exported as CoRegisterClassObject by wrp64.def. explorer7 wraps
 * the TrayNotify factory (tray/immersive); we only log and forward,
 * but a TrayNotify registration is a shell-mode attempt and is
 * logged as such. */
HRESULT WINAPI wrp64_CoRegisterClassObject(const GUID *rclsid,
                                           IUnknown *unknown,
                                           DWORD context, DWORD flags,
                                           DWORD *cookie)
{
    typedef HRESULT(WINAPI *RegisterFn)(const GUID *, IUnknown *,
                                        DWORD, DWORD, DWORD *);
    static RegisterFn real;
    static LONG logs;
    HRESULT hr;
    ensure_hooks();
    if (guid_eq(rclsid, &CLSID_TRAY_NOTIFY))
        log_line("CoRegisterClassObject: TrayNotify factory "
                 "registered -- this Explorer is trying to be the "
                 "shell (tray), not only a folder window");
    else if (InterlockedIncrement(&logs) <= 50) {
        char clsid[64];
        guid_text(rclsid, clsid, sizeof(clsid));
        log_line("CoRegisterClassObject: clsid=%s context=0x%lx "
                 "flags=0x%lx", clsid, (unsigned long)context,
                 (unsigned long)flags);
    }
    if (!real) {
        HMODULE ole32 = GetModuleHandleW(L"ole32.dll");
        if (!ole32)
            ole32 = LoadLibraryW(L"ole32.dll");
        if (ole32)
            real = (RegisterFn)(void *)GetProcAddress(
                ole32, "CoRegisterClassObject");
    }
    if (!real)
        return E_NOTIMPL;
    hr = real(rclsid, unknown, context, flags, cookie);
    if (hr != S_OK)
        log_line("CoRegisterClassObject FAILED hr=0x%08lx",
                 (unsigned long)hr);
    return hr;
}

/* Exported as CoRevokeClassObject by wrp64.def: log + forward. */
HRESULT WINAPI wrp64_CoRevokeClassObject(DWORD cookie)
{
    typedef HRESULT(WINAPI *RevokeFn)(DWORD);
    static RevokeFn real;
    if (!real) {
        HMODULE ole32 = GetModuleHandleW(L"ole32.dll");
        if (!ole32)
            ole32 = LoadLibraryW(L"ole32.dll");
        if (ole32)
            real = (RevokeFn)(void *)GetProcAddress(
                ole32, "CoRevokeClassObject");
    }
    if (!real)
        return E_NOTIMPL;
    return real(cookie);
}

/* Exported as SHOpenRegStream2W by wrp64.def. explorer7 replaces
 * this export too, but its SHOpenRegStream2WNEW body is in a
 * UTF-16 source file we could not read as plain text; rather than
 * guess a redirect, log the arguments (first 50) and forward, so
 * the log shows exactly which streams the old Explorer opens. */
void *WINAPI wrp64_SHOpenRegStream2W(HKEY key, LPCWSTR subkey,
                                     LPCWSTR value, DWORD mode)
{
    typedef void *(WINAPI *OpenStreamFn)(HKEY, LPCWSTR, LPCWSTR,
                                         DWORD);
    static OpenStreamFn real;
    static LONG logs;
    void *stream;
    ensure_hooks();
    if (InterlockedIncrement(&logs) <= 50)
        log_line("SHOpenRegStream2W: key=%p subkey=%ls value=%ls "
                 "mode=0x%lx", (void *)key,
                 subkey ? subkey : L"(null)",
                 value ? value : L"(null)", (unsigned long)mode);
    if (!real) {
        HMODULE shlwapi = GetModuleHandleW(L"shlwapi.dll");
        if (!shlwapi)
            shlwapi = LoadLibraryW(L"shlwapi.dll");
        if (shlwapi)
            real = (OpenStreamFn)(void *)GetProcAddress(
                shlwapi, "SHOpenRegStream2W");
    }
    if (!real)
        return NULL;
    stream = real(key, subkey, value, mode);
    if (!stream && InterlockedIncrement(&logs) <= 50)
        log_line("SHOpenRegStream2W: host returned NULL for "
                 "subkey=%ls value=%ls",
                 subkey ? subkey : L"(null)",
                 value ? value : L"(null)");
    return stream;
}

/* ------------------------------------------------------------------ */
/* Attach                                                              */
/* ------------------------------------------------------------------ */

void wrp64_resolve_ordinals(void);

BOOL WINAPI DllMain(HINSTANCE instance, DWORD reason, LPVOID reserved)
{
    if (reason == DLL_PROCESS_ATTACH) {
        WCHAR exe[MAX_PATH];
        WCHAR *slash;
        OSVERSIONINFOEXW host;

        g_self = instance;
        DisableThreadLibraryCalls(instance);
        InitializeCriticalSection(&g_log_lock);
        g_log_lock_ready = 1;

        if (GetModuleFileNameW(instance, g_dir, MAX_PATH) > 0) {
            slash = wcsrchr(g_dir, L'\\');
            if (slash)
                *slash = L'\0';
            wsprintfW(g_log_path, L"%s\\wrp64.log", g_dir);
        }
        {
            DWORD n = GetEnvironmentVariableW(L"WRP64_LOG", g_log_path2,
                                              MAX_PATH);
            if (n == 0 || n >= MAX_PATH) {
                /* No bar to pass the path (older bar, manual launch):
                 * default to the findable place ourselves,
                 * %LOCALAPPDATA%\Bevel95\wrp64-<era>.log. */
                WCHAR local[MAX_PATH];
                DWORD m = GetEnvironmentVariableW(L"LOCALAPPDATA", local,
                                                  MAX_PATH);
                g_log_path2[0] = L'\0';
                if (m > 0 && m < MAX_PATH - 64) {
                    WCHAR folder[MAX_PATH];
                    wsprintfW(folder, L"%s\\Bevel95", local);
                    CreateDirectoryW(folder, NULL);
                    detect_era();
                    wsprintfW(g_log_path2, L"%s\\wrp64-%s.log", folder,
                              g_era == ERA_VISTA ? L"vista" : L"win7");
                }
            }
        }
        /* First line, before anything else can fall: proves DllMain
         * ran and creates both log files even if the next step dies. */
        log_line("frontier: DllMain PROCESS_ATTACH entered; logs: "
                 "%ls and %ls",
                 g_log_path,
                 g_log_path2[0] ? g_log_path2 : L"(WRP64_LOG unset)");
        install_exception_filter();
        detect_era();

        memset(&host, 0, sizeof(host));
        host.dwOSVersionInfoSize = sizeof(host);
        {
            HMODULE ntdll = GetModuleHandleW(L"ntdll.dll");
            if (ntdll)
                g_real_rtl_get_version = (RtlGetVersionFn)(void *)GetProcAddress(
                    ntdll, "RtlGetVersion");
        }
        if (g_real_rtl_get_version &&
            g_real_rtl_get_version(&host) >= 0) {
            g_host_major = host.dwMajorVersion;
            g_host_minor = host.dwMinorVersion;
            g_host_build = host.dwBuildNumber;
        }

        exe[0] = L'\0';
        GetModuleFileNameW(NULL, exe, MAX_PATH);
        log_line("attach: wrp64.dll loaded into %ls", exe);
        log_line("attach: command line: %ls", GetCommandLineW());
        log_line("attach: host Windows %lu.%lu build %lu; era %s; "
                 "wrapper folder %ls",
                 (unsigned long)g_host_major,
                 (unsigned long)g_host_minor,
                 (unsigned long)g_host_build, era_name(), g_dir);

        /* Frontier (2026-12-23): theme load (uxtheme LoaderLoadTheme)
         * and theme IAT hooks no longer run inside DllMain -- loading
         * a theme under the loader lock is a named suspect in the
         * win7 Explorer dying before its first CoCreateInstance.
         * ensure_hooks (InitProcessPriv/WinListInit/CoCreateInstance,
         * outside the lock) loads it. Each attach step is logged. */
        ensure_obsolete_atom("DllMain attach");
        log_mapped_modules();
        install_dll_notification();
        log_line("frontier: attach step resolve_ordinals begin");
        wrp64_resolve_ordinals();
        log_line("frontier: attach step patch_shunimpl begin");
        patch_shunimpl();
        log_line("frontier: attach step version_hooks begin");
        install_version_hooks();
        log_line("attach: hooks done (shunimpl=%d theme=deferred amap=%d); "
                 "Explorer code runs next",
                 g_shunimpl_state, g_amap_state);
    } else if (reason == DLL_PROCESS_DETACH && !reserved) {
        /* reserved != NULL is process termination: no file IO then. */
        log_line("detach: wrp64.dll unloading (Explorer delegating "
                 "and exiting, or FreeLibrary)");
    }
    return TRUE;
}

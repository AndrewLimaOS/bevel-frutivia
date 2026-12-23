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
 * Build (mingw-w64, from this folder):
 *   x86_64-w64-mingw32-gcc -O2 -Wall -Wextra -shared -o wrp64.dll \
 *       wrp64.c wrp64_ordinals.c wrp64.def -luser32 -lgdi32
 * Check exports with: x86_64-w64-mingw32-objdump -p wrp64.dll
 */
#include <windows.h>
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
static WCHAR g_dir[MAX_PATH]; /* folder holding wrp64.dll / explorer.exe */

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
    if (g_log_path[0]) {
        HANDLE h = CreateFileW(g_log_path, FILE_APPEND_DATA,
                               FILE_SHARE_READ | FILE_SHARE_WRITE, NULL,
                               OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
        if (h != INVALID_HANDLE_VALUE) {
            LARGE_INTEGER size;
            DWORD written;
            /* Keep the log bounded: past 1 MiB it starts over, named. */
            if (GetFileSizeEx(h, &size) && size.QuadPart > 1024 * 1024) {
                CloseHandle(h);
                h = CreateFileW(g_log_path, GENERIC_WRITE,
                                FILE_SHARE_READ | FILE_SHARE_WRITE, NULL,
                                CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
                if (h != INVALID_HANDLE_VALUE) {
                    const char *note = "wrp64.log rotated at 1 MiB\r\n";
                    WriteFile(h, note, (DWORD)strlen(note), &written, NULL);
                }
            }
            if (h != INVALID_HANDLE_VALUE) {
                WriteFile(h, line, (DWORD)n, &written, NULL);
                CloseHandle(h);
            }
        }
    }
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
        log_line("hook shunimpl: installed (DllMain neutralised at %p)",
                 (void *)at);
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

/* Points every IAT slot of `module` importing `func` (from `dll`, or
 * any DLL when dll is NULL) at `replacement`. Returns slots patched. */
static int patch_iat(HMODULE module, const char *dll, const char *func,
                     void *replacement)
{
    IMAGE_DOS_HEADER *dos;
    IMAGE_NT_HEADERS *nt;
    IMAGE_IMPORT_DESCRIPTOR *desc;
    DWORD import_rva;
    int patched = 0;

    if (!module)
        return 0;
    dos = (IMAGE_DOS_HEADER *)module;
    if (dos->e_magic != IMAGE_DOS_SIGNATURE)
        return 0;
    nt = (IMAGE_NT_HEADERS *)((unsigned char *)module + dos->e_lfanew);
    if (nt->Signature != IMAGE_NT_SIGNATURE)
        return 0;
    import_rva = nt->OptionalHeader
                     .DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT]
                     .VirtualAddress;
    if (!import_rva)
        return 0;
    desc = (IMAGE_IMPORT_DESCRIPTOR *)((unsigned char *)module + import_rva);
    for (; desc->Name; desc++) {
        const char *name = (const char *)module + desc->Name;
        IMAGE_THUNK_DATA *ilt, *iat;
        if (dll && _stricmp(name, dll) != 0)
            continue;
        if (!desc->OriginalFirstThunk)
            continue; /* no lookup table: names cannot be read safely */
        ilt = (IMAGE_THUNK_DATA *)((unsigned char *)module +
                                   desc->OriginalFirstThunk);
        iat = (IMAGE_THUNK_DATA *)((unsigned char *)module +
                                   desc->FirstThunk);
        for (; ilt->u1.AddressOfData; ilt++, iat++) {
            IMAGE_IMPORT_BY_NAME *by_name;
            DWORD old;
            if (ilt->u1.Ordinal & IMAGE_ORDINAL_FLAG)
                continue;
            by_name = (IMAGE_IMPORT_BY_NAME *)((unsigned char *)module +
                                               ilt->u1.AddressOfData);
            if (strcmp((const char *)by_name->Name, func) != 0)
                continue;
            if ((void *)iat->u1.Function == replacement)
                continue;
            if (VirtualProtect(&iat->u1.Function, sizeof(void *),
                               PAGE_READWRITE, &old)) {
                iat->u1.Function = (ULONG_PTR)replacement;
                VirtualProtect(&iat->u1.Function, sizeof(void *), old,
                               &old);
                patched++;
            }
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
    patch_uxtheme_amap(uxtheme);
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
    hr = get_defaults(path, color, MAX_PATH, size, MAX_PATH);
    if (hr != S_OK) {
        g_theme_state = 2;
        log_line("hook theme: FAILED, GetThemeDefaults hr=0x%08lx for "
                 "%ls; host theme stays",
                 (unsigned long)hr, path);
        return;
    }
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
};
static HMODULE g_theme_patched[16];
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
        if (g_theme_patched_count < 16)
            g_theme_patched[g_theme_patched_count++] = module;
        log_line("hook theme: %ls IAT OpenThemeData* -> local aero "
                 "(%d slot(s))",
                 g_theme_modules[i] ? g_theme_modules[i]
                                    : L"explorer.exe",
                 slots);
    }
}

/* Retried from entry points the old Explorer reaches early, so hooks
 * that need a module loaded after our attach still land. */
static void ensure_hooks(void)
{
    patch_shunimpl();
    load_local_theme();
    install_theme_iat_hooks();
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
    (void)unused; (void)unused2; (void)unused3;
    ensure_hooks();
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
    log_line("InitProcessPriv: host dui70 called with five arguments, "
             "hr=0x%08lx",
             (unsigned long)hr);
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

        wrp64_resolve_ordinals();
        patch_shunimpl();
        install_version_hooks();
        load_local_theme();
        install_theme_iat_hooks();
        log_line("attach: hooks done (shunimpl=%d theme=%d amap=%d); "
                 "Explorer code runs next",
                 g_shunimpl_state, g_theme_state, g_amap_state);
    } else if (reason == DLL_PROCESS_DETACH && !reserved) {
        /* reserved != NULL is process termination: no file IO then. */
        log_line("detach: wrp64.dll unloading (Explorer delegating "
                 "and exiting, or FreeLibrary)");
    }
    return TRUE;
}

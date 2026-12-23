/* Ordinal exports of wrp64.dll: generated from the Vista/7 explorer.exe
 * import tables (2026-12-22). Each stub jumps to the same ordinal in
 * the real system DLL, resolved once in DllMain; signatures are the
 * originals', untouched. The ordinals whose signature or semantics
 * changed after Windows 7 (110/111, 176, 559, 571) are implemented in
 * wrp64.c instead and are not forwarded here. An ordinal the host no
 * longer exports is logged by name and answered E_NOTIMPL, never a
 * jump to NULL.
 *
 * 2026-12-23: BROWSEUI is not LoadLibrary'd during DllMain any more.
 * Loading a shell DLL under the loader lock is a classic
 * 0xC0000142/deadlock cause and a named suspect in the fallback on
 * the owner's PC; SHLWAPI (already pulled in by the export
 * forwarders) still resolves at attach. Unresolved ordinals keep
 * their E_NOTIMPL stub and are re-resolved from ensure_hooks --
 * outside the loader lock -- by wrp64_reresolve_ordinals(), which
 * rewrites targets[] in place; the stubs jump through it. */
#include <windows.h>

static FARPROC targets[1024];

void wrp64_log_unresolved(const char *dll, int ordinal);
void wrp64_log_unresolved_called(int ordinal);
void wrp64_log_reresolved(const char *dll, int ordinal);

/* Fallbacks for ordinals the host DLL no longer exports: named in
 * the log at resolve time and again if actually called, answered
 * E_NOTIMPL -- the old code left the target NULL and the first call
 * jumped to address zero. One stub per ordinal so the call log can
 * name it; an unresolved ordinal nobody calls is only noise in the
 * resolve log, not the cause of a fall. */
static DWORD WINAPI unresolved_2(void) { wrp64_log_unresolved_called(2); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_8(void) { wrp64_log_unresolved_called(8); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_9(void) { wrp64_log_unresolved_called(9); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_10(void) { wrp64_log_unresolved_called(10); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_12(void) { wrp64_log_unresolved_called(12); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_16(void) { wrp64_log_unresolved_called(16); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_24(void) { wrp64_log_unresolved_called(24); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_118(void) { wrp64_log_unresolved_called(118); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_135(void) { wrp64_log_unresolved_called(135); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_154(void) { wrp64_log_unresolved_called(154); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_156(void) { wrp64_log_unresolved_called(156); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_157(void) { wrp64_log_unresolved_called(157); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_158(void) { wrp64_log_unresolved_called(158); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_163(void) { wrp64_log_unresolved_called(163); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_164(void) { wrp64_log_unresolved_called(164); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_165(void) { wrp64_log_unresolved_called(165); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_168(void) { wrp64_log_unresolved_called(168); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_171(void) { wrp64_log_unresolved_called(171); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_172(void) { wrp64_log_unresolved_called(172); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_174(void) { wrp64_log_unresolved_called(174); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_175(void) { wrp64_log_unresolved_called(175); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_177(void) { wrp64_log_unresolved_called(177); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_178(void) { wrp64_log_unresolved_called(178); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_184(void) { wrp64_log_unresolved_called(184); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_192(void) { wrp64_log_unresolved_called(192); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_193(void) { wrp64_log_unresolved_called(193); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_194(void) { wrp64_log_unresolved_called(194); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_197(void) { wrp64_log_unresolved_called(197); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_199(void) { wrp64_log_unresolved_called(199); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_204(void) { wrp64_log_unresolved_called(204); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_212(void) { wrp64_log_unresolved_called(212); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_213(void) { wrp64_log_unresolved_called(213); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_215(void) { wrp64_log_unresolved_called(215); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_217(void) { wrp64_log_unresolved_called(217); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_219(void) { wrp64_log_unresolved_called(219); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_225(void) { wrp64_log_unresolved_called(225); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_236(void) { wrp64_log_unresolved_called(236); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_237(void) { wrp64_log_unresolved_called(237); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_240(void) { wrp64_log_unresolved_called(240); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_256(void) { wrp64_log_unresolved_called(256); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_270(void) { wrp64_log_unresolved_called(270); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_278(void) { wrp64_log_unresolved_called(278); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_279(void) { wrp64_log_unresolved_called(279); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_292(void) { wrp64_log_unresolved_called(292); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_348(void) { wrp64_log_unresolved_called(348); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_388(void) { wrp64_log_unresolved_called(388); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_413(void) { wrp64_log_unresolved_called(413); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_433(void) { wrp64_log_unresolved_called(433); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_437(void) { wrp64_log_unresolved_called(437); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_439(void) { wrp64_log_unresolved_called(439); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_460(void) { wrp64_log_unresolved_called(460); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_467(void) { wrp64_log_unresolved_called(467); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_476(void) { wrp64_log_unresolved_called(476); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_478(void) { wrp64_log_unresolved_called(478); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_479(void) { wrp64_log_unresolved_called(479); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_484(void) { wrp64_log_unresolved_called(484); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_487(void) { wrp64_log_unresolved_called(487); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_502(void) { wrp64_log_unresolved_called(502); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_503(void) { wrp64_log_unresolved_called(503); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_509(void) { wrp64_log_unresolved_called(509); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_510(void) { wrp64_log_unresolved_called(510); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_512(void) { wrp64_log_unresolved_called(512); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_513(void) { wrp64_log_unresolved_called(513); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_548(void) { wrp64_log_unresolved_called(548); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_560(void) { wrp64_log_unresolved_called(560); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_618(void) { wrp64_log_unresolved_called(618); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_628(void) { wrp64_log_unresolved_called(628); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_629(void) { wrp64_log_unresolved_called(629); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_630(void) { wrp64_log_unresolved_called(630); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_631(void) { wrp64_log_unresolved_called(631); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_632(void) { wrp64_log_unresolved_called(632); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_635(void) { wrp64_log_unresolved_called(635); return (DWORD)0x80004001; }
static DWORD WINAPI unresolved_639(void) { wrp64_log_unresolved_called(639); return (DWORD)0x80004001; }

static struct {
    const char *dll;
    int ordinal;
    FARPROC fallback;
} unresolved[80];
static int unresolved_count;
static int reresolve_attempts;

static FARPROC resolve(const char *dll, int ordinal, FARPROC fallback,
                       int allow_load)
{
    HMODULE module = GetModuleHandleA(dll);
    FARPROC target;
    if (!module && allow_load)
        module = LoadLibraryA(dll);
    target = module ? GetProcAddress(module, MAKEINTRESOURCEA(ordinal))
                    : NULL;
    if (!target) {
        wrp64_log_unresolved(dll, ordinal);
        if (unresolved_count < 80) {
            unresolved[unresolved_count].dll = dll;
            unresolved[unresolved_count].ordinal = ordinal;
            unresolved[unresolved_count].fallback = fallback;
            unresolved_count++;
        }
        return fallback;
    }
    return target;
}

/* Called from ensure_hooks, outside the loader lock: LoadLibrary is
 * allowed here. Gives up after 20 attempts so a genuinely absent
 * ordinal does not cost a LoadLibrary on every CoCreateInstance. */
void wrp64_reresolve_ordinals(void)
{
    int i = 0;
    if (unresolved_count == 0 || reresolve_attempts >= 20)
        return;
    reresolve_attempts++;
    while (i < unresolved_count) {
        HMODULE module = GetModuleHandleA(unresolved[i].dll);
        FARPROC target;
        if (!module)
            module = LoadLibraryA(unresolved[i].dll);
        target = module ? GetProcAddress(
                              module,
                              MAKEINTRESOURCEA(unresolved[i].ordinal))
                        : NULL;
        if (target) {
            targets[unresolved[i].ordinal] = target;
            wrp64_log_reresolved(unresolved[i].dll,
                                 unresolved[i].ordinal);
            unresolved[i] = unresolved[--unresolved_count];
        } else {
            i++;
        }
    }
}

void wrp64_resolve_ordinals(void)
{
    targets[2] = resolve("SHLWAPI.dll", 2, (FARPROC)(void *)unresolved_2, 1);
    targets[8] = resolve("SHLWAPI.dll", 8, (FARPROC)(void *)unresolved_8, 1);
    targets[9] = resolve("SHLWAPI.dll", 9, (FARPROC)(void *)unresolved_9, 1);
    targets[10] = resolve("SHLWAPI.dll", 10, (FARPROC)(void *)unresolved_10, 1);
    targets[12] = resolve("SHLWAPI.dll", 12, (FARPROC)(void *)unresolved_12, 1);
    targets[16] = resolve("SHLWAPI.dll", 16, (FARPROC)(void *)unresolved_16, 1);
    targets[24] = resolve("SHLWAPI.dll", 24, (FARPROC)(void *)unresolved_24, 1);
    targets[118] = resolve("BROWSEUI.dll", 118, (FARPROC)(void *)unresolved_118, 0);
    targets[135] = resolve("BROWSEUI.dll", 135, (FARPROC)(void *)unresolved_135, 0);
    targets[154] = resolve("SHLWAPI.dll", 154, (FARPROC)(void *)unresolved_154, 1);
    targets[156] = resolve("SHLWAPI.dll", 156, (FARPROC)(void *)unresolved_156, 1);
    targets[157] = resolve("SHLWAPI.dll", 157, (FARPROC)(void *)unresolved_157, 1);
    targets[158] = resolve("SHLWAPI.dll", 158, (FARPROC)(void *)unresolved_158, 1);
    targets[163] = resolve("SHLWAPI.dll", 163, (FARPROC)(void *)unresolved_163, 1);
    targets[164] = resolve("SHLWAPI.dll", 164, (FARPROC)(void *)unresolved_164, 1);
    targets[165] = resolve("SHLWAPI.dll", 165, (FARPROC)(void *)unresolved_165, 1);
    targets[168] = resolve("SHLWAPI.dll", 168, (FARPROC)(void *)unresolved_168, 1);
    targets[171] = resolve("SHLWAPI.dll", 171, (FARPROC)(void *)unresolved_171, 1);
    targets[172] = resolve("SHLWAPI.dll", 172, (FARPROC)(void *)unresolved_172, 1);
    targets[174] = resolve("SHLWAPI.dll", 174, (FARPROC)(void *)unresolved_174, 1);
    targets[175] = resolve("SHLWAPI.dll", 175, (FARPROC)(void *)unresolved_175, 1);
    targets[177] = resolve("SHLWAPI.dll", 177, (FARPROC)(void *)unresolved_177, 1);
    targets[178] = resolve("SHLWAPI.dll", 178, (FARPROC)(void *)unresolved_178, 1);
    targets[184] = resolve("SHLWAPI.dll", 184, (FARPROC)(void *)unresolved_184, 1);
    targets[192] = resolve("SHLWAPI.dll", 192, (FARPROC)(void *)unresolved_192, 1);
    targets[193] = resolve("SHLWAPI.dll", 193, (FARPROC)(void *)unresolved_193, 1);
    targets[194] = resolve("SHLWAPI.dll", 194, (FARPROC)(void *)unresolved_194, 1);
    targets[197] = resolve("SHLWAPI.dll", 197, (FARPROC)(void *)unresolved_197, 1);
    targets[199] = resolve("SHLWAPI.dll", 199, (FARPROC)(void *)unresolved_199, 1);
    targets[204] = resolve("SHLWAPI.dll", 204, (FARPROC)(void *)unresolved_204, 1);
    targets[212] = resolve("SHLWAPI.dll", 212, (FARPROC)(void *)unresolved_212, 1);
    targets[213] = resolve("SHLWAPI.dll", 213, (FARPROC)(void *)unresolved_213, 1);
    targets[215] = resolve("SHLWAPI.dll", 215, (FARPROC)(void *)unresolved_215, 1);
    targets[217] = resolve("SHLWAPI.dll", 217, (FARPROC)(void *)unresolved_217, 1);
    targets[219] = resolve("SHLWAPI.dll", 219, (FARPROC)(void *)unresolved_219, 1);
    targets[225] = resolve("SHLWAPI.dll", 225, (FARPROC)(void *)unresolved_225, 1);
    targets[236] = resolve("SHLWAPI.dll", 236, (FARPROC)(void *)unresolved_236, 1);
    targets[237] = resolve("SHLWAPI.dll", 237, (FARPROC)(void *)unresolved_237, 1);
    targets[240] = resolve("SHLWAPI.dll", 240, (FARPROC)(void *)unresolved_240, 1);
    targets[256] = resolve("SHLWAPI.dll", 256, (FARPROC)(void *)unresolved_256, 1);
    targets[270] = resolve("SHLWAPI.dll", 270, (FARPROC)(void *)unresolved_270, 1);
    targets[278] = resolve("SHLWAPI.dll", 278, (FARPROC)(void *)unresolved_278, 1);
    targets[279] = resolve("SHLWAPI.dll", 279, (FARPROC)(void *)unresolved_279, 1);
    targets[292] = resolve("SHLWAPI.dll", 292, (FARPROC)(void *)unresolved_292, 1);
    targets[348] = resolve("SHLWAPI.dll", 348, (FARPROC)(void *)unresolved_348, 1);
    targets[388] = resolve("SHLWAPI.dll", 388, (FARPROC)(void *)unresolved_388, 1);
    targets[413] = resolve("SHLWAPI.dll", 413, (FARPROC)(void *)unresolved_413, 1);
    targets[433] = resolve("SHLWAPI.dll", 433, (FARPROC)(void *)unresolved_433, 1);
    targets[437] = resolve("SHLWAPI.dll", 437, (FARPROC)(void *)unresolved_437, 1);
    targets[439] = resolve("SHLWAPI.dll", 439, (FARPROC)(void *)unresolved_439, 1);
    targets[460] = resolve("SHLWAPI.dll", 460, (FARPROC)(void *)unresolved_460, 1);
    targets[467] = resolve("SHLWAPI.dll", 467, (FARPROC)(void *)unresolved_467, 1);
    targets[476] = resolve("SHLWAPI.dll", 476, (FARPROC)(void *)unresolved_476, 1);
    targets[478] = resolve("SHLWAPI.dll", 478, (FARPROC)(void *)unresolved_478, 1);
    targets[479] = resolve("SHLWAPI.dll", 479, (FARPROC)(void *)unresolved_479, 1);
    targets[484] = resolve("SHLWAPI.dll", 484, (FARPROC)(void *)unresolved_484, 1);
    targets[487] = resolve("SHLWAPI.dll", 487, (FARPROC)(void *)unresolved_487, 1);
    targets[502] = resolve("SHLWAPI.dll", 502, (FARPROC)(void *)unresolved_502, 1);
    targets[503] = resolve("SHLWAPI.dll", 503, (FARPROC)(void *)unresolved_503, 1);
    targets[509] = resolve("SHLWAPI.dll", 509, (FARPROC)(void *)unresolved_509, 1);
    targets[510] = resolve("SHLWAPI.dll", 510, (FARPROC)(void *)unresolved_510, 1);
    targets[512] = resolve("SHLWAPI.dll", 512, (FARPROC)(void *)unresolved_512, 1);
    targets[513] = resolve("SHLWAPI.dll", 513, (FARPROC)(void *)unresolved_513, 1);
    targets[548] = resolve("SHLWAPI.dll", 548, (FARPROC)(void *)unresolved_548, 1);
    targets[560] = resolve("SHLWAPI.dll", 560, (FARPROC)(void *)unresolved_560, 1);
    targets[618] = resolve("SHLWAPI.dll", 618, (FARPROC)(void *)unresolved_618, 1);
    targets[628] = resolve("SHLWAPI.dll", 628, (FARPROC)(void *)unresolved_628, 1);
    targets[629] = resolve("SHLWAPI.dll", 629, (FARPROC)(void *)unresolved_629, 1);
    targets[630] = resolve("SHLWAPI.dll", 630, (FARPROC)(void *)unresolved_630, 1);
    targets[631] = resolve("SHLWAPI.dll", 631, (FARPROC)(void *)unresolved_631, 1);
    targets[632] = resolve("SHLWAPI.dll", 632, (FARPROC)(void *)unresolved_632, 1);
    targets[635] = resolve("SHLWAPI.dll", 635, (FARPROC)(void *)unresolved_635, 1);
    targets[639] = resolve("SHLWAPI.dll", 639, (FARPROC)(void *)unresolved_639, 1);
}

__declspec(dllexport) void SHLWAPI_2(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[2])); }
__declspec(dllexport) void SHLWAPI_8(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[8])); }
__declspec(dllexport) void SHLWAPI_9(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[9])); }
__declspec(dllexport) void SHLWAPI_10(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[10])); }
__declspec(dllexport) void SHLWAPI_12(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[12])); }
__declspec(dllexport) void SHLWAPI_16(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[16])); }
__declspec(dllexport) void SHLWAPI_24(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[24])); }
__declspec(dllexport) void BROWSEUI_118(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[118])); }
__declspec(dllexport) void BROWSEUI_135(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[135])); }
__declspec(dllexport) void SHLWAPI_154(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[154])); }
__declspec(dllexport) void SHLWAPI_156(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[156])); }
__declspec(dllexport) void SHLWAPI_157(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[157])); }
__declspec(dllexport) void SHLWAPI_158(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[158])); }
__declspec(dllexport) void SHLWAPI_163(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[163])); }
__declspec(dllexport) void SHLWAPI_164(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[164])); }
__declspec(dllexport) void SHLWAPI_165(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[165])); }
__declspec(dllexport) void SHLWAPI_168(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[168])); }
__declspec(dllexport) void SHLWAPI_171(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[171])); }
__declspec(dllexport) void SHLWAPI_172(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[172])); }
__declspec(dllexport) void SHLWAPI_174(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[174])); }
__declspec(dllexport) void SHLWAPI_175(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[175])); }
__declspec(dllexport) void SHLWAPI_177(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[177])); }
__declspec(dllexport) void SHLWAPI_178(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[178])); }
__declspec(dllexport) void SHLWAPI_184(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[184])); }
__declspec(dllexport) void SHLWAPI_192(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[192])); }
__declspec(dllexport) void SHLWAPI_193(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[193])); }
__declspec(dllexport) void SHLWAPI_194(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[194])); }
__declspec(dllexport) void SHLWAPI_197(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[197])); }
__declspec(dllexport) void SHLWAPI_199(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[199])); }
__declspec(dllexport) void SHLWAPI_204(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[204])); }
__declspec(dllexport) void SHLWAPI_212(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[212])); }
__declspec(dllexport) void SHLWAPI_213(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[213])); }
__declspec(dllexport) void SHLWAPI_215(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[215])); }
__declspec(dllexport) void SHLWAPI_217(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[217])); }
__declspec(dllexport) void SHLWAPI_219(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[219])); }
__declspec(dllexport) void SHLWAPI_225(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[225])); }
__declspec(dllexport) void SHLWAPI_236(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[236])); }
__declspec(dllexport) void SHLWAPI_237(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[237])); }
__declspec(dllexport) void SHLWAPI_240(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[240])); }
__declspec(dllexport) void SHLWAPI_256(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[256])); }
__declspec(dllexport) void SHLWAPI_270(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[270])); }
__declspec(dllexport) void SHLWAPI_278(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[278])); }
__declspec(dllexport) void SHLWAPI_279(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[279])); }
__declspec(dllexport) void SHLWAPI_292(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[292])); }
__declspec(dllexport) void SHLWAPI_348(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[348])); }
__declspec(dllexport) void SHLWAPI_388(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[388])); }
__declspec(dllexport) void SHLWAPI_413(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[413])); }
__declspec(dllexport) void SHLWAPI_433(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[433])); }
__declspec(dllexport) void SHLWAPI_437(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[437])); }
__declspec(dllexport) void SHLWAPI_439(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[439])); }
__declspec(dllexport) void SHLWAPI_460(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[460])); }
__declspec(dllexport) void SHLWAPI_467(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[467])); }
__declspec(dllexport) void SHLWAPI_476(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[476])); }
__declspec(dllexport) void SHLWAPI_478(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[478])); }
__declspec(dllexport) void SHLWAPI_479(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[479])); }
__declspec(dllexport) void SHLWAPI_484(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[484])); }
__declspec(dllexport) void SHLWAPI_487(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[487])); }
__declspec(dllexport) void SHLWAPI_502(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[502])); }
__declspec(dllexport) void SHLWAPI_503(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[503])); }
__declspec(dllexport) void SHLWAPI_509(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[509])); }
__declspec(dllexport) void SHLWAPI_510(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[510])); }
__declspec(dllexport) void SHLWAPI_512(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[512])); }
__declspec(dllexport) void SHLWAPI_513(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[513])); }
__declspec(dllexport) void SHLWAPI_548(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[548])); }
__declspec(dllexport) void SHLWAPI_560(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[560])); }
__declspec(dllexport) void SHLWAPI_618(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[618])); }
__declspec(dllexport) void SHLWAPI_628(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[628])); }
__declspec(dllexport) void SHLWAPI_629(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[629])); }
__declspec(dllexport) void SHLWAPI_630(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[630])); }
__declspec(dllexport) void SHLWAPI_631(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[631])); }
__declspec(dllexport) void SHLWAPI_632(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[632])); }
__declspec(dllexport) void SHLWAPI_635(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[635])); }
__declspec(dllexport) void SHLWAPI_639(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[639])); }

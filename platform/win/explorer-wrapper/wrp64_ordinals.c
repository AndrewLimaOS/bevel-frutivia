/* Ordinal exports of wrp64.dll: generated from the Vista/7 explorer.exe
 * import tables (2026-12-22). Each stub jumps to the same ordinal in
 * the real system DLL, resolved once in DllMain; signatures are the
 * originals', untouched. */
#include <windows.h>

static FARPROC targets[1024];

void wrp64_resolve_ordinals(void)
{
    targets[2] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(2));
    targets[8] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(8));
    targets[9] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(9));
    targets[10] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(10));
    targets[12] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(12));
    targets[16] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(16));
    targets[24] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(24));
    targets[110] = GetProcAddress(LoadLibraryA("EXPLORERFRAME.dll"), MAKEINTRESOURCEA(110));
    targets[111] = GetProcAddress(LoadLibraryA("EXPLORERFRAME.dll"), MAKEINTRESOURCEA(111));
    targets[118] = GetProcAddress(LoadLibraryA("BROWSEUI.dll"), MAKEINTRESOURCEA(118));
    targets[135] = GetProcAddress(LoadLibraryA("BROWSEUI.dll"), MAKEINTRESOURCEA(135));
    targets[154] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(154));
    targets[156] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(156));
    targets[157] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(157));
    targets[158] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(158));
    targets[163] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(163));
    targets[164] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(164));
    targets[165] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(165));
    targets[168] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(168));
    targets[171] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(171));
    targets[172] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(172));
    targets[174] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(174));
    targets[175] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(175));
    targets[176] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(176));
    targets[177] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(177));
    targets[178] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(178));
    targets[184] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(184));
    targets[192] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(192));
    targets[193] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(193));
    targets[194] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(194));
    targets[197] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(197));
    targets[199] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(199));
    targets[204] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(204));
    targets[212] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(212));
    targets[213] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(213));
    targets[215] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(215));
    targets[217] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(217));
    targets[219] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(219));
    targets[225] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(225));
    targets[236] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(236));
    targets[237] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(237));
    targets[240] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(240));
    targets[256] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(256));
    targets[270] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(270));
    targets[278] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(278));
    targets[279] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(279));
    targets[292] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(292));
    targets[348] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(348));
    targets[388] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(388));
    targets[413] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(413));
    targets[433] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(433));
    targets[437] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(437));
    targets[439] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(439));
    targets[460] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(460));
    targets[467] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(467));
    targets[476] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(476));
    targets[478] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(478));
    targets[479] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(479));
    targets[484] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(484));
    targets[487] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(487));
    targets[502] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(502));
    targets[503] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(503));
    targets[509] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(509));
    targets[510] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(510));
    targets[512] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(512));
    targets[513] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(513));
    targets[548] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(548));
    targets[559] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(559));
    targets[560] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(560));
    targets[571] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(571));
    targets[618] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(618));
    targets[628] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(628));
    targets[629] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(629));
    targets[630] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(630));
    targets[631] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(631));
    targets[632] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(632));
    targets[635] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(635));
    targets[639] = GetProcAddress(LoadLibraryA("SHLWAPI.dll"), MAKEINTRESOURCEA(639));
}

__declspec(dllexport) void SHLWAPI_2(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[2])); }
__declspec(dllexport) void SHLWAPI_8(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[8])); }
__declspec(dllexport) void SHLWAPI_9(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[9])); }
__declspec(dllexport) void SHLWAPI_10(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[10])); }
__declspec(dllexport) void SHLWAPI_12(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[12])); }
__declspec(dllexport) void SHLWAPI_16(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[16])); }
__declspec(dllexport) void SHLWAPI_24(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[24])); }
__declspec(dllexport) void EXPLORERFRAME_110(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[110])); }
__declspec(dllexport) void EXPLORERFRAME_111(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[111])); }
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
__declspec(dllexport) void SHLWAPI_176(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[176])); }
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
__declspec(dllexport) void SHLWAPI_559(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[559])); }
__declspec(dllexport) void SHLWAPI_560(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[560])); }
__declspec(dllexport) void SHLWAPI_571(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[571])); }
__declspec(dllexport) void SHLWAPI_618(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[618])); }
__declspec(dllexport) void SHLWAPI_628(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[628])); }
__declspec(dllexport) void SHLWAPI_629(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[629])); }
__declspec(dllexport) void SHLWAPI_630(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[630])); }
__declspec(dllexport) void SHLWAPI_631(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[631])); }
__declspec(dllexport) void SHLWAPI_632(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[632])); }
__declspec(dllexport) void SHLWAPI_635(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[635])); }
__declspec(dllexport) void SHLWAPI_639(void) { __asm__ volatile ("jmp *%0" :: "r" (targets[639])); }

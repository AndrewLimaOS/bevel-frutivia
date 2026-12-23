#!/usr/bin/env python3
"""Extract a person's own era asset pack from their own Windows installation media.

USE THE BEST EDITIONS -- THE TESTED ONES (Athrio, 2026-12-21). For perfect
fidelity the ISO of each era must be the best official edition, the ones this
extractor was tested against:
  Windows 3.11 for Workgroups, Windows 95 OSR 2.5, Windows 98 Second Edition,
  Windows 2000 Professional SP4, Windows XP Professional SP3 (x86),
  Windows Vista Ultimate SP2 x64, Windows 7 Ultimate SP1 x64.
Other editions may build only a partial pack (missing files are named).
Para fidelidade perfeita, use as melhores edições, as testadas acima; outras
edições podem montar só um pacote parcial.

Athrio's decision (2026-12-16): an era's wallpaper, sounds, icons and cursors come
from the owner's own ISO, extracted locally into the pack the program reads
(`<data folder>/assets/<era>/`, the contract in core/src/era_assets.rs). Nothing
extracted is ever committed or shipped; this script, the expected file lists below
and the hashes are all the repository carries.

Integrity, as ordered: the ISO is opened read-only and never written; its SHA-256
is taken before and after extraction and must be identical (and match
--hashes when given, e.g. isos-sha256.txt beside the media). Each asset is written
byte for byte as the original file on the medium: where the medium stores it
compressed (XP's and 98's LZX cabinets, 95's Quantum cabinets, 3.1's KWAJ files),
the stored form is decompressed to the original bytes -- the container is not the
asset -- and never recompressed, transcoded, resized or resampled. Icons and the
XP link cursor live only as resources inside shell32/user32/explorer: the .ico /
.cur written is the resource group's own header with each image's bytes copied
untouched (the container Windows itself assembles when it loads them); nothing is
redrawn. Any other conversion happens in memory at runtime only. The pack's
manifest.txt records the source ISO's name and SHA-256 and every file's SHA-256;
the loader verifies a file's fingerprint before using it.

Containers, honestly: LZX (XP, 98), MSZIP, stored cabinets, SZDD and plain files
are decompressed here, in this script (the LZX reader below was measured against
the owner's XP SP3 and 98 SE media, 2026-12-16: Bliss and the XP sounds decode to
their exact RIFF/JPEG sizes, 98's Clouds to its exact BMP size). Quantum (95)
tries a tool the machine has first (expand.exe on Windows itself, or
cabextract/7-Zip elsewhere -- it is far faster), but no longer depends on one:
the owner's 2026-12-21 test built 6 of 7 eras on his PC and only the 95 OSR 2.5
Quantum set failed through the real expand.exe, so this script now carries its
own Quantum reader (arithmetic coder over adaptive models, written from the
format's public description and proved byte for byte against cabextract on the
owner's W95_OSR25P.iso) and falls back to it whenever the tool refuses, and
whenever no tool stands. Set BEVEL_FRUTIVIA_INTERNAL_QUANTUM=1 to skip the tool
and read Quantum here directly. KWAJ (3.1) still goes through expand.exe. A
file that cannot be decompressed is skipped and reported, never guessed. (GNU
coreutils' `expand` is a different program and is never used: expand.exe is
only taken on Windows.) expand.exe is handed an explicit destination file:
with -F its destination must include a file name, and a single KWAJ file's
destination is the file to write -- an existing folder there failed every
95/3.1 file in the owner's first 2026-12-21 test while 98/XP built fine.

Usage:
  extract-era-assets.py --era winxp --iso <xp.iso> --out <data folder>/assets
  extract-era-assets.py --era win98 --iso <98.iso> --list
  extract-era-assets.py --era win7  --iso <7.iso>  --out <data folder>/assets

Vista/7 keep their files in sources/install.wim on a UDF tree. Since lot 5
(2026-12-16, the owner's Vista SP2 x64 and Windows 7 Ultimate SP1 x64 ISOs
read read-only, SHA-256 identical before and after) this script reads that
itself, in pure Python: the UDF descriptors, the WIM header and offset
table, the metadata dentries of the last (Ultimate) image and the WIM's
LZX (32 KiB segments, each with its own block header and Huffman trees,
the E8 call translation undone per segment). Only the listed files are
extracted, never the whole image, and every file's bytes must match the
SHA-1 the WIM itself records for its resource: a resource that does not
match is skipped and reported, never written. Lot 10 (2026-12-17) made that reader exact: the E8 translation size is
the WIM's fixed 12,000,000 (not 16 MiB), an uncompressed block drops the
rest of its 16-bit word (a whole word when none is buffered), and a
stored chunk is the original bytes already, so no E8 undo touches it.
With those, shell32.dll, imageres.dll, explorer.exe, pnidui.dll and the
other icon carriers decode to their recorded SHA-1 on both ISOs, and
Vista/7 icons are listed like the other eras'.
"""
import argparse
from bisect import bisect_left
import hashlib
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import zlib
from array import array

# --- The expected files, per era -------------------------------------------------
# name -> (source inside the medium, file inside the pack). Names are the pack's
# well-known ones (core/src/era_assets.rs `expected_names` mirrors this list).
# A source is a path on the medium, `cabinet!member` for a cabinet member, or
# `pe:<path or cabinet!member>#icon-index:<n>` / `#icon-id:<n>` /
# `#cursor-id:<n>` for a resource inside a program file. Sources for vista/win7
# are paths inside sources/install.wim.
#
# Measured on the owner's media, 2026-12-16: XP's file names are TXTSETUP.SIF's
# own (XPLogon = "Windows XP Logon Sound.wav" and kin); 95's and 98's cabinet
# members were listed on their ISOs; the shell icon indices (folder 3, drive 8,
# network 17, recycle bin 31/32, My Computer Explorer.exe 0, control panel
# resource 137, printers 138) are the DefaultIcon values in XP's HIVECLS.INF and
# 98's shell.inf, read on those ISOs. The default application icon and XP's link
# hand were measured in the files themselves (2026-12-16): XP's user32.dll holds
# icon groups 100-105 (100 is the generic window, IDI_APPLICATION; 105 is byte
# identical) and cursor group 116 is the colour hand (hotspot 10,10) -- the
# documented system ids 32512/32649 are LoadIcon/LoadCursor names, not resource
# ids in the file. 98's user32.dll is a stub with no icon/cursor resources at
# all, so its generic window is shell32's icon index 2 (a window with a blue
# title bar, decoded and checked); 95 is listed the same way, its Quantum
# cabinets read by the tool when one stands and by this script otherwise.

def _sounds(pairs):
    return {f"sounds/{name}": (src, f"sounds/{name}.wav") for name, src in pairs}

def _wallpapers(pairs):
    return {f"wallpaper/{name}": (src, f"wallpaper/{pack}") for name, src, pack in pairs}

def _cursors(pairs):
    return {f"cursors/{name}": (src, f"cursors/{pack}") for name, src, pack in pairs}

def _icons(shell, explorer, alt_tab):
    """The desktop's icons, from the era's own shell files (see the note above)."""
    return {
        "alt-tab/icon-default": (alt_tab, "alt-tab/icon-default.ico"),
        "icons/my-computer": (f"pe:{explorer}#icon-index:0", "icons/my-computer.ico"),
        "icons/folder": (f"pe:{shell}#icon-index:3", "icons/folder.ico"),
        "icons/drive": (f"pe:{shell}#icon-index:8", "icons/drive.ico"),
        "icons/network": (f"pe:{shell}#icon-index:17", "icons/network.ico"),
        "icons/recycle-bin-empty": (f"pe:{shell}#icon-index:31", "icons/recycle-bin-empty.ico"),
        "icons/recycle-bin-full": (f"pe:{shell}#icon-index:32", "icons/recycle-bin-full.ico"),
        "icons/control-panel": (f"pe:{shell}#icon-id:137", "icons/control-panel.ico"),
        "icons/printers": (f"pe:{shell}#icon-id:138", "icons/printers.ico"),
    }


def _pack_icons(pairs):
    """Well-known icon names -> pack files (lot 10): applet-*, category-*,
    tray-*, game-* and the surfaces' own, each from the era's own files."""
    return {f"icons/{name}": (src, f"icons/{name}.ico") for name, src in pairs}


# --- The logon screens' own resources (lot 11, Athrio 2026-12-17) ----------------
# "Todos os recursos do login de todas as eras ... retirado da ISO": every
# element of each era's logon/welcome/lock screen that the medium carries
# as a file or resource, byte for byte. Measured on the owner's ISOs
# 2026-12-17: XP's logonui.exe UIFILE (type UIFILE id 1000: field
# rgb(90,126,220), top panel rgb(0,48,156) 80rp, right panel and left
# help 384rp, account row 80rp, picture frame 58rp bitmap 113/119,
# product logo 123/127 137x86, glow 100 219x207, dividers 124/125/126,
# power 107 and undock 108 at 26x26, go/info buttons, password edit
# 163rp) and its 48x48 account pictures in I386/*.BM_; Vista/7's
# authui.dll bitmaps (picture frame 190, large frame 238, tile states),
# basebrd.dll branding, the account pictures in ProgramData, Vista's
# logon background as imageres.dll IMAGE 5031 (5031-5043 are its
# resolution variants) and 7's as oobe/background.bmp 1024x768.
def _logon_pictures(pairs):
    return {f"logon/user-picture-{name}": (src, f"logon/user-picture-{name}.bmp")
            for name, src in pairs}

XP_LOGON = {
    "logon/uifile": ("pe:I386/LOGONUI.EX_#uifile-id:1000", "logon/logonui.uifile"),
    "logon/logo": ("pe:I386/LOGONUI.EX_#bitmap-id:123", "logon/logo.bmp"),
    "logon/logo-alt": ("pe:I386/LOGONUI.EX_#bitmap-id:127", "logon/logo-alt.bmp"),
    "logon/glow": ("pe:I386/LOGONUI.EX_#bitmap-id:100", "logon/glow.bmp"),
    "logon/picture-frame": ("pe:I386/LOGONUI.EX_#bitmap-id:113", "logon/picture-frame.bmp"),
    "logon/picture-frame-hot": ("pe:I386/LOGONUI.EX_#bitmap-id:119", "logon/picture-frame-hot.bmp"),
    "logon/default-picture": ("pe:I386/LOGONUI.EX_#bitmap-id:114", "logon/default-picture.bmp"),
    "logon/divider-vertical": ("pe:I386/LOGONUI.EX_#bitmap-id:124", "logon/divider-vertical.bmp"),
    "logon/divider-top": ("pe:I386/LOGONUI.EX_#bitmap-id:125", "logon/divider-top.bmp"),
    "logon/divider-bottom": ("pe:I386/LOGONUI.EX_#bitmap-id:126", "logon/divider-bottom.bmp"),
    "logon/power-button": ("pe:I386/LOGONUI.EX_#bitmap-id:107", "logon/power-button.bmp"),
    "logon/undock-button": ("pe:I386/LOGONUI.EX_#bitmap-id:108", "logon/undock-button.bmp"),
    "logon/go-button": ("pe:I386/LOGONUI.EX_#bitmap-id:105", "logon/go-button.bmp"),
    "logon/info-button": ("pe:I386/LOGONUI.EX_#bitmap-id:103", "logon/info-button.bmp"),
    "logon/welcome": ("I386/XPLOGON.WA_", "logon/welcome.wav"),
    "logon/lock": ("I386/XPLOGOFF.WA_", "logon/lock.wav"),
    "logon/logoff": ("I386/XPLOGOFF.WA_", "logon/logoff.wav"),
    **_logon_pictures([
        ("airplane", "I386/AIRPLANE.BM_"), ("astronaut", "I386/ASTRO.BM_"),
        ("beach", "I386/BEACH.BM_"), ("butterfly", "I386/BUTTERFL.BM_"),
        ("car", "I386/CAR.BM_"), ("cat", "I386/CAT.BM_"),
        ("chess", "I386/CHESS.BM_"), ("dirt-bike", "I386/DIRTBIKE.BM_"),
        ("dog", "I386/DOG.BM_"), ("drip", "I386/DRIP.BM_"),
        ("duck", "I386/DUCK.BM_"), ("fish", "I386/FISH.BM_"),
        ("frog", "I386/FROG.BM_"), ("guitar", "I386/GUITAR.BM_"),
        ("horses", "I386/HORSES.BM_"), ("kick", "I386/KICK.BM_"),
        ("lift-off", "I386/LIFTOFF.BM_"), ("palm-tree", "I386/PALMTREE.BM_"),
        ("pink-flower", "I386/PNKFLOWR.BM_"), ("red-flower", "I386/REDFLOWR.BM_"),
        ("skater", "I386/SKATER.BM_"), ("snowflake", "I386/SNWFLAKE.BM_"),
        ("soccer", "I386/SOCCER.BM_"), ("guest", "I386/GUEST.BM_"),
    ]),
}

def _aero_logon(seven):
    sys32 = "Windows/System32"
    frame, large = (12223, 12238) if seven else (11142, 11163)
    tiles = range(10, 45) if seven else range(2, 13)
    logon = {
        "logon/uifile": (f"pe:{sys32}/authui.dll#uifile-id:14000", "logon/authui.uifile"),
        "logon/picture-frame": (f"pe:{sys32}/authui.dll#bitmap-id:{frame}", "logon/picture-frame.bmp"),
        "logon/picture-frame-large": (f"pe:{sys32}/authui.dll#bitmap-id:{large}", "logon/picture-frame-large.bmp"),
        "logon/branding": (
            f"pe:Windows/Branding/Basebrd/basebrd.dll#bitmap-id:{2120 if seven else 120}",
            "logon/branding.bmp"),
        "logon/default-picture": (
            "ProgramData/Microsoft/User Account Pictures/user.bmp", "logon/default-picture.bmp"),
        "logon/guest-picture": (
            "ProgramData/Microsoft/User Account Pictures/guest.bmp", "logon/guest-picture.bmp"),
        "logon/welcome": ("Windows/Media/Windows Logon Sound.wav", "logon/welcome.wav"),
        "logon/lock": ("Windows/Media/Windows Logoff Sound.wav", "logon/lock.wav"),
        "logon/logoff": ("Windows/Media/Windows Logoff Sound.wav", "logon/logoff.wav"),
        **_logon_pictures([
            (f"tile-{n}", f"ProgramData/Microsoft/User Account Pictures/Default Pictures/usertile{n}.bmp")
            for n in tiles]),
    }
    if seven:
        logon["logon/background"] = ("Windows/System32/oobe/background.bmp", "logon/background.bmp")
    else:
        logon["logon/background"] = (f"pe:{sys32}/imageres.dll#image-id:5031", "logon/background.jpg")
    return logon

# XP's Control Panel icons, measured on the owner's ISO 2026-12-17 (lot 10):
# each applet's own .cpl group (visual contact sheets + the complete
# 48/32/16 set an XP applet icon carries), the categories shell32 268-277
# in its own string order, the tray from stobject/netshell.
XP_ICONS = _pack_icons([
    ("applet-mouse", "pe:I386/MAIN.CP_#icon-id:100"),
    ("applet-keyboard", "pe:I386/MAIN.CP_#icon-id:200"),
    ("applet-printers", "pe:I386/MAIN.CP_#icon-id:300"),
    ("applet-fonts", "pe:I386/MAIN.CP_#icon-id:400"),
    ("applet-admin-tools", "pe:I386/MAIN.CP_#icon-id:500"),
    ("applet-display", "pe:I386/DESK.CP_#icon-id:40"),
    ("applet-programs", "pe:I386/APPWIZ.CP_#icon-id:1500"),
    ("applet-date-time", "pe:I386/TIMEDATE.CP_#icon-id:200"),
    ("applet-regional", "pe:I386/INTL.CP_#icon-id:200"),
    ("applet-sounds", "pe:I386/MMSYS.CP_#icon-id:3004"),
    ("applet-system", "pe:I386/SYSDM.CP_#icon-id:1"),
    ("applet-network", "pe:I386/NCPA.CP_#icon-id:1001"),
    ("applet-internet-options", "pe:I386/INETCPL.CP_#icon-id:4487"),
    ("applet-game-controllers", "pe:I386/JOY.CP_#icon-id:102"),
    ("applet-power", "pe:I386/POWERCFG.CP_#icon-id:202"),
    ("applet-phone-modem", "pe:I386/TELEPHON.CP_#icon-id:100"),
    ("applet-add-hardware", "pe:I386/HDWWIZ.CP_#icon-id:100"),
    ("applet-users", "pe:I386/NUSRMGR.CP_#icon-id:200"),
    ("applet-accessibility", "pe:I386/ACCESS.CP_#icon-id:110"),
    ("applet-speech", "pe:I386/SAPI.CP_#icon-id:138"),
    ("applet-security-center", "pe:I386/WSCUI.CP_#icon-id:200"),
    ("applet-windows-update", "pe:I386/WUAUCPL.CP_#icon-id:1"),
    ("applet-odbc", "pe:I386/ODBCCP32.CP_#icon-id:1439"),
    ("applet-infrared", "pe:I386/IRPROPS.CP_#icon-id:129"),
    ("applet-scanners-cameras", "pe:I386/WIASHEXT.DL_#icon-id:100"),
    ("applet-firewall", "pe:I386/XPSP2RES.DL_#icon-id:10605"),
    ("category-accessibility", "pe:I386/SHELL32.DL_#icon-id:268"),
    ("category-user-accounts", "pe:I386/SHELL32.DL_#icon-id:269"),
    ("category-appearance", "pe:I386/SHELL32.DL_#icon-id:270"),
    ("category-programs", "pe:I386/SHELL32.DL_#icon-id:271"),
    ("category-printers-hardware", "pe:I386/SHELL32.DL_#icon-id:272"),
    ("category-network-internet", "pe:I386/SHELL32.DL_#icon-id:273"),
    ("category-performance", "pe:I386/SHELL32.DL_#icon-id:275"),
    ("category-date-time-language", "pe:I386/SHELL32.DL_#icon-id:276"),
    ("category-sounds-speech", "pe:I386/SHELL32.DL_#icon-id:277"),
    ("category-security", "pe:I386/WSCUI.CP_#icon-id:200"),
    ("tray-volume-high", "pe:I386/STOBJECT.DL_#icon-id:230"),
    ("tray-volume-medium", "pe:I386/STOBJECT.DL_#icon-id:230"),
    ("tray-volume-low", "pe:I386/STOBJECT.DL_#icon-id:230"),
    ("tray-volume-muted", "pe:I386/STOBJECT.DL_#icon-id:231"),
    ("tray-power-charging", "pe:I386/STOBJECT.DL_#icon-id:200"),
    ("tray-network-idle", "pe:I386/NETSHELL.DL_#icon-id:190"),
    ("tray-network-send", "pe:I386/NETSHELL.DL_#icon-id:191"),
    ("tray-network-receive", "pe:I386/NETSHELL.DL_#icon-id:192"),
    ("tray-network-both", "pe:I386/NETSHELL.DL_#icon-id:193"),
    ("tray-network-disconnected", "pe:I386/NETSHELL.DL_#icon-id:195"),
])

# 98's, measured the same way: applets in WIN98_25.CAB (sysdm/netcpl/modem
# are NE programs; timedate/sysdm/telephon continue into WIN98_26.CAB and
# are stitched), the tray from systray.exe. No network tray picture was
# found on this medium, so none is listed (the no-pack picture stands).
WIN98_ICONS = _pack_icons([
    ("applet-display", "pe:WIN98/WIN98_25.CAB!deskw95.cpl#icon-id:40"),
    ("applet-mouse", "pe:WIN98/WIN98_25.CAB!main.cpl#icon-id:100"),
    ("applet-keyboard", "pe:WIN98/WIN98_25.CAB!main.cpl#icon-id:200"),
    ("applet-printers", "pe:WIN98/WIN98_25.CAB!main.cpl#icon-id:300"),
    ("applet-fonts", "pe:WIN98/WIN98_25.CAB!main.cpl#icon-id:400"),
    ("applet-multimedia", "pe:WIN98/WIN98_25.CAB!mmsys.cpl#icon-id:100"),
    ("applet-sounds", "pe:WIN98/WIN98_25.CAB!mmsys.cpl#icon-id:101"),
    ("applet-date-time", "pe:WIN98/WIN98_25.CAB!timedate.cpl#icon-id:200"),
    ("applet-regional", "pe:WIN98/WIN98_25.CAB!intl.cpl#icon-id:101"),
    ("applet-programs", "pe:WIN98/WIN98_25.CAB!appwiz.cpl#icon-id:1500"),
    ("applet-system", "pe:WIN98/WIN98_25.CAB!sysdm.cpl#icon-id:600"),
    ("applet-add-hardware", "pe:WIN98/WIN98_25.CAB!sysdm.cpl#icon-id:602"),
    ("applet-network", "pe:WIN98/WIN98_25.CAB!netcpl.cpl#icon-id:100"),
    ("applet-users", "pe:WIN98/WIN98_25.CAB!password.cpl#icon-id:1000"),
    ("applet-internet-options", "pe:WIN98/WIN98_25.CAB!inetcpl.cpl#icon-id:4487"),
    ("applet-phone-modem", "pe:WIN98/WIN98_25.CAB!modem.cpl#icon-id:1000"),
    ("applet-power", "pe:WIN98/WIN98_25.CAB!powercfg.cpl#icon-id:202"),
    ("applet-game-controllers", "pe:WIN98/WIN98_25.CAB!joy.cpl#icon-id:102"),
    ("applet-odbc", "pe:WIN98/WIN98_25.CAB!odbccp32.cpl#icon-id:1439"),
    ("applet-accessibility", "pe:WIN98/WIN98_25.CAB!access.cpl#icon-id:110"),
    ("applet-scanners-cameras", "pe:WIN98/WIN98_25.CAB!sticpl.cpl#icon-id:111"),
    ("applet-infrared", "pe:WIN98/NET7.CAB!infrared.cpl#icon-id:3"),
    ("tray-volume-high", "pe:WIN98/WIN98_46.CAB!systray.exe#icon-id:220"),
    ("tray-volume-medium", "pe:WIN98/WIN98_46.CAB!systray.exe#icon-id:220"),
    ("tray-volume-low", "pe:WIN98/WIN98_46.CAB!systray.exe#icon-id:220"),
    ("tray-volume-muted", "pe:WIN98/WIN98_46.CAB!systray.exe#icon-id:221"),
    ("tray-power-charging", "pe:WIN98/WIN98_46.CAB!systray.exe#icon-id:300"),
    ("tray-power-ac", "pe:WIN98/WIN98_46.CAB!systray.exe#icon-id:300"),
])

XP = {
    **_wallpapers([
        ("default", "I386/BLISS.JP_", "bliss.jpg"),
        ("ascent", "I386/ASCENT.JP_", "ascent.jpg"),
        ("autumn", "I386/AUTUMN.JP_", "autumn.jpg"),
        ("azul", "I386/AZUL.JP_", "azul.jpg"),
        ("crystal", "I386/CRYSTAL.JP_", "crystal.jpg"),
        ("follow", "I386/FOLLOW.JP_", "follow.jpg"),
        ("friend", "I386/FRIEND.JP_", "friend.jpg"),
        ("home", "I386/HOME.JP_", "home.jpg"),
        ("moon-flower", "I386/MOON.JP_", "moon-flower.jpg"),
        ("paris", "I386/PARIS.JP_", "paris.jpg"),
        ("peace", "I386/PEACE.JP_", "peace.jpg"),
        ("power", "I386/POWER.JP_", "power.jpg"),
        ("purple-flower", "I386/PURPLEF.JP_", "purple-flower.jpg"),
        ("radiance", "I386/RADIANCE.JP_", "radiance.jpg"),
        ("red-moon-desert", "I386/REDMOON.JP_", "red-moon-desert.jpg"),
        ("ripple", "I386/RIPPLE.JP_", "ripple.jpg"),
        ("stonehenge", "I386/STONEH.JP_", "stonehenge.jpg"),
        ("sunset", "I386/SUNSET.JP_", "sunset.jpg"),
        ("tulips", "I386/TULIPS.JP_", "tulips.jpg"),
        ("verona", "I386/VERONA.JP_", "verona.jpg"),
        ("vortec-space", "I386/VORTEC.JP_", "vortec-space.jpg"),
        ("water-lilies", "I386/WATERLIL.JP_", "water-lilies.jpg"),
        ("wind", "I386/WIND.JP_", "wind.jpg"),
        ("winter", "I386/WINTER.JP_", "winter.jpg"),
        ("windows-xp", "I386/WINXP.JP_", "windows-xp.jpg"),
    ]),
    **_sounds([
        ("empty-recycle-bin", "I386/XPRECYCL.WA_"),
        ("asterisk", "I386/XPDING.WA_"),
        ("exclamation", "I386/XPEXCL.WA_"),
        ("error", "I386/XPERROR.WA_"),
        ("critical-stop", "I386/XPCRTSTP.WA_"),
        ("default", "I386/XPDEF.WA_"),
        ("navigate", "I386/XPSTART.WA_"),
        ("menu-command", "I386/XPMENU.WA_"),
        ("balloon", "I386/XPBALLN.WA_"),
        ("blocked-popup", "I386/XPBLKPOP.WA_"),
        ("information-bar", "I386/XPINFBAR.WA_"),
        ("notify", "I386/XPNOTIFY.WA_"),
        ("print-complete", "I386/XPPRINT.WA_"),
        ("hardware-fail", "I386/XPHDFAIL.WA_"),
        ("hardware-insert", "I386/XPHDINST.WA_"),
        ("hardware-remove", "I386/XPHDREM.WA_"),
        ("battery-critical", "I386/XPBATCRT.WA_"),
        ("battery-low", "I386/XPBATLOW.WA_"),
        ("ring-in", "I386/XPRINGIN.WA_"),
        ("ring-out", "I386/XPRNGOUT.WA_"),
        ("logon", "I386/XPLOGON.WA_"),
        ("logoff", "I386/XPLOGOFF.WA_"),
        ("startup", "I386/XPSTARTU.WA_"),
        ("shutdown", "I386/XPSHUTDN.WA_"),
        ("minimize", "I386/XPMIN.WA_"),
        ("restore", "I386/XPRESTOR.WA_"),
    ]),
    # XP's "Windows Default" cursor scheme (the _m files); the link hand is not a
    # file on the medium, it is user32's IDC_HAND resource.
    **_cursors([
        ("normal", "I386/ARROW_M.CU_", "normal.cur"),
        ("help", "I386/HELP_M.CU_", "help.cur"),
        ("working", "I386/APPSTART.AN_", "working.ani"),
        ("busy", "I386/HOURGLAS.AN_", "busy.ani"),
        ("precision", "I386/CROSS_M.CU_", "precision.cur"),
        ("text", "I386/BEAM_M.CU_", "text.cur"),
        ("handwriting", "I386/PEN_M.CU_", "handwriting.cur"),
        ("unavailable", "I386/NO_M.CU_", "unavailable.cur"),
        ("vertical", "I386/SIZE3_M.CU_", "vertical.cur"),
        ("horizontal", "I386/SIZE4_M.CU_", "horizontal.cur"),
        ("diagonal-nwse", "I386/SIZE1_M.CU_", "diagonal-nwse.cur"),
        ("diagonal-nesw", "I386/SIZE2_M.CU_", "diagonal-nesw.cur"),
        ("move", "I386/MOVE_M.CU_", "move.cur"),
        ("alternate", "I386/UP_M.CU_", "alternate.cur"),
        ("link", "pe:I386/USER32.DL_#cursor-id:116", "link.cur"),
    ]),
    **_icons("I386/SHELL32.DL_", "I386/EXPLORER.EX_",
             "pe:I386/USER32.DL_#icon-id:100"),
    **XP_ICONS,
    **XP_LOGON,
}

# Vista/7, measured on the owner's ISOs 2026-12-16 (lot 5): the paths below
# are the metadata dentries' own names in sources/install.wim (Ultimate
# image). The earlier UNVERIFIED list was wrong in the ways that matter:
# the logon/logoff sounds are "Windows Logon Sound.wav" in both eras (no
# "Windows Vista ..." files exist), and neither era ships Maximize,
# Question or Asterisk sound files. The Aero cursor scheme is the aero_*
# files in Windows/Cursors (no precision or text cursor among them).
# Icons are not listed: shell32.dll's WIM resource does not decode to its
# recorded SHA-1 with this reader yet (see the header), and an unverified
# icon is not extracted.
def _aero_era(wallpaper, pack):
    return {
        "wallpaper/default": (wallpaper, pack),
        **_sounds([(name, f"Windows/Media/{src}") for name, src in [
            ("navigate", "Windows Navigation Start.wav"),
            ("empty-recycle-bin", "Windows Recycle.wav"),
            ("logon", "Windows Logon Sound.wav"),
            ("logoff", "Windows Logoff Sound.wav"),
            ("startup", "Windows Startup.wav"),
            ("shutdown", "Windows Shutdown.wav"),
            ("error", "Windows Error.wav"),
            ("exclamation", "Windows Exclamation.wav"),
            ("asterisk", "Windows Ding.wav"),
            ("default", "Windows Default.wav"),
            ("critical-stop", "Windows Critical Stop.wav"),
            ("balloon", "Windows Balloon.wav"),
            ("menu-command", "Windows Menu Command.wav"),
            ("minimize", "Windows Minimize.wav"),
            ("restore", "Windows Restore.wav"),
            ("notify", "Windows Notify.wav"),
            ("print-complete", "Windows Print complete.wav"),
            ("hardware-insert", "Windows Hardware Insert.wav"),
            ("hardware-remove", "Windows Hardware Remove.wav"),
            ("hardware-fail", "Windows Hardware Fail.wav"),
            ("battery-low", "Windows Battery Low.wav"),
            ("battery-critical", "Windows Battery Critical.wav"),
            ("ring-in", "Windows Ringin.wav"),
            ("ring-out", "Windows Ringout.wav"),
            ("blocked-popup", "Windows Pop-up Blocked.wav"),
            ("information-bar", "Windows Information Bar.wav"),
            ("user-account-control", "Windows User Account Control.wav"),
        ]]),
        **_cursors([
            ("normal", "Windows/Cursors/aero_arrow.cur", "normal.cur"),
            ("help", "Windows/Cursors/aero_helpsel.cur", "help.cur"),
            ("working", "Windows/Cursors/aero_working.ani", "working.ani"),
            ("busy", "Windows/Cursors/aero_busy.ani", "busy.ani"),
            ("handwriting", "Windows/Cursors/aero_pen.cur", "handwriting.cur"),
            ("unavailable", "Windows/Cursors/aero_unavail.cur", "unavailable.cur"),
            ("vertical", "Windows/Cursors/aero_ns.cur", "vertical.cur"),
            ("horizontal", "Windows/Cursors/aero_ew.cur", "horizontal.cur"),
            ("diagonal-nwse", "Windows/Cursors/aero_nwse.cur", "diagonal-nwse.cur"),
            ("diagonal-nesw", "Windows/Cursors/aero_nesw.cur", "diagonal-nesw.cur"),
            ("move", "Windows/Cursors/aero_move.cur", "move.cur"),
            ("alternate", "Windows/Cursors/aero_up.cur", "alternate.cur"),
            ("link", "Windows/Cursors/aero_link.cur", "link.cur"),
        ]),
    }


# Vista/7 icons, measured on the owner's ISOs 2026-12-17 (lot 10): contact
# sheets of every icon group in the carriers below, cross-checked against
# the SOFTWARE hive's DefaultIcon/StartPanel values on the same media.
# Category icons are the visual candidates (their table is hardcoded in
# shell32 and not in the registry; named as candidates in the parity doc).
# The tray battery is batmeter.dll's bitmap strip (type 2, id 303 = the
# 16px white outline; frames 0-17 charge, 20 AC plug, 32-42 charging) --
# one frame a file, rows copied untouched.
def _aero_icons(seven):
    sys32 = "Windows/System32"
    icons = _pack_icons([
        ("control-panel", f"pe:{sys32}/imageres.dll#icon-id:27"),
        ("my-computer", f"pe:{sys32}/imageres.dll#icon-id:109"),
        ("folder", f"pe:{sys32}/imageres.dll#icon-id:3"),
        ("network", f"pe:{sys32}/imageres.dll#icon-id:25"),
        ("recycle-bin-empty", f"pe:{sys32}/imageres.dll#icon-id:55"),
        ("recycle-bin-full", f"pe:{sys32}/imageres.dll#icon-id:54"),
        ("printers", f"pe:{sys32}/imageres.dll#icon-id:26"),
        ("games-explorer", f"pe:{sys32}/imageres.dll#icon-id:14"),
        ("applet-display", f"pe:{sys32}/themecpl.dll#icon-id:1"),
        ("applet-mouse", f"pe:{sys32}/main.cpl#icon-id:100"),
        ("applet-keyboard", f"pe:{sys32}/main.cpl#icon-id:200"),
        ("applet-fonts", f"pe:{sys32}/main.cpl#icon-id:400"),
        ("applet-admin-tools", f"pe:{sys32}/imageres.dll#icon-id:114"),
        ("applet-sounds", f"pe:{sys32}/mmsys.cpl#icon-id:100"),
        ("applet-power", f"pe:{sys32}/powercfg.cpl#icon-id:202"),
        ("applet-network", f"pe:{sys32}/netcenter.dll#icon-id:1"),
        ("applet-internet-options", f"pe:{sys32}/inetcpl.cpl#icon-id:4487"),
        ("applet-users", f"pe:{sys32}/usercpl.dll#icon-id:1"),
        ("applet-programs", f"pe:{sys32}/imageres.dll#icon-id:87"),
        ("applet-date-time", f"pe:{sys32}/timedate.cpl#icon-id:50"),
        ("applet-regional", f"pe:{sys32}/intl.cpl#icon-id:200"),
        ("applet-accessibility", f"pe:{sys32}/accessibilitycpl.dll#icon-id:1"),
        ("applet-security-center", f"pe:{sys32}/wscui.cpl#icon-id:5000"),
        ("applet-system", f"pe:{sys32}/imageres.dll#icon-id:149"),
        ("applet-device-manager", f"pe:{sys32}/devmgr.dll#icon-id:201"),
        ("applet-folder-options", f"pe:{sys32}/imageres.dll#icon-id:166"),
        ("applet-taskbar", f"pe:{sys32}/imageres.dll#icon-id:80"),
        ("applet-gadgets", "pe:Program Files/Windows Sidebar/sidebar.exe#icon-id:100"),
        ("applet-default-programs", f"pe:{sys32}/imageres.dll#icon-id:24"),
        ("applet-windows-update", f"pe:{sys32}/wucltux.dll#icon-id:1"),
        ("applet-parental-controls", f"pe:{sys32}/wpccpl.dll#icon-id:1"),
        ("applet-autoplay", f"pe:{sys32}/autoplay.dll#icon-id:1"),
        ("applet-indexing", f"pe:{sys32}/srchadmin.dll#icon-id:201"),
        ("applet-performance-info", f"pe:{sys32}/PerfCenterCPL.dll#icon-id:1"),
        ("applet-sync-center", f"pe:{sys32}/SyncCenter.dll#icon-id:1000"),
        ("applet-phone-modem", f"pe:{sys32}/telephon.cpl#icon-id:100"),
        ("applet-game-controllers", f"pe:{sys32}/joy.cpl#icon-id:102"),
        ("applet-add-hardware", f"pe:{sys32}/hdwwiz.exe#icon-id:1501"),
        ("applet-mobility", f"pe:{sys32}/mblctr.exe#icon-id:100"),
        ("applet-pen-touch", f"pe:{sys32}/TabletPC.cpl#icon-id:10201"),
        ("applet-color-management", f"pe:{sys32}/colorcpl.exe#icon-id:5"),
        ("applet-bitlocker", f"pe:{sys32}/fvecpl.dll#icon-id:1"),
        ("applet-scheduled-tasks", f"pe:{sys32}/mstask.dll#icon-id:100"),
        ("applet-odbc", f"pe:{sys32}/odbcad32.exe#icon-id:808"),
        ("applet-speech", f"pe:{sys32}/Speech/SpeechUX/sapi.cpl#icon-id:138"),
        ("applet-infrared", f"pe:{sys32}/irprops.cpl#icon-id:129"),
        ("category-security", f"pe:{sys32}/imageres.dll#icon-id:78"),
        ("category-network-internet", f"pe:{sys32}/imageres.dll#icon-id:25"),
        ("category-printers-hardware", f"pe:{sys32}/imageres.dll#icon-id:26"),
        ("category-programs", f"pe:{sys32}/imageres.dll#icon-id:87"),
        ("category-user-accounts", f"pe:{sys32}/imageres.dll#icon-id:79"),
        ("category-appearance", f"pe:{sys32}/themecpl.dll#icon-id:1"),
        ("category-date-time-language", f"pe:{sys32}/intl.cpl#icon-id:200"),
        ("category-accessibility", f"pe:{sys32}/accessibilitycpl.dll#icon-id:1"),
        ("category-performance", f"pe:{sys32}/imageres.dll#icon-id:80"),
        ("category-sounds-speech", f"pe:{sys32}/mmsys.cpl#icon-id:100"),
        ("tray-network-wired", f"pe:{sys32}/pnidui.dll#icon-id:3044"),
        ("tray-network-disconnected", f"pe:{sys32}/pnidui.dll#icon-id:3035"),
        ("tray-network-limited", f"pe:{sys32}/pnidui.dll#icon-id:3051"),
        ("tray-volume-muted", f"pe:{sys32}/SndVolSSO.dll#icon-id:120"),
        ("tray-volume-low", f"pe:{sys32}/SndVolSSO.dll#icon-id:122"),
        ("tray-volume-medium", f"pe:{sys32}/SndVolSSO.dll#icon-id:123"),
        ("tray-volume-high", f"pe:{sys32}/SndVolSSO.dll#icon-id:124"),
        ("game-solitaire", "pe:Program Files/Microsoft Games/Solitaire/Solitaire.exe#icon-id:108"),
        ("game-spider-solitaire", "pe:Program Files/Microsoft Games/SpiderSolitaire/SpiderSolitaire.exe#icon-id:108"),
        ("game-freecell", "pe:Program Files/Microsoft Games/FreeCell/FreeCell.exe#icon-id:121"),
        ("game-hearts", "pe:Program Files/Microsoft Games/Hearts/Hearts.exe#icon-id:108"),
        ("game-minesweeper", "pe:Program Files/Microsoft Games/Minesweeper/MineSweeper.exe#icon-id:110"),
        ("game-chess-titans", "pe:Program Files/Microsoft Games/Chess/Chess.exe#icon-id:128"),
        ("game-mahjong-titans", "pe:Program Files/Microsoft Games/Mahjong/Mahjong.exe#icon-id:102"),
        ("game-purble-place", "pe:Program Files/Microsoft Games/Purble Place/PurblePlace.exe#icon-id:102"),
    ])
    for bars in range(6):
        icons[f"icons/tray-network-wifi-{bars}"] = (
            f"pe:{sys32}/pnidui.dll#icon-id:{3021 + bars}", f"icons/tray-network-wifi-{bars}.ico")
        if seven:  # Vista's pnidui has no limited-Wi-Fi marks
            icons[f"icons/tray-network-wifi-limited-{bars}"] = (
                f"pe:{sys32}/pnidui.dll#icon-id:{3027 + bars}", f"icons/tray-network-wifi-limited-{bars}.ico")
    for eighth in range(9):
        frame = eighth * 17 // 8
        icons[f"icons/tray-power-{eighth}"] = (
            f"pe:{sys32}/batmeter.dll#bitmap-frame:303-{frame}-16", f"icons/tray-power-{eighth}.bmp")
    icons["icons/tray-power-ac"] = (f"pe:{sys32}/batmeter.dll#bitmap-frame:303-20-16", "icons/tray-power-ac.bmp")
    icons["icons/tray-power-charging"] = (f"pe:{sys32}/batmeter.dll#bitmap-frame:303-37-16", "icons/tray-power-charging.bmp")
    if seven:
        icons.update(_pack_icons([
            ("applet-action-center", f"pe:{sys32}/ActionCenterCPL.dll#icon-id:1"),
            ("applet-firewall", f"pe:{sys32}/FirewallControlPanel.dll#icon-id:1"),
            ("applet-backup", f"pe:{sys32}/sdcpl.dll#icon-id:1"),
            ("applet-recovery", f"pe:{sys32}/imageres.dll#icon-id:1022"),
            ("applet-troubleshooting", f"pe:{sys32}/DiagCpl.dll#icon-id:1"),
            ("applet-notification-icons", f"pe:{sys32}/taskbarcpl.dll#icon-id:1"),
            ("applet-homegroup", f"pe:{sys32}/imageres.dll#icon-id:1013"),
            ("applet-credential-manager", f"pe:{sys32}/vault.dll#icon-id:1"),
            ("applet-biometric", f"pe:{sys32}/biocpl.dll#icon-id:1"),
            ("applet-location-sensors", f"pe:{sys32}/SensorsCpl.dll#icon-id:1"),
            ("applet-remoteapp", f"pe:{sys32}/tsworkspace.dll#icon-id:300"),
            ("applet-getting-started", f"pe:{sys32}/OobeFldr.dll#icon-id:2"),
            ("applet-printers", f"pe:{sys32}/DeviceCenter.dll#icon-id:1"),
            ("applet-offline-files", f"pe:{sys32}/cscui.dll#icon-id:1200"),
            ("tray-action-center", f"pe:{sys32}/ActionCenter.dll#icon-id:5"),
            ("tray-action-center-warning", f"pe:{sys32}/ActionCenter.dll#icon-id:6"),
            ("tray-action-center-error", f"pe:{sys32}/ActionCenter.dll#icon-id:7"),
        ]))
    else:
        icons.update(_pack_icons([
            ("applet-firewall", f"pe:{sys32}/FirewallControlPanel.exe#icon-id:5004"),
            ("applet-backup", f"pe:{sys32}/brcpl.dll#icon-id:1"),
            ("applet-welcome-center", f"pe:{sys32}/OobeFldr.dll#icon-id:10488"),
            ("applet-printers", f"pe:{sys32}/imageres.dll#icon-id:26"),
            ("applet-offline-files", f"pe:{sys32}/cscui.dll#icon-id:4814"),
        ]))
    return icons

# Themes (lot 12, Athrio: Windows 7/Vista themes at our charge, from
# his ISOs only -- never a third-party pack). The .theme files
# themselves and every wallpaper they slideshow, byte for byte.
# Measured on his media 2026-12-17: 7 carries aero, architecture,
# characters, landscapes, nature, scenes (wallpaper folders of six
# each, img1-img30, plus Windows/img0) and the Ease of Access themes
# basic, classic, hc1, hc2, hcblack, hcwhite; Vista carries aero and
# Windows Classic with img1-img36. Regional (MCT) themes live only in
# winsxs component stores on this media, not as installed themes --
# named in the parity checklist, not extracted as if installed.
def _themes(seven):
    out = {}
    if seven:
        for name in ("aero", "architecture", "characters", "landscapes", "nature", "scenes"):
            out[f"themes/{name}"] = (f"Windows/Resources/Themes/{name}.theme", f"themes/{name}.theme")
        for name in ("basic", "classic", "hc1", "hc2", "hcblack", "hcwhite"):
            out[f"themes/ease-{name}"] = (f"Windows/Resources/Ease of Access Themes/{name}.theme", f"themes/ease-{name}.theme")
        folders = [("nature", range(1, 7)), ("landscapes", range(7, 13)), ("architecture", range(13, 19)),
                   ("characters", range(19, 25)), ("scenes", range(25, 31))]
        for folder, imgs in folders:
            for n in imgs:
                out[f"wallpaper/{folder}-img{n}"] = (
                    f"Windows/Web/Wallpaper/{folder.title()}/img{n}.jpg", f"wallpaper/{folder}-img{n}.jpg")
    else:
        out["themes/aero"] = ("Windows/Resources/Themes/aero.theme", "themes/aero.theme")
        out["themes/classic"] = ("Windows/Resources/Themes/Windows Classic.theme", "themes/classic.theme")
        for n in range(1, 37):
            out[f"wallpaper/img{n}"] = (f"Windows/Web/Wallpaper/img{n}.jpg", f"wallpaper/img{n}.jpg")
    return out

VISTA = {**_aero_era("Windows/Web/Wallpaper/img24.jpg", "wallpaper/img24.jpg"), **_aero_icons(False), **_aero_logon(False), **_themes(False)}
WIN7 = {**_aero_era("Windows/Web/Wallpaper/Windows/img0.jpg", "wallpaper/img0.jpg"), **_aero_icons(True), **_aero_logon(True), **_themes(True)}

# 3.1's files are KWAJ-compressed at the medium's root. It shipped no cursor or
# icon files (they are built into its drivers), and no startup sound: tada.wav
# is not on this medium, so none is listed.
WIN31 = {
    **_wallpapers([
        ("default", "ARCADE.BM_", "arcade.bmp"),
        ("256color", "256COLOR.BM_", "256color.bmp"),
        ("argyle", "ARGYLE.BM_", "argyle.bmp"),
        ("castle", "CASTLE.BM_", "castle.bmp"),
        ("egypt", "EGYPT.BM_", "egypt.bmp"),
        ("honey", "HONEY.BM_", "honey.bmp"),
        ("redbrick", "REDBRICK.BM_", "redbrick.bmp"),
        ("rivets", "RIVETS.BM_", "rivets.bmp"),
        ("squares", "SQUARES.BM_", "squares.bmp"),
        ("thatch", "THATCH.BM_", "thatch.bmp"),
        ("zigzag", "ZIGZAG.BM_", "zigzag.bmp"),
    ]),
    **_sounds([
        ("asterisk", "CHIMES.WA_"),
        ("exclamation", "CHORD.WA_"),
        ("error", "DING.WA_"),
    ]),
}

# 95's cabinets are Quantum, 98's LZX (both listed on the owner's ISOs,
# 2026-12-16). The classic wallpapers and the standard cursor scheme (_1 on 95,
# _r on 98) as each Windows installed them.
def _classic_wallpapers(cab03, cab04):
    return _wallpapers([
        ("default", f"{cab03}!clouds.bmp", "clouds.bmp"),
        ("forest", f"{cab03}!forest.bmp", "forest.bmp"),
        ("gator", f"{cab03}!gator.bmp", "gator.bmp"),
        ("mesh", f"{cab03}!mesh.bmp", "mesh.bmp"),
        ("sand", f"{cab03}!sand.bmp", "sand.bmp"),
        ("weave", f"{cab03}!weave2.bmp", "weave.bmp"),
        ("3d-blocks", f"{cab03}!3dblocks.bmp", "3d-blocks.bmp"),
        ("bamboo", f"{cab04}!bamboo.bmp", "bamboo.bmp"),
        ("bubbles", f"{cab04}!bubbles.bmp", "bubbles.bmp"),
        ("circles", f"{cab04}!circles.bmp", "circles.bmp"),
        ("egypt", f"{cab04}!egypt.bmp", "egypt.bmp"),
        ("halftone", f"{cab04}!halftone.bmp", "halftone.bmp"),
        ("hounds-tooth", f"{cab04}!hounds.bmp", "hounds-tooth.bmp"),
        ("pinstripe", f"{cab04}!pstripe.bmp", "pinstripe.bmp"),
        ("pyramid", f"{cab04}!pyramid2.bmp", "pyramid.bmp"),
        ("red-tile", f"{cab04}!redtile.bmp", "red-tile.bmp"),
        ("rivets", f"{cab04}!rivets2.bmp", "rivets.bmp"),
        ("thatch", f"{cab04}!thatch2.bmp", "thatch.bmp"),
    ])

WIN95 = {
    **_classic_wallpapers("WIN95/WIN95_03.CAB", "WIN95/WIN95_04.CAB"),
    **_sounds([
        ("startup", "WIN95/WIN95_27.CAB!tada.wav"),
        ("asterisk", "WIN95/WIN95_25.CAB!chimes.wav"),
        ("exclamation", "WIN95/WIN95_25.CAB!chord.wav"),
        ("error", "WIN95/WIN95_25.CAB!ding.wav"),
        ("ring-in", "WIN95/WIN95_13.CAB!ringin.wav"),
        ("blip", "WIN95/WIN95_13.CAB!blip.wav"),
    ]),
    **_cursors([
        ("normal", "WIN95/WIN95_28.CAB!arrow_1.cur", "normal.cur"),
        ("help", "WIN95/WIN95_24.CAB!help_1.cur", "help.cur"),
        ("working", "WIN95/WIN95_16.CAB!appstart.ani", "working.ani"),
        ("busy", "WIN95/WIN95_16.CAB!hourglas.ani", "busy.ani"),
        ("precision", "WIN95/WIN95_24.CAB!cross_1.cur", "precision.cur"),
        ("text", "WIN95/WIN95_24.CAB!beam_1.cur", "text.cur"),
        ("handwriting", "WIN95/WIN95_24.CAB!pen_1.cur", "handwriting.cur"),
        ("unavailable", "WIN95/WIN95_24.CAB!no_1.cur", "unavailable.cur"),
        ("vertical", "WIN95/WIN95_24.CAB!size3_1.cur", "vertical.cur"),
        ("horizontal", "WIN95/WIN95_24.CAB!size4_1.cur", "horizontal.cur"),
        ("diagonal-nwse", "WIN95/WIN95_24.CAB!size1_1.cur", "diagonal-nwse.cur"),
        ("diagonal-nesw", "WIN95/WIN95_24.CAB!size2_1.cur", "diagonal-nesw.cur"),
        ("move", "WIN95/WIN95_24.CAB!move_1.cur", "move.cur"),
        ("alternate", "WIN95/WIN95_24.CAB!up_1.cur", "alternate.cur"),
    ]),
    **_icons("WIN95/WIN95_17.CAB!shell32.dll", "WIN95/WIN95_17.CAB!explorer.exe",
             "pe:WIN95/WIN95_17.CAB!shell32.dll#icon-index:2"),
}
WIN98 = {
    **_classic_wallpapers("WIN98/WIN98_22.CAB", "WIN98/WIN98_22.CAB"),
    **_sounds([
        ("startup", "WIN98/WIN98_73.CAB!tada.wav"),
        ("logon", "WIN98/WIN98_54.CAB!logon.wav"),
        ("welcome", "WIN98/WIN98_55.CAB!welcom98.wav"),
        ("asterisk", "WIN98/WIN98_70.CAB!chimes.wav"),
        ("exclamation", "WIN98/WIN98_70.CAB!chord.wav"),
        ("error", "WIN98/WIN98_70.CAB!ding.wav"),
        ("blip", "WIN98/WIN98_70.CAB!blip.wav"),
        ("empty-recycle-bin", "WIN98/WIN98_72.CAB!recycle.wav"),
        ("ring-in", "WIN98/WIN98_72.CAB!ringin.wav"),
        ("navigate", "WIN98/WIN98_55.CAB!start.wav"),
    ]),
    **_cursors([
        ("normal", "WIN98/WIN98_26.CAB!arrow_r.cur", "normal.cur"),
        ("help", "WIN98/WIN98_26.CAB!help_r.cur", "help.cur"),
        ("working", "WIN98/WIN98_22.CAB!appstart.ani", "working.ani"),
        ("busy", "WIN98/WIN98_22.CAB!hourglas.ani", "busy.ani"),
        ("precision", "WIN98/WIN98_26.CAB!cross_r.cur", "precision.cur"),
        ("text", "WIN98/WIN98_26.CAB!beam_r.cur", "text.cur"),
        ("handwriting", "WIN98/WIN98_26.CAB!pen_r.cur", "handwriting.cur"),
        ("unavailable", "WIN98/WIN98_26.CAB!no_r.cur", "unavailable.cur"),
        ("vertical", "WIN98/WIN98_26.CAB!size3_r.cur", "vertical.cur"),
        ("horizontal", "WIN98/WIN98_26.CAB!size4_r.cur", "horizontal.cur"),
        ("diagonal-nwse", "WIN98/WIN98_26.CAB!size1_r.cur", "diagonal-nwse.cur"),
        ("diagonal-nesw", "WIN98/WIN98_26.CAB!size2_r.cur", "diagonal-nesw.cur"),
        ("move", "WIN98/WIN98_26.CAB!move_r.cur", "move.cur"),
        ("alternate", "WIN98/WIN98_26.CAB!up_r.cur", "alternate.cur"),
        ("link", "WIN98/WIN98_26.CAB!hand-r.cur", "link.cur"),
    ]),
    **_icons("WIN98/WIN98_41.CAB!shell32.dll", "WIN98/WIN98_45.CAB!explorer.exe",
             "pe:WIN98/WIN98_41.CAB!shell32.dll#icon-index:2"),
    **WIN98_ICONS,
    "logon/welcome": ("WIN98/WIN98_54.CAB!logon.wav", "logon/welcome.wav"),
    "logon/icon": ("pe:WIN98/WIN98_25.CAB!password.cpl#icon-id:1000", "logon/icon.ico"),
}
# Windows 2000: measured 2026-12-21 against the owner's Windows 2000
# Professional SP4 x86 medium (ZRMPFPP_EN). The first list guessed the link
# cursor as HAND-R.CU_ (98's name); on this medium it is HAND.AN_. The
# wallpapers and extra sounds below are the .BM_/.WA_ files the medium
# actually carries in I386.
WIN2000 = {
    **_icons("I386/SHELL32.DL_", "I386/EXPLORER.EX_",
             "pe:I386/SHELL32.DL_#icon-index:2"),
    **_wallpapers([
        ("default", "I386/WINNT256.BM_", "winnt256.bmp"),
        ("winnt", "I386/WINNT.BM_", "winnt.bmp"),
        ("bigfoot", "I386/BIGFOOT.BM_", "bigfoot.bmp"),
        ("blue-lace-16", "I386/BLULAC16.BM_", "blue-lace-16.bmp"),
        ("bubbles", "I386/BUBBLES.BM_", "bubbles.bmp"),
        ("coffee-bean", "I386/COFFEEBN.BM_", "coffee-bean.bmp"),
        ("feather-texture", "I386/FEATHER.BM_", "feather-texture.bmp"),
        ("gone-fishing", "I386/GONEFISH.BM_", "gone-fishing.bmp"),
        ("greenstone", "I386/GRNSTONE.BM_", "greenstone.bmp"),
        ("prairie-wind", "I386/PRAIRIE.BM_", "prairie-wind.bmp"),
        ("rhododendron", "I386/RHODY.BM_", "rhododendron.bmp"),
        ("river-sumida", "I386/RVRSUMID.BM_", "river-sumida.bmp"),
        ("santa-fe-stucco", "I386/SANTAFE.BM_", "santa-fe-stucco.bmp"),
        ("soap-bubbles", "I386/SWTCHBRD.BM_", "soap-bubbles.bmp"),
        ("zapotec", "I386/ZAPOTEC.BM_", "zapotec.bmp"),
    ]),
    **_sounds([
        ("asterisk", "I386/CHIMES.WA_"),
        ("exclamation", "I386/CHORD.WA_"),
        ("error", "I386/DING.WA_"),
        ("logon", "I386/LOGON.WA_"),
        ("logoff", "I386/LOGOFF.WA_"),
        ("blip", "I386/BLIP.WA_"),
        ("notify", "I386/NOTIFY.WA_"),
        ("empty-recycle-bin", "I386/RECYCLE.WA_"),
        ("ring-in", "I386/RINGIN.WA_"),
        ("ring-out", "I386/RINGOUT.WA_"),
    ]),
    **_cursors([
        ("normal", "I386/ARROW_R.CU_", "normal.cur"),
        ("help", "I386/HELP_R.CU_", "help.cur"),
        ("working", "I386/APPSTART.AN_", "working.ani"),
        ("busy", "I386/HOURGLAS.AN_", "busy.ani"),
        ("link", "I386/HAND.AN_", "link.ani"),
    ]),
}
ERAS = {"win31": WIN31, "win95": WIN95, "win98": WIN98, "win2000": WIN2000, "winxp": XP, "vista": VISTA, "win7": WIN7}
WIM_ERAS = {"vista", "win7"}


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:  # read-only, always
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


# --- ISO 9660, read-only, just enough --------------------------------------------

class Iso:
    """The primary volume's tree: {path: (extent, size)} with `/` and the
    medium's own (uppercase) names. Joliet/UDF names are not needed for the
    setup files this reads."""

    def __init__(self, path):
        self.f = open(path, "rb")  # read-only: the medium is never written
        self.files = {}
        pvd = self._sector(16)
        if pvd[1:6] != b"CD001":
            raise ValueError("not an ISO 9660 image (no primary volume descriptor)")
        root = pvd[156:190]
        self._walk("", struct.unpack_from("<I", root, 2)[0], struct.unpack_from("<I", root, 10)[0])

    def _sector(self, n):
        self.f.seek(n * 2048)
        return self.f.read(2048)

    def _walk(self, prefix, extent, size):
        data = b"".join(self._sector(extent + i) for i in range((size + 2047) // 2048))[:size]
        at = 0
        while at < len(data):
            length = data[at]
            if length == 0:
                at = (at // 2048 + 1) * 2048
                continue
            rec = data[at:at + length]
            at += length
            name_len = rec[32]
            name = rec[33:33 + name_len]
            if name in (b"\x00", b"\x01"):
                continue
            name = name.decode("ascii", "replace").split(";")[0].rstrip("\x00")
            child_extent, child_size = struct.unpack_from("<II", rec, 2)[0], struct.unpack_from("<I", rec, 10)[0]
            path = f"{prefix}/{name}" if prefix else name
            if rec[25] & 2:  # a directory
                self._walk(path, child_extent, child_size)
            else:
                self.files[path] = (child_extent, child_size)

    def read(self, path):
        extent, size = self.files[path]
        out = bytearray()
        while size > 0:
            chunk = self._sector(extent)
            out += chunk[:min(size, 2048)]
            size -= 2048
            extent += 1
        return bytes(out)


# --- LZX, decompressed here --------------------------------------------------------
# The cabinet LZX stream (XP's and 98's): 32 KB frames, each frame's bitstream
# realigned to a 16-bit boundary, verbatim / aligned-offset / uncompressed
# blocks, Huffman trees whose lengths are delta-coded against the previous
# block's. Measured against the owner's XP SP3 and 98 SE media (2026-12-16):
# every XP sound/wallpaper/cursor and the 98 members checked decode to their
# exact stored sizes and formats (RIFF, JPEG and BMP size fields all agree).
# Two details the media taught: a pretree repeat (symbol 19) repeats the length
# the delta gives at its first position, and position extra bits cap at 17
# (the bases after slot 36 step by 128 KB, not by doubling).

_LZX_SLOTS = {15: 30, 16: 32, 17: 34, 18: 36, 19: 38, 20: 42, 21: 50}

def _lzx_position_tables():
    base = [0] * 50
    extra = [0] * 50
    base[0], base[1], base[2], base[3] = 0, 1, 2, 3
    for i in range(4, 50):
        extra[i] = min(i // 2 - 1, 17)
    for i in range(4, 50):
        base[i] = base[i - 1] + (1 << extra[i - 1])
    return base, extra

_LZX_BASE, _LZX_EXTRA = _lzx_position_tables()


class _Bits:
    """LZX's bitstream: 16-bit little-endian words, bits taken from the top."""
    __slots__ = ("words", "wi", "buf", "n", "raw")

    def __init__(self, data):
        if len(data) % 2:
            data = data + b"\x00"
        self.words = array("H")
        self.words.frombytes(data)
        if struct.pack("=H", 1) != struct.pack("<H", 1):
            self.words.byteswap()
        self.wi = 0
        self.buf = 0
        self.n = 0
        self.raw = data

    def fill(self):
        while self.n <= 16:
            word = self.words[self.wi] if self.wi < len(self.words) else 0
            self.wi += 1
            self.buf = (self.buf << 16) | word
            self.n += 16

    def get(self, count):
        if count == 0:
            return 0
        while self.n < count:
            self.fill()
        self.n -= count
        return (self.buf >> self.n) & ((1 << count) - 1)

    def align16(self):
        drop = self.n % 16
        if drop:
            self.get(drop)

    def align_word(self):
        # The WIM form's uncompressed block: drop the rest of the current
        # 16-bit word; when none is buffered, discard a whole word (lot 10:
        # wlanui.dll only matches its SHA-1 this way).
        n = self.n % 16
        if self.n == 0 or n == 0:
            self.get(16)
        else:
            self.get(n)


class _Huff:
    __slots__ = ("fast", "table", "maxlen")

    def __init__(self, lengths):
        self.maxlen = max(lengths) if lengths else 0
        self.table = {}
        code = 0
        for length in range(1, self.maxlen + 1):
            for sym, sym_len in enumerate(lengths):
                if sym_len == length:
                    if code >= (1 << length):
                        raise ValueError("over-subscribed Huffman lengths")
                    self.table[(length, code)] = sym
                    code += 1
            code <<= 1
        self.fast = [-1] * 4096
        for (length, code), sym in self.table.items():
            if length <= 12:
                base = code << (12 - length)
                packed = (sym << 4) | length
                for suffix in range(1 << (12 - length)):
                    self.fast[base | suffix] = packed

    def decode(self, bits):
        while bits.n < 12:
            bits.fill()
        packed = self.fast[(bits.buf >> (bits.n - 12)) & 0xFFF]
        if packed >= 0:
            bits.n -= packed & 15
            return packed >> 4
        code = 0
        for length in range(1, self.maxlen + 1):
            code = (code << 1) | bits.get(1)
            sym = self.table.get((length, code))
            if sym is not None:
                return sym
        raise ValueError("bad Huffman code in LZX stream")


def _lzx_read_lens(bits, old, count):
    pretree = _Huff([bits.get(4) for _ in range(20)])
    lens = list(old[:count])
    i = 0
    while i < count:
        sym = pretree.decode(bits)
        if sym < 17:
            lens[i] = (lens[i] - sym) % 17
            i += 1
        elif sym == 17:
            for _ in range(4 + bits.get(4)):
                if i < count:
                    lens[i] = 0
                    i += 1
        elif sym == 18:
            for _ in range(20 + bits.get(5)):
                if i < count:
                    lens[i] = 0
                    i += 1
        else:  # 19: the delta's length at the first position, repeated
            run = 4 + bits.get(1)
            new_len = (lens[i] - pretree.decode(bits)) % 17 if i < count else 0
            for _ in range(run):
                if i < count:
                    lens[i] = new_len
                    i += 1
    return lens


def lzx_decompress(frames, window_bits, total_out):
    """One cabinet folder's LZX stream: `frames` are its CFDATA payloads (32 KB
    of output each but the last), decompressed to `total_out` bytes (a folder
    is read only as far as the furthest wanted member reaches)."""
    if window_bits not in _LZX_SLOTS:
        raise ValueError(f"LZX window {window_bits} is not one cabinets use")
    main_elems = 256 + _LZX_SLOTS[window_bits] * 8
    main_lens = [0] * main_elems
    len_lens = [0] * 249
    out = bytearray()
    recent = [1, 1, 1]
    bits = None
    frame_idx = 0
    frame_end = 0
    block_type = 0
    block_remaining = 0
    main_h = len_h = aligned_h = None

    def next_frame():
        nonlocal bits, frame_idx, frame_end
        if frame_idx >= len(frames):
            raise ValueError("LZX stream ended before its folder did")
        bits = _Bits(frames[frame_idx])
        frame_idx += 1
        frame_end = min(total_out, frame_end + 32768)

    next_frame()
    e8 = bits.get(1)
    e8_size = (bits.get(16) << 16) | bits.get(16) if e8 else 0
    while len(out) < total_out:
        if len(out) >= frame_end:
            next_frame()
            continue
        if block_remaining == 0:
            block_type = bits.get(3)
            if block_type == 3:
                # Uncompressed: the same 24-bit block length as the other block
                # types first (measured on XP's Moon flower/Sunset/Tulips and
                # kin, 2026-12-16: the field is exactly the raw byte count and
                # the JPEG then ends in its EOI), then align to a 16-bit
                # boundary, the recent offsets, and the raw bytes.
                raw_len = (bits.get(16) << 8) | bits.get(8)
                bits.align16()
                raw = bytearray()
                while bits.n >= 16:
                    word = bits.get(16)
                    raw += bytes((word & 0xFF, word >> 8))
                if bits.n == 8:
                    raw.append(bits.get(8))
                raw += bits.raw[bits.wi * 2:]
                if len(raw) < 12:
                    raise ValueError("uncompressed LZX block truncated")
                recent = list(struct.unpack_from("<III", raw, 0))
                if len(raw) - 12 < raw_len:
                    raise ValueError("uncompressed LZX block truncated")
                take = min(raw_len, total_out - len(out))
                out += raw[12:12 + take]
                rest = raw[12 + raw_len + (raw_len & 1):]
                if rest and len(out) < frame_end and len(out) < total_out:
                    bits = _Bits(bytes(rest))
                continue
            block_remaining = (bits.get(16) << 8) | bits.get(8)
            if block_type == 2:
                aligned_h = _Huff([bits.get(3) for _ in range(8)])
            elif block_type != 1:
                raise ValueError(f"bad LZX block type {block_type}")
            main_lens = (_lzx_read_lens(bits, main_lens[:256], 256)
                         + _lzx_read_lens(bits, main_lens[256:], main_elems - 256))
            len_lens = _lzx_read_lens(bits, len_lens, 249)
            main_h = _Huff(main_lens)
            len_h = _Huff(len_lens)
        fast = main_h.fast
        words, wi, buf, n = bits.words, bits.wi, bits.buf, bits.n
        while block_remaining > 0 and len(out) < frame_end and len(out) < total_out:
            while n < 12:
                word = words[wi] if wi < len(words) else 0
                wi += 1
                buf = (buf << 16) | word
                n += 16
            packed = fast[(buf >> (n - 12)) & 0xFFF]
            if packed >= 0:
                n -= packed & 15
                sym = packed >> 4
            else:
                bits.wi, bits.buf, bits.n = wi, buf, n
                sym = main_h.decode(bits)
                wi, buf, n = bits.wi, bits.buf, bits.n
            if sym < 256:
                out.append(sym)
                block_remaining -= 1
                continue
            bits.wi, bits.buf, bits.n = wi, buf, n
            sym -= 256
            slot, length = sym // 8, sym % 8
            if length == 7:
                length += len_h.decode(bits)
            length += 2
            match_len = length
            if slot < 3:
                offset = recent[slot]
                if slot == 1:
                    recent[1] = recent[0]
                elif slot == 2:
                    recent[2] = recent[0]
                recent[0] = offset
            else:
                extra = _LZX_EXTRA[slot]
                if block_type == 2 and extra >= 3:
                    value = (bits.get(extra - 3) << 3) | aligned_h.decode(bits)
                else:
                    value = bits.get(extra)
                offset = _LZX_BASE[slot] + value - 2
                recent = [offset, recent[0], recent[1]]
            wi, buf, n = bits.wi, bits.buf, bits.n
            if offset <= 0:
                raise ValueError(f"bad LZX match offset {offset}")
            start = len(out) - offset
            if start < 0:
                # The window starts zeroed; a match may reach into it.
                zeros = min(length, -start)
                out += b"\x00" * zeros
                length -= zeros
                start = 0
                if length == 0:
                    block_remaining -= match_len
                    continue
            if offset >= length:
                out += out[start:start + length]
            else:
                pattern = bytes(out[start:])
                out += (pattern * ((length + offset - 1) // offset))[:length]
            block_remaining -= match_len
        bits.wi, bits.buf, bits.n = wi, buf, n
        if block_remaining < 0:
            raise ValueError("LZX block overran its length")
    if e8:
        # The Intel E8 call translation the encoder applied, undone.
        i = 0
        while i < len(out) - 10:
            i = out.find(0xE8, i, len(out) - 10)
            if i < 0:
                break
            value = struct.unpack_from("<i", out, i + 1)[0]
            if -i <= value < e8_size:
                struct.pack_into("<i", out, i + 1, value - i if value >= 0 else value + e8_size)
            i += 5
    return bytes(out)


# --- Quantum (95's cabinets), read here -------------------------------------------
# Quantum is an LZ77 stream under a 16-bit adaptive arithmetic coder: seven
# selectors (four literal models of 64 byte values each, matches of 3, of 4 and
# of 5-259 bytes), position/length slots with raw extra bits read straight from
# the stream, most significant bit first. Each cabinet data block restarts the
# arithmetic coder; the adaptive models and the window carry through the whole
# folder, and no match crosses a block boundary. Written from the format's
# public description (Matthew Russotto's Quantum notes) after the owner's real
# Windows test of 2026-12-21, where the real expand.exe refused every member
# of the 95 OSR 2.5 cabinet set while the other six eras built faithful: the
# tool is still tried first (it is far faster), this reader is the reserve
# that needs nothing installed. Proved byte for byte against cabextract on
# the owner's W95_OSR25P.iso (all 47 pack files, ISO hash identical).

_QTM_LENGTH_BASE = [0, 1, 2, 3, 4, 5, 6, 8, 10, 12, 14, 18, 22, 26, 30, 38, 46,
                    54, 62, 78, 94, 110, 126, 158, 190, 222, 254]
_QTM_LENGTH_EXTRA = [0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3,
                     4, 4, 4, 4, 5, 5, 5, 5, 0]


def _qtm_slot(slot):
    """A position slot's base distance-1 and its raw extra-bit count."""
    if slot < 4:
        return slot, 0
    return (2 + (slot & 1)) << (slot // 2 - 1), slot // 2 - 1


class _QuantumModel:
    """One adaptive model: symbols with cumulative frequencies (the frequency
    of every symbol after it, so the last entry's is 0), most frequent first
    after each reorder. `neg` holds the negated cumulative frequencies --
    increasing, so the symbol for a code frequency is a bisect, not a scan."""

    __slots__ = ("sym", "neg", "shifts_left")

    def __init__(self, start, count):
        self.sym = list(range(start, start + count + 1))
        self.neg = [-(count - i) for i in range(count + 1)]
        self.shifts_left = 4

    def rescale(self):
        """The total passed 3800: halve every cumulative frequency, keeping
        them strictly decreasing; every fiftieth time (the fourth at first),
        halve the frequencies themselves rounding up, reorder the table by
        frequency with the makers' in-place exchange sort, and rebuild the
        cumulative frequencies."""
        count = len(self.sym) - 1
        cum = [-value for value in self.neg]
        self.shifts_left -= 1
        if self.shifts_left:
            for i in range(count - 1, -1, -1):
                halved = cum[i] >> 1
                cum[i] = halved if halved > cum[i + 1] else cum[i + 1] + 1
        else:
            self.shifts_left = 50
            freq = [(cum[i] - cum[i + 1] + 1) >> 1 for i in range(count)]
            sym = self.sym
            for i in range(count - 1):
                for j in range(i + 1, count):
                    if freq[i] < freq[j]:
                        freq[i], freq[j] = freq[j], freq[i]
                        sym[i], sym[j] = sym[j], sym[i]
            total = 0
            for i in range(count - 1, -1, -1):
                total += freq[i]
                cum[i] = total
            cum[count] = 0
        self.neg = [-value for value in cum]


class QuantumStream:
    """One Quantum folder decoded as far as asked, state kept between asks:
    a folder shared by many wanted members (95's wallpapers) is decoded once,
    growing only to the furthest member wanted from it."""

    def __init__(self, frames, window_bits, source):
        if not 10 <= window_bits <= 21:
            raise ValueError(f"{source}: a Quantum window of 2^{window_bits} is not one this reads")
        self.frames = frames  # [(compressed payload, uncompressed length)]
        self.source = source
        slots = window_bits * 2
        self.literal = [_QuantumModel(0, 64), _QuantumModel(64, 64),
                        _QuantumModel(128, 64), _QuantumModel(192, 64)]
        self.pos3 = _QuantumModel(0, min(slots, 24))
        self.pos4 = _QuantumModel(0, min(slots, 36))
        self.pos_long = _QuantumModel(0, slots)
        self.len_long = _QuantumModel(0, 27)
        self.selector = _QuantumModel(0, 7)
        self.out = bytearray()
        self.next_frame = 0

    def extend(self, upto):
        """Decode whole blocks until at least `upto` bytes stand."""
        while len(self.out) < upto and self.next_frame < len(self.frames):
            payload, uncomp = self.frames[self.next_frame]
            self.next_frame += 1
            if uncomp:
                self._block(payload, uncomp)
        return self.out

    def _block(self, data, out_len):
        bit = 0
        total_bits = len(data) * 8

        def bits(count):
            nonlocal bit
            value = 0
            for _ in range(count):
                byte = data[bit >> 3] if bit < total_bits else 0
                value = (value << 1) | ((byte >> (7 - (bit & 7))) & 1)
                bit += 1
            return value

        low, high, code = 0, 0xFFFF, bits(16)
        out = self.out
        target = len(out) + out_len

        def symbol(model):
            nonlocal low, high, code
            neg = model.neg
            total = -neg[0]
            span = ((high - low) & 0xFFFF) + 1
            freq = (((((code - low) & 0xFFFF) + 1) * total - 1) // span) & 0xFFFF
            # The first entry whose cumulative frequency is at most freq;
            # the symbol is the entry before it.
            i = bisect_left(neg, -freq)
            i = min(max(i, 1), len(neg) - 1)
            sym = model.sym[i - 1]
            high = (low + (-neg[i - 1]) * span // total - 1) & 0xFFFF
            low = (low + (-neg[i]) * span // total) & 0xFFFF
            # Count the symbol: every cumulative frequency up to and
            # including it grows by 8 (the negated ones shrink by 8).
            model.neg = [value - 8 for value in neg[:i]] + neg[i:]
            if -model.neg[0] > 3800:
                model.rescale()
            while True:
                if (low ^ high) & 0x8000:
                    if (low & 0x4000) and not (high & 0x4000):  # underflow
                        code ^= 0x4000
                        low &= 0x3FFF
                        high |= 0x4000
                    else:
                        break
                low = (low << 1) & 0xFFFF
                high = ((high << 1) | 1) & 0xFFFF
                code = ((code << 1) | bits(1)) & 0xFFFF
            return sym

        while len(out) < target:
            sel = symbol(self.selector)
            if sel < 4:
                out.append(symbol(self.literal[sel]))
                continue
            if sel < 6:
                base, extra = _qtm_slot(symbol(self.pos3 if sel == 4 else self.pos4))
                length, dist = sel - 1, base + bits(extra) + 1
            else:
                slot = symbol(self.len_long)
                length = _QTM_LENGTH_BASE[slot] + bits(_QTM_LENGTH_EXTRA[slot]) + 5
                base, extra = _qtm_slot(symbol(self.pos_long))
                dist = base + bits(extra) + 1
            if dist > len(out):
                raise ValueError(
                    f"{self.source}: a Quantum match reaches {dist} bytes back "
                    f"with only {len(out)} decoded -- a broken stream")
            length = min(length, target - len(out))
            src = len(out) - dist
            if dist >= length:
                out += out[src:src + length]
            else:  # overlapping: the last `dist` bytes repeat
                pattern = bytes(out[src:])
                out += (pattern * ((length + dist - 1) // dist))[:length]


def quantum_decompress(frames, window_bits, upto, source):
    """A whole Quantum folder's first `upto` bytes, read here."""
    return bytes(QuantumStream(frames, window_bits, source).extend(upto))


# --- Cabinets ----------------------------------------------------------------------

class Cabinet:
    """A Microsoft cabinet: its folders (compression units) and members.
    A member whose folder index says it continues from/to another cabinet of
    the set (0xFFFD and kin) is refused honestly: the wanted members of the
    owner's media all live whole inside one cabinet."""

    def __init__(self, data, source):
        if data[:4] != b"MSCF":
            raise ValueError(f"{source}: not a cabinet")
        self.data = data
        self.source = source
        coff_files, = struct.unpack_from("<I", data, 16)
        n_folders, n_files = struct.unpack_from("<HH", data, 26)
        flags, = struct.unpack_from("<H", data, 30)
        at = 36
        cb_cffolder = cb_cfdata = 0
        if flags & 4:  # reserved area
            cb_cfheader, cb_cffolder, cb_cfdata = struct.unpack_from("<HBB", data, at)
            at += 4 + cb_cfheader
        self.prev_name = self.next_name = None
        for bit in (1, 2):  # previous/next cabinet and disk names
            if flags & bit:
                end = data.index(b"\x00", at)
                name = data[at:end].decode("ascii", "replace")
                if bit == 1:
                    self.prev_name = name
                else:
                    self.next_name = name
                at = end + 1
                at = data.index(b"\x00", at) + 1  # the disk's name, not needed
        self.folders = []
        for _ in range(n_folders):
            coff, n_blocks, kind = struct.unpack_from("<IHH", data, at)
            self.folders.append((coff, n_blocks, kind, cb_cfdata))
            at += 8 + cb_cffolder
        self.members = {}  # lower-case name -> (size, offset, folder)
        at = coff_files
        for _ in range(n_files):
            size, offset, folder = struct.unpack_from("<IIH", data, at)
            end = data.index(b"\x00", at + 16)
            name = data[at + 16:end].decode("ascii", "replace")
            self.members.setdefault(name.lower(), (size, offset, folder))
            at = end + 1
        self._streams = {}  # folder -> (decompressed bytes, wanted length)

    def form(self, folder):
        """The folder's compression, named: stored, MSZIP, Quantum or LZX."""
        kind = self.folders[folder][2] & 0x0F
        return {0: "stored", 1: "MSZIP", 2: "Quantum", 3: "LZX"}.get(kind, f"compression {kind}")

    def _frames(self, folder):
        coff, n_blocks, _kind, cb = self.folders[folder]
        frames = []
        at = coff
        for _ in range(n_blocks):
            _csum, cb_data, cb_uncomp = struct.unpack_from("<IHH", self.data, at)
            frames.append((self.data[at + 8 + cb:at + 8 + cb + cb_data], cb_uncomp))
            at += 8 + cb + cb_data
        return frames

    def stream(self, folder, upto):
        """The folder decompressed whole, once, and cached. Decompressing
        only as far as each member reaches (the old way) re-ran the whole
        LZX folder every time a further member was asked -- 98/XP icon
        carriers made the pack build crawl."""
        have = self._streams.get(folder)
        if have is not None and have[1] >= upto:
            return have[0]
        upto = max([upto] + [offset + size for size, offset, f in self.members.values()
                              if f == folder])
        kind = self.folders[folder][2]
        form = kind & 0x0F
        frames = self._frames(folder)
        if form == 3:  # LZX, here
            out = lzx_decompress([payload for payload, _ in frames], kind >> 8, upto)
        elif form in (0, 1):  # stored / MSZIP, here
            out = bytearray()
            for payload, cb_uncomp in frames:
                if form == 1:
                    if payload[:2] != b"CK":
                        raise ValueError(f"{self.source}: an MSZIP block without its CK signature")
                    # MSZIP blocks share the 32 KB dictionary of what came before.
                    out += zlib.decompressobj(-15, zdict=bytes(out[-32768:])).decompress(payload[2:])
                else:
                    out += payload[:cb_uncomp]
                if len(out) >= upto:
                    break
            out = bytes(out)
        elif form == 2:  # Quantum, read here (the tool path stands in Medium)
            out = quantum_decompress(frames, kind >> 8, upto, self.source)
        else:
            raise ValueError(f"{self.source}: cabinet compression {form} is not one this reads")
        self._streams[folder] = (out, upto)
        return out

    def member(self, name):
        found = self.members.get(name.lower())
        if found is None:
            raise ValueError(f"{self.source}: the cabinet does not hold {name}")
        size, offset, folder = found
        if folder >= len(self.folders):
            raise ValueError(
                f"{self.source}!{name}: the member continues into another cabinet of "
                "the set, which this extractor does not stitch")
        return self.stream(folder, offset + size)[offset:offset + size]

    def only_member(self):
        if len(self.members) != 1:
            raise ValueError(f"{self.source}: a cabinet of {len(self.members)} files, expected one")
        return self.member(next(iter(self.members)))


def szdd(data):
    """3.1-era COMPRESS.EXE form (SZDD): the original bytes back."""
    if data[:4] != b"SZDD":
        raise ValueError("not an SZDD file")
    want, = struct.unpack_from("<I", data, 10)
    window = bytearray(b" " * 4096)
    pos = 4096 - 16
    out = bytearray()
    at = 14
    while len(out) < want:
        flags = data[at]
        at += 1
        for bit in range(8):
            if len(out) >= want:
                break
            if flags & (1 << bit):
                byte = data[at]
                at += 1
                out.append(byte)
                window[pos] = byte
                pos = (pos + 1) % 4096
            else:
                b0, b1 = data[at], data[at + 1]
                at += 2
                start = b0 | ((b1 & 0xF0) << 4)
                for i in range((b1 & 0x0F) + 3):
                    byte = window[(start + i) % 4096]
                    out.append(byte)
                    window[pos] = byte
                    pos = (pos + 1) % 4096
    return bytes(out[:want])


def external_tool(kind):
    """A tool on this machine that decompresses `kind` (Quantum or KWAJ), or
    None. expand.exe is part of Windows itself, so it is only taken there --
    GNU coreutils' `expand` is a different program and must never be used."""
    if os.name == "nt" and shutil.which("expand"):
        return "expand"
    if kind == "Quantum":
        return next((t for t in ("cabextract", "7zz", "7z") if shutil.which(t)), None)
    return None  # KWAJ: expand.exe only, as far as this knows


def _tool_missing(kind, source):
    need = ("expand.exe (built into Windows)" if kind == "KWAJ"
            else "expand.exe (built into Windows) or cabextract/7-Zip")
    return ValueError(
        f"{source} is {kind}-compressed; decompressing it needs {need} on this machine")


def _run_tool(cmd, cwd=None):
    """Run a decompression tool with no console to prompt on (expand.exe
    asks before overwriting when it has one; a prompt here would hang the
    pack build forever). Output is bytes decoded leniently: expand.exe
    speaks the console code page, not necessarily UTF-8. The working folder
    is the cabinet set's own, so a tool looking for the set's continuations
    by their bare header names finds the siblings standing there."""
    run = subprocess.run(cmd, stdin=subprocess.DEVNULL, capture_output=True, cwd=cwd)
    words = (run.stdout + run.stderr).decode("utf-8", "replace").strip()
    return run.returncode, " ".join(words.split())[:160]


def extract_with_tool(tool, cab, source, member, dest_dir, set_first=None):
    """One member (or one KWAJ file) out of `cab` into `dest_dir`, through
    `tool`; returns the original bytes, untouched.

    expand.exe's destination must include a file name when -F selects a
    member, and for a single compressed file the destination is the file
    to write -- handing it an existing folder fails every time. That was
    the owner's first 2026-12-21 test: 95 extracted nothing and 3.11
    failed, while 98/XP (decompressed here, no tool) built fine. With the
    destination fixed, 3.11 built on his PC but the 95 OSR 2.5 set still
    refused every member: its folders continue across WIN95_*.CAB files
    (the chain starts at PRECOPY2.CAB), and the real expand.exe does not
    start in the middle of such a set the way cabextract does. So expand
    is tried in a cascade -- this cabinet, then the set's first cabinet
    (the tool then walks the chain by the header names, the siblings
    standing beside it), the member name in the medium's own upper case,
    and the documented -r form (rename into a folder) -- and every
    failure is reported. If the whole cascade refuses, Medium reads the
    Quantum folder itself; nothing here is the only road."""
    os.makedirs(dest_dir, exist_ok=True)
    dest_file = os.path.join(dest_dir, member if member is not None else "expanded.bin")
    attempts = []
    if tool == "expand":
        starts = [cab] + ([set_first] if set_first and set_first != cab else [])
        if member is not None:
            for start in starts:
                attempts.append([tool, start, f"-F:{member}", dest_file])
            attempts.append([tool, starts[-1], f"-F:{member.upper()}", dest_file])
            folder = dest_dir + os.sep
            for start in starts:
                attempts.append([tool, "-r", start, f"-F:{member}", folder])
        else:
            attempts.append([tool, cab, dest_file])
            attempts.append([tool, "-r", cab, dest_dir + os.sep])
    elif tool == "cabextract":
        attempts.append([tool, "-d", dest_dir] + (["-F", member] if member is not None else []) + [cab])
    else:  # 7zz / 7z
        attempts.append([tool, "x", "-y", f"-o{dest_dir}", cab]
                        + ([member] if member is not None else []))
    errors = []
    for cmd in attempts:
        if os.path.isfile(dest_file):
            os.remove(dest_file)
        code, words = _run_tool(cmd, cwd=os.path.dirname(cab) or None)
        found = [os.path.join(r, f) for r, _d, fs in os.walk(dest_dir) for f in fs]
        if member is not None:
            found = [f for f in found if os.path.basename(f).lower() == member.lower()]
        if code == 0 and len(found) == 1:
            with open(found[0], "rb") as f:
                return f.read()
        errors.append(f"{' '.join(cmd[1:])} -> exit {code}"
                      + (f": {words}" if words else "")
                      + (f" ({len(found)} files written)" if code == 0 else ""))
        for f in found:
            os.remove(f)
    raise ValueError(f"{source}: {tool} could not decompress it ({'; '.join(errors)})")


def cabinet_external(stored, source, member=None, siblings=None):
    """A Quantum cabinet (95's) or a KWAJ file (3.1's) through a tool the
    machine has. The tool only decompresses the container; the bytes returned
    are the original file's, untouched."""
    kind = "KWAJ" if stored[:4] == b"KWAJ" else "Quantum"
    tool = external_tool(kind)
    if tool is None:
        raise _tool_missing(kind, source)
    with tempfile.TemporaryDirectory(prefix="era-assets-") as tmp:
        # A cabinet set (95's WIN95_*.CAB) spans files: the tool finds the
        # continuations by the names the header carries, so the siblings from
        # the same ISO folder stand beside it under their own names.
        name = os.path.basename(source).lower()
        cab = os.path.join(tmp, name if name.endswith(".cab") else name)
        with open(cab, "wb") as f:
            f.write(stored)
        for sib_name, sib_data in (siblings or {}).items():
            with open(os.path.join(tmp, os.path.basename(sib_name).lower()), "wb") as f:
                f.write(sib_data)
        return extract_with_tool(tool, cab, source, member, os.path.join(tmp, "out"))


# --- Icons and cursors from a program file's resources -----------------------------
# The .ico/.cur assembled from a resource group: the group's header and entries
# as stored, with each entry's resource id replaced by its offset and the image
# bytes copied untouched -- the file Windows itself builds when it loads them.

def _pe_resources(data, source):
    if data[:2] != b"MZ":
        raise ValueError(f"{source}: not a program file (no MZ header)")
    pe, = struct.unpack_from("<I", data, 0x3C)
    if data[pe:pe + 2] == b"NE":
        return _ne_resources(data, source, pe)
    if data[pe:pe + 4] != b"PE\x00\x00":
        raise ValueError(f"{source}: not a PE program file")
    n_sections, = struct.unpack_from("<H", data, pe + 6)
    opt_size, = struct.unpack_from("<H", data, pe + 20)
    opt = pe + 24
    magic, = struct.unpack_from("<H", data, opt)
    dirs = opt + (112 if magic == 0x20B else 96)  # PE32+ / PE32 data directories
    rsrc_rva, _rsrc_size = struct.unpack_from("<II", data, dirs + 2 * 8)
    if rsrc_rva == 0:
        raise ValueError(f"{source}: no resources")
    sections = []
    for i in range(n_sections):
        off = opt + opt_size + i * 40
        vsize, vaddr, raw_size, raw_ptr = struct.unpack_from("<IIII", data, off + 8)
        sections.append((vaddr, max(vsize, raw_size), raw_ptr))

    def rva_to_off(rva):
        for vaddr, size, raw_ptr in sections:
            if vaddr <= rva < vaddr + size:
                return raw_ptr + (rva - vaddr)
        raise ValueError(f"{source}: a resource outside the file's sections")

    base = rva_to_off(rsrc_rva)
    found = {}  # (type, id) -> bytes, in directory order

    def walk(off, path):
        named, ids = struct.unpack_from("<HH", data, base + off + 12)
        for i in range(named + ids):
            name, doff = struct.unpack_from("<II", data, base + off + 16 + i * 8)
            if name & 0x80000000:
                # A named type/id (UIFILE, IMAGE, ...): the name string sits
                # in the resource section, length then UTF-16 (lot 11).
                at = base + (name & 0x7FFFFFFF)
                length, = struct.unpack_from("<H", data, at)
                name = data[at + 2:at + 2 + length * 2].decode("utf-16-le", "replace")
            if doff & 0x80000000:
                walk(doff & 0x7FFFFFFF, path + [name])
            else:
                rva, size, _cp, _res = struct.unpack_from("<IIII", data, base + doff)
                start = rva_to_off(rva)
                found[tuple(path[:2])] = data[start:start + size]

    walk(0, [])
    return found


def _ne_resources(data, source, ne):
    """A 16-bit NE program's resources (98's sysdm/modem/netcpl applets are
    NE, lot 10): {(type, id): bytes} in table order."""
    rsrc, = struct.unpack_from("<H", data, ne + 0x24)
    at = ne + rsrc
    shift, = struct.unpack_from("<H", data, at)
    at += 2
    found = {}
    while True:
        rtype, count = struct.unpack_from("<HH", data, at)
        at += 4
        if rtype == 0:
            break
        at += 4  # reserved
        for _ in range(count):
            offset, length, _flags, rid = struct.unpack_from("<HHHH", data, at)
            at += 12
            start, size = offset << shift, length << shift
            found[(rtype & 0x7FFF, rid & 0x7FFF)] = data[start:start + size]
    if not found:
        raise ValueError(f"{source}: no resources")
    return found


def pe_bitmap_frame(data, source, ident, frame, frame_w):
    """One frame of a bitmap-strip resource (batmeter.dll's tray battery,
    lot 10) as a .bmp file: the DIB header and palette as stored, the
    frame's rows copied untouched. The strip's black ground is the
    resource's own; the host keys it out in memory."""
    resources = _pe_resources(data, source)
    dib = resources.get((2, ident))
    if dib is None:
        raise ValueError(f"{source}: no bitmap resource {ident}")
    header, width, height, _planes, bpp, compression = struct.unpack_from("<IiiHHI", dib, 0)
    if compression != 0 or width % frame_w or not 0 <= frame < width // frame_w:
        raise ValueError(f"{source}: bitmap {ident} is not a {frame_w}px strip")
    colors = struct.unpack_from("<I", dib, 32)[0] or (1 << bpp if bpp <= 8 else 0)
    pixels_at = header + colors * 4
    row_bytes = ((width * bpp + 31) // 32) * 4
    frame_row = ((frame_w * bpp + 31) // 32) * 4
    frame_bytes = frame_w * bpp // 8
    out = bytearray(dib[:pixels_at])
    struct.pack_into("<i", out, 4, frame_w)
    body = bytearray()
    for row in range(abs(height)):
        start = pixels_at + row * row_bytes + frame * frame_bytes
        body += dib[start:start + frame_bytes].ljust(frame_row, b"\x00")
    out += body
    file_header = b"BM" + struct.pack("<IHHI", 14 + len(out), 0, 0, 14 + pixels_at)
    return file_header + bytes(out)


def pe_bitmap(data, source, ident):
    """A bitmap resource (type 2) as a .bmp file: the DIB header, palette
    and rows exactly as stored, with the 14-byte file header Windows
    itself puts in front (lot 11, the logon bitmaps)."""
    dib = _pe_resources(data, source).get((2, ident))
    if dib is None:
        raise ValueError(f"{source}: no bitmap resource {ident}")
    header, _w, _h, _planes, bpp, _comp = struct.unpack_from("<IiiHHI", dib, 0)
    colors = struct.unpack_from("<I", dib, 32)[0] or (1 << bpp if bpp <= 8 else 0)
    pixels_at = header + colors * 4
    return b"BM" + struct.pack("<IHHI", 14 + len(dib), 0, 0, 14 + pixels_at) + dib


def pe_named(data, source, type_name, ident):
    """A named-type resource (UIFILE, IMAGE) byte for byte as stored."""
    blob = _pe_resources(data, source).get((type_name, ident))
    if blob is None:
        raise ValueError(f"{source}: no {type_name} resource {ident}")
    return blob


def pe_asset(data, source, what):
    """One `pe:` resource selector against a program file's bytes, shared
    by the ISO and WIM routes: icon/cursor groups, bitmap frames and
    whole bitmaps, and named resources (lot 11)."""
    kind, _, number = what.partition(":")
    if kind == "icon-index":
        return pe_group(data, source, 14, 3, index=int(number))
    if kind == "icon-id":
        return pe_group(data, source, 14, 3, ident=int(number))
    if kind == "cursor-id":
        return pe_group(data, source, 12, 1, ident=int(number))
    if kind == "bitmap-frame":
        ident, frame, frame_w = (int(part) for part in number.split("-"))
        return pe_bitmap_frame(data, source, ident, frame, frame_w)
    if kind == "bitmap-id":
        return pe_bitmap(data, source, int(number))
    if kind in ("uifile-id", "image-id"):
        return pe_named(data, source, kind.split("-")[0].upper(), int(number))
    raise ValueError(f"{source}#{what}: not a resource this reads")


def pe_group(data, source, group_type, image_type, index=None, ident=None):
    """An .ico (group 14, images 3) or .cur (group 12, images 1) assembled from
    the group at `index` in directory order, or with resource id `ident`."""
    resources = _pe_resources(data, source)
    groups = [(rid, blob) for (rtype, rid), blob in resources.items() if rtype == group_type]
    if ident is not None:
        chosen = [blob for rid, blob in groups if rid == ident]
        if not chosen:
            raise ValueError(f"{source}: no resource group {ident}")
        group = chosen[0]
    else:
        if index >= len(groups):
            raise ValueError(f"{source}: only {len(groups)} resource groups, no index {index}")
        group = groups[index][1]
    reserved, kind, count = struct.unpack_from("<HHH", group, 0)
    if reserved != 0 or kind not in (1, 2) or count == 0 or len(group) < 6 + count * 14:
        raise ValueError(f"{source}: a malformed icon/cursor group")
    out = bytearray(struct.pack("<HHH", 0, kind, count))
    images = []
    offset = 6 + count * 16
    for i in range(count):
        entry = group[6 + i * 14:6 + (i + 1) * 14]
        size, image_id = struct.unpack_from("<IH", entry, 8)
        image = resources.get((image_type, image_id))
        if image is None or len(image) < size:
            raise ValueError(f"{source}: a group image is missing or the wrong size")
        image = image[:size]  # NE resources are padded to their alignment
        if kind == 2:
            # A cursor image resource starts with its hotspot (two u16s) before
            # the bitmap; in a .cur file the hotspot lives in the directory
            # entry instead and the image is the bitmap alone -- the file
            # Windows assembles. The group's height byte is not the cursor's
            # height either; the bitmap header's (doubled, XOR+AND) is.
            if len(image) < 4 + 40:
                raise ValueError(f"{source}: a cursor image too small for its hotspot")
            hot_x, hot_y = struct.unpack_from("<HH", image, 0)
            bmp_height, = struct.unpack_from("<i", image, 4 + 8)
            height = abs(bmp_height) // 2
            head = bytes((entry[0], height if height < 256 else 0, entry[2], 0))
            out += head + struct.pack("<HHII", hot_x, hot_y, size - 4, offset)
            image = image[4:]
        else:
            out += entry[:12] + struct.pack("<I", offset)
        images.append(image)
        offset += len(image)
    for image in images:
        out += image
    return bytes(out)


# --- Reading one asset from the medium ---------------------------------------------

class Medium:
    """The ISO, read-only, with its cabinets cached: a cabinet folder shared by
    many wanted members (98's) is decompressed once, as far as needed."""

    def __init__(self, path):
        self.iso = Iso(path)
        self._cabinets = {}
        self._plain = {}
        self._external = {}
        self._quantum_set = None  # (TemporaryDirectory, {cab path: local path})
        self._quantum_streams = {}  # (cab path, folder) -> QuantumStream
        self._quantum_tool_refused = False  # the cascade failed once: read here

    def cabinet(self, path):
        if path not in self._cabinets:
            self._cabinets[path] = Cabinet(self.iso.read(path), path)
        return self._cabinets[path]

    def plain(self, source):
        """A file's original bytes from its stored form on the medium: a cabinet
        member, a single-file cabinet, SZDD, KWAJ, or stored plain."""
        if source in self._plain:
            return self._plain[source]
        if "!" in source:
            cab_path, member = source.split("!", 1)
            if cab_path not in self.iso.files:
                raise ValueError(f"{source}: {cab_path} is not on this ISO")
            cab = self.cabinet(cab_path)
            found = cab.members.get(member.lower())
            quantum = any((kind & 0x0F) == 2 for _o, _n, kind, _c in cab.folders)
            if quantum:
                # The tool first (far faster), this script's own Quantum
                # reader when the tool refuses or none stands -- the real
                # expand.exe refused the whole 95 OSR 2.5 set on the
                # owner's PC, 2026-12-21, while six eras built faithful.
                if (self._quantum_tool_refused
                        or os.environ.get("BEVEL_FRUTIVIA_INTERNAL_QUANTUM")
                        or external_tool("Quantum") is None):
                    out = self._quantum_internal(cab_path, member, found)
                else:
                    try:
                        out = self._quantum(cab_path, member)
                    except ValueError as error:
                        print(f"  (external tool refused {source}: {error}; "
                              "reading the Quantum folder here)", flush=True)
                        self._quantum_tool_refused = True
                        out = self._quantum_internal(cab_path, member, found)
            elif external_tool("Quantum") is not None:
                # A native tool (expand.exe on Windows, cabextract/7-Zip
                # elsewhere) decompresses LZX/MSZIP cabinets far faster
                # than this script's Python LZX; the bytes are the
                # member's own either way. If the tool refuses, the
                # internal reader below still stands.
                try:
                    out = self._quantum(cab_path, member)
                except ValueError as error:
                    print(f"  (external tool refused {source}: {error}; reading it here)", flush=True)
                    out = (self._stitched(cab_path, member, found)
                           if found is not None and found[2] >= 0xFFFD
                           else cab.member(member))
            elif found is not None and found[2] >= 0xFFFD:
                out = self._stitched(cab_path, member, found)
            else:
                out = cab.member(member)
        else:
            if source not in self.iso.files:
                raise ValueError(f"{source} is not on this ISO")
            stored = self.iso.read(source)
            if stored[:4] == b"MSCF":
                cab = Cabinet(stored, source)
                member = next(iter(cab.members)) if len(cab.members) == 1 else None
                if member is not None and external_tool("Quantum") is not None:
                    try:
                        out = cabinet_external(stored, source, member=member)
                    except ValueError as error:
                        print(f"  (external tool refused {source}: {error}; reading it here)", flush=True)
                        out = cab.only_member()
                else:
                    out = cab.only_member()
            elif stored[:4] == b"SZDD":
                out = szdd(stored)
            elif stored[:4] == b"KWAJ":
                out = cabinet_external(stored, source)
            else:
                out = stored  # stored plain: the bytes are already the asset's
        self._plain[source] = out
        return out

    def _quantum(self, cab_path, member):
        """A Quantum member (95's cabinets) through the external tool, with the
        whole cabinet set from the ISO beside it: members and folders continue
        across WIN95_*.CAB files, and the tool stitches them by name. The set
        is written to a temporary folder once and reused for every member --
        copying ~600 MB of cabinets per member (the old way) made the 95
        pack crawl and hammer the disk for nothing."""
        key = (cab_path, member.lower())
        if key in self._external:
            return self._external[key]
        tool = external_tool("Quantum")
        if tool is None:
            raise _tool_missing("Quantum", f"{cab_path}!{member}")
        if self._quantum_set is None:
            folder = cab_path.rpartition("/")[0]
            tmp = tempfile.TemporaryDirectory(prefix="era-assets-quantum-")
            local = {}
            for path in self.iso.files:
                if path.rpartition("/")[0] == folder and path.lower().endswith(".cab"):
                    dest = os.path.join(tmp.name, os.path.basename(path).lower())
                    with open(dest, "wb") as f:
                        f.write(self.iso.read(path))
                    local[path] = dest
            self._quantum_set = (tmp, local)
        tmp, local = self._quantum_set
        out_dir = os.path.join(
            tmp.name, "out-" + "".join(c if c.isalnum() else "-" for c in member.lower()))
        # The set's first cabinet, following the headers' previous-cabinet
        # names back to the start of the chain (95's: PRECOPY2.CAB): the
        # real expand.exe will not start mid-set, but walks the chain from
        # its first cabinet by those same names.
        by_name = {os.path.basename(p).lower(): p for p in local}
        first = cab_path
        while True:
            prev = self.cabinet(first).prev_name
            if not prev or prev.lower() not in by_name or by_name[prev.lower()] == first:
                break
            first = by_name[prev.lower()]
        self._external[key] = extract_with_tool(
            tool, local[cab_path], f"{cab_path}!{member}", member, out_dir,
            set_first=local[first])
        return self._external[key]

    def _quantum_internal(self, cab_path, member, found):
        """A Quantum member read here, stitching the folder across the
        cabinet set: a folder that is its cabinet's last continues into the
        next cabinet's first folder, the seam block split between them
        (95's WIN95_03 folder 1 runs on into WIN95_04 folder 0). A member
        marked continued-from-previous lives in the previous cabinet's last
        folder's stream. The decoded stream is kept and only grows."""
        if found is None:
            raise ValueError(f"{cab_path}!{member}: the cabinet does not hold {member}")
        size, offset, folder = found
        folder_of = {os.path.basename(p).lower(): p
                     for p in self.iso.files
                     if p.rpartition("/")[0] == cab_path.rpartition("/")[0]}
        start_cab, start_folder = cab_path, folder
        if folder >= 0xFFFD or folder == 0 and self.cabinet(cab_path).prev_name:
            prev = self.cabinet(cab_path).prev_name
            if prev and prev.lower() in folder_of:
                start_cab = folder_of[prev.lower()]
                start_folder = len(self.cabinet(start_cab).folders) - 1
        key = (start_cab, start_folder)
        stream = self._quantum_streams.get(key)
        if stream is None:
            cab = self.cabinet(start_cab)
            frames = list(cab._frames(start_folder))
            if start_folder == len(cab.folders) - 1 and cab.next_name:
                nxt = folder_of.get(cab.next_name.lower())
                if nxt is not None:
                    tail = self.cabinet(nxt)._frames(0)
                    seam = (frames[-1][0] + tail[0][0], tail[0][1])
                    frames = frames[:-1] + [seam] + tail[1:]
            kind = cab.folders[start_folder][2]
            stream = QuantumStream(frames, kind >> 8, f"{start_cab} folder {start_folder}")
            self._quantum_streams[key] = stream
        out = stream.extend(offset + size)
        if len(out) < offset + size:
            raise ValueError(f"{cab_path}!{member}: the Quantum stream ends early")
        return bytes(out[offset:offset + size])

    def _stitched(self, cab_path, member, found):
        """A member whose LZX folder continues into the next cabinet of the
        set (98's WIN98_25 -> WIN98_26, lot 10): the two folders' frames
        are one LZX stream; decompress it whole and slice the member."""
        size, offset, _folder = found
        head, sep, tail = cab_path.rpartition("_")
        number = int(tail.split(".")[0])
        next_path = f"{head}{sep}{number + 1:02d}.CAB"
        if next_path not in self.iso.files:
            raise ValueError(f"{cab_path}!{member}: continues into {next_path}, not on this ISO")
        first, second = self.cabinet(cab_path), self.cabinet(next_path)
        head_frames = first._frames(len(first.folders) - 1)
        tail_frames = second._frames(0)
        # The seam frame is split across the cabinets: its payload ends
        # the first cabinet and resumes at the second's first frame.
        seam = (head_frames[-1][0] + tail_frames[0][0], tail_frames[0][1])
        frames = head_frames[:-1] + [seam] + tail_frames[1:]
        kind = first.folders[-1][2]
        if kind & 0x0F != 3:
            raise ValueError(f"{cab_path}!{member}: a continued folder that is not LZX")
        stream = lzx_decompress([payload for payload, _ in frames], kind >> 8, offset + size)
        if len(stream) < offset + size:
            raise ValueError(f"{cab_path}!{member}: the stitched stream ends early")
        return stream[offset:offset + size]

    def asset(self, source):
        if source.startswith("pe:"):
            path, _, what = source[3:].rpartition("#")
            return pe_asset(self.plain(path), path, what)
        return self.plain(source)

    def describe(self, source):
        """For --list: where the asset is, its container form, and whether this
        machine can decompress it."""
        path = source[3:].split("#")[0] if source.startswith("pe:") else source
        if "!" in path:
            cab_path, member = path.split("!", 1)
            if cab_path not in self.iso.files:
                return "MISSING from this ISO"
            cab = self.cabinet(cab_path)
            found = cab.members.get(member.lower())
            if found is None:
                return f"MISSING member of {cab_path}"
            _size, _offset, folder = found
            if folder >= len(cab.folders):
                return "continues into another cabinet (not stitched)"
            form = cab.form(folder)
        else:
            if path not in self.iso.files:
                return "MISSING from this ISO"
            stored = self.iso.read(path)
            if stored[:4] == b"MSCF":
                cab = Cabinet(stored, path)
                form = cab.form(0) if cab.folders else "cabinet"
            elif stored[:4] in (b"SZDD", b"KWAJ"):
                form = stored[:4].decode()
            else:
                form = "plain"
        if form == "Quantum":
            return "Quantum (tool if present, else read here)"
        if form == "KWAJ" and external_tool(form) is None:
            return "KWAJ (needs expand.exe on Windows; not on this machine)"
        return form


# --- Vista/7: UDF + install.wim, read here in pure Python (lot 5) -----------------
#
# Measured against the owner's Vista SP2 x64 and Windows 7 Ultimate SP1 x64
# ISOs, 2026-12-16. The ISO's real tree is UDF (its ISO9660 tree is a stub):
# the anchor volume descriptor pointer at sector 256, partition and logical
# volume descriptors, type-1 partition maps, the file set descriptor's root
# ICB, file entries (tag 261) and directory file identifier descriptors
# (tag 257). sources/install.wim sits in several UDF extents of about 1 GB;
# reads map a WIM offset through them, so the WIM is never copied out.
#
# The WIM: a 208-byte header (MSWIM, LZX flag, 32 KiB chunks, four images
# on both media), an offset table of 50-byte entries (resource header,
# part number, reference count, the resource's SHA-1) and one metadata
# resource an image. The last image (Ultimate) is the one read. Its
# metadata is the security data (a total and an entry count) then a tree
# of dentries: length, attributes, security id, the children's offset,
# three timestamps, the file's SHA-1 at offset 64, and the name (a length
# at offset 100, UTF-16 at 102).
#
# A compressed resource is 32 KiB output segments; a table of (segments-1)
# u32 offsets leads it, a segment stored whole when it does not compress.
# Each segment carries its own LZX block header (type 3 bits: 1 verbatim,
# 2 aligned, 3 uncompressed; a flag bit: set, the block covers the
# segment, clear, a 16-bit block length follows) and fresh Huffman trees
# (the main tree is 256 + 30*8 elements), and the recent offsets reset
# with it; matches may still reach back into earlier segments. The E8
# call translation is undone per segment with a 16 MiB window. This
# decodes most resources to their recorded SHA-1 exactly -- and the ones
# it does not are skipped and reported, never written (see the header).

class _Udf:
    """The ISO's UDF tree, read-only, random access by sector."""

    def __init__(self, path):
        self.f = open(path, "rb")
        avdp = self._sector(256)
        if struct.unpack_from("<H", avdp, 0)[0] != 2:
            raise ValueError("no UDF anchor volume descriptor pointer at sector 256")
        vlen, vloc = struct.unpack_from("<II", avdp, 16)
        self.partitions = {}
        self.maps = []
        fsd_ad = None
        for i in range(vlen // 2048):
            d = self._sector(vloc + i)
            tag = struct.unpack_from("<H", d, 0)[0]
            if tag == 5:  # partition descriptor
                num = struct.unpack_from("<H", d, 22)[0]
                self.partitions[num] = struct.unpack_from("<II", d, 188)
            elif tag == 6:  # logical volume descriptor
                fsd_ad = struct.unpack_from("<IIH", d, 248)
                # Measured on both media: the map table's length, then the
                # number of maps (6 and 1: one type-1 map of 6 bytes).
                _mtlen, nmaps = struct.unpack_from("<II", d, 264)
                off = 440
                for _ in range(nmaps):
                    kind, length = d[off], d[off + 1]
                    if kind != 1:
                        raise ValueError(f"UDF partition map type {kind} is not handled")
                    self.maps.append(struct.unpack_from("<H", d, off + 4)[0])
                    off += length
        if fsd_ad is None:
            raise ValueError("no UDF logical volume descriptor")
        _length, block, pref = fsd_ad
        fsd = self._read_block(pref, block)
        if struct.unpack_from("<H", fsd, 0)[0] != 256:
            raise ValueError("no UDF file set descriptor")
        self.root = self._long_ad(fsd, 400)

    def _sector(self, n):
        self.f.seek(n * 2048)
        return self.f.read(2048)

    def _read_block(self, pref, block, count=1):
        start, _length = self.partitions[self.maps[pref]]
        self.f.seek((start + block) * 2048)
        return self.f.read(count * 2048)

    @staticmethod
    def _long_ad(d, off):
        length, block, pref = struct.unpack_from("<IIH", d, off)
        return (length & 0x3FFFFFFF, block, pref)

    def _extents(self, icb):
        _length, block, pref = icb
        d = self._read_block(pref, block)
        tag = struct.unpack_from("<H", d, 0)[0]
        if tag != 261:
            raise ValueError(f"UDF file entry tag {tag} is not handled")
        flags = struct.unpack_from("<H", d, 34)[0]
        info = struct.unpack_from("<Q", d, 56)[0]
        lea, lad = struct.unpack_from("<II", d, 168)
        alloc = d[176 + lea:176 + lea + lad]
        kind = flags & 7
        if kind == 3:  # the data is in the entry itself
            return info, None, alloc[:info]
        exts = []
        if kind == 0:  # short allocation descriptors
            for off in range(0, len(alloc), 8):
                length, pos = struct.unpack_from("<II", alloc, off)
                exts.append((length & 0x3FFFFFFF, pos, pref, length >> 30))
        elif kind == 1:  # long allocation descriptors
            for off in range(0, len(alloc), 16):
                length, pos, pr = struct.unpack_from("<IIH", alloc, off)
                exts.append((length & 0x3FFFFFFF, pos, pr, length >> 30))
        else:
            raise ValueError(f"UDF allocation type {kind} is not handled")
        return info, exts, None

    def read_file(self, icb):
        info, exts, embedded = self._extents(icb)
        if embedded is not None:
            return embedded
        out = bytearray()
        for length, block, pref, etype in exts:
            if etype == 1:  # a sparse extent reads as zeros
                out += b"\0" * length
            else:
                out += self._read_block(pref, block, (length + 2047) // 2048)[:length]
        return bytes(out[:info])

    def listdir(self, icb):
        data = self.read_file(icb)
        out = []
        off = 0
        while off + 38 <= len(data):
            if struct.unpack_from("<H", data, off)[0] != 257:
                break
            ln = data[off + 19]
            ficb = self._long_ad(data, off + 20)
            liu = struct.unpack_from("<H", data, off + 36)[0]
            raw = data[off + 38 + liu:off + 38 + liu + ln]
            if raw:
                name = raw[1:].decode("utf-16-be" if raw[0] == 16 else "latin1", "replace")
                out.append((name, ficb))
            off += (38 + liu + ln + 3) & ~3
        return out

    def find(self, path):
        icb = self.root
        for part in [p for p in path.split("/") if p]:
            for name, ficb in self.listdir(icb):
                if name.lower() == part.lower():
                    icb = ficb
                    break
            else:
                raise ValueError(f"{path}: no {part} on this ISO's UDF tree")
        return icb

    def extents_of(self, path):
        """(size, [(wim offset, length, ISO byte offset)]) for a file."""
        info, exts, embedded = self._extents(self.find(path))
        if embedded is not None:
            raise ValueError(f"{path} is embedded in its UDF entry; not a WIM")
        out = []
        pos = 0
        for length, block, pref, etype in exts:
            if etype == 1:
                raise ValueError(f"{path} has a sparse UDF extent; not handled")
            start, _l = self.partitions[self.maps[pref]]
            out.append((pos, length, (start + block) * 2048))
            pos += length
        return info, out


def _wim_reshdr(d, off):
    size = struct.unpack_from("<Q", d, off)[0] & ((1 << 56) - 1)
    flags = d[off + 7]
    offset, orig = struct.unpack_from("<QQ", d, off + 8)
    return size, flags, offset, orig


def _e8_undo(segment):
    """Undo LZX's E8 call translation on one 32 KiB segment. The WIM form's
    translation size is fixed at 12,000,000 (lot 10, 2026-12-17: with it,
    main.cpl, SndVol.exe, pnidui.dll and kin match their recorded SHA-1;
    the 16 MiB guessed in lot 5 did not). A stored chunk never comes here:
    it is the original bytes already."""
    out = bytearray(segment)
    size = 12000000
    i = 0
    while i < len(out) - 10:
        i = out.find(0xE8, i, len(out) - 10)
        if i < 0:
            break
        v = struct.unpack_from("<i", out, i + 1)[0]
        if -i <= v < size:
            struct.pack_into("<i", out, i + 1, v - i if v >= 0 else v + size)
        i += 5
    return bytes(out)


def _wim_lzx(segments, total):
    """One WIM resource's LZX segments decoded to `total` bytes (see above).
    `segments` is consumed lazily and each segment's E8 undo runs as it is
    produced: the metadata resource is tens of megabytes, and holding every
    compressed segment plus a second full copy of the output (the old way)
    is what a 32-bit Python on the owner's machine chokes on."""
    out = bytearray()
    for seg_i, data in enumerate(segments):
        seg_start = len(out)
        want = min(32768, total - seg_i * 32768)
        if len(data) >= want:  # stored whole: the original bytes, no E8 undo
            out += data[:want]
            continue
        main_lens = [0] * (256 + 30 * 8)
        len_lens = [0] * 249
        recent = [1, 1, 1]
        bits = _Bits(data)
        seg_end = len(out) + want
        while len(out) < seg_end:
            block_type = bits.get(3)
            flag = bits.get(1)
            block_len = 32768 if flag else bits.get(16)
            if block_type == 3:  # uncompressed: the recent offsets, then raw
                bits.align_word()
                raw = bytearray()
                while bits.n >= 16:
                    word = bits.get(16)
                    raw += bytes((word & 0xFF, word >> 8))
                if bits.n == 8:
                    raw.append(bits.get(8))
                raw += bits.raw[bits.wi * 2:]
                recent = list(struct.unpack_from("<III", raw, 0))
                take = min(block_len, seg_end - len(out))
                out += raw[12:12 + take]
                rest = raw[12 + block_len + (block_len & 1):]
                if rest and len(out) < seg_end:
                    bits = _Bits(bytes(rest))
                continue
            aligned_h = None
            if block_type == 2:
                aligned_h = _Huff([bits.get(3) for _ in range(8)])
            elif block_type != 1:
                raise ValueError(f"LZX block type {block_type} in a WIM segment")
            main_lens = _lzx_read_lens(bits, main_lens[:256], 256) + \
                _lzx_read_lens(bits, main_lens[256:], 30 * 8)
            len_lens = _lzx_read_lens(bits, len_lens, 249)
            main_h = _Huff(main_lens)
            len_h = _Huff(len_lens)
            block_end = min(seg_end, len(out) + block_len)
            fast = main_h.fast
            words, wi, buf, n = bits.words, bits.wi, bits.buf, bits.n
            while len(out) < block_end:
                while n < 12:
                    word = words[wi] if wi < len(words) else 0
                    wi += 1
                    buf = (buf << 16) | word
                    n += 16
                packed = fast[(buf >> (n - 12)) & 0xFFF]
                if packed >= 0:
                    n -= packed & 15
                    sym = packed >> 4
                else:
                    bits.wi, bits.buf, bits.n = wi, buf, n
                    sym = main_h.decode(bits)
                    wi, buf, n = bits.wi, bits.buf, bits.n
                if sym < 256:
                    out.append(sym)
                    continue
                bits.wi, bits.buf, bits.n = wi, buf, n
                sym -= 256
                slot, length = sym // 8, sym % 8
                if length == 7:
                    length += len_h.decode(bits)
                length += 2
                if slot < 3:
                    offset = recent[slot]
                    if slot == 1:
                        recent[1] = recent[0]
                    elif slot == 2:
                        recent[2] = recent[0]
                    recent[0] = offset
                else:
                    extra = _LZX_EXTRA[slot]
                    if aligned_h is not None and extra >= 3:
                        value = (bits.get(extra - 3) << 3) | aligned_h.decode(bits)
                    else:
                        value = bits.get(extra)
                    offset = _LZX_BASE[slot] + value - 2
                    recent = [offset, recent[0], recent[1]]
                wi, buf, n = bits.wi, bits.buf, bits.n
                start = len(out) - offset
                if start < 0:
                    zeros = min(length, -start)
                    out += b"\0" * zeros
                    length -= zeros
                    start = 0
                    if length == 0:
                        continue
                if offset >= length:
                    out += out[start:start + length]
                else:
                    pattern = bytes(out[start:])
                    out += (pattern * ((length + offset - 1) // offset))[:length]
            bits.wi, bits.buf, bits.n = wi, buf, n
        out[seg_start:seg_start + want] = _e8_undo(bytes(out[seg_start:seg_start + want]))
    return bytes(out)


class Wim:
    """sources/install.wim on the ISO, read in place through its UDF extents."""

    def __init__(self, iso_path):
        self.f = open(iso_path, "rb")
        try:
            self.udf = _Udf(iso_path)
            self.size, self.exts = self.udf.extents_of("sources/install.wim")
        except (ValueError, struct.error, KeyError) as udf_error:
            # Some media (measured 2026-12-21: the owner's Vista Ultimate
            # SP2 x64) carry no UDF tree at all -- the real tree is
            # ISO9660 and install.wim is one extent in it. Read it there.
            self.udf = None
            iso = Iso(iso_path)
            found = iso.files.get("SOURCES/INSTALL.WIM")
            if found is None:
                raise ValueError(
                    "this ISO has no sources/install.wim this extractor can read "
                    f"(UDF: {udf_error}; ISO9660 tree has no SOURCES/INSTALL.WIM) -- "
                    "is it a Vista/7 installation ISO?")
            extent, size = found
            self.size, self.exts = size, [(0, size, extent * 2048)]
        hdr = self.read(0, 208)
        if hdr[:8] != b"MSWIM\0\0\0":
            raise ValueError("sources/install.wim does not start with the WIM magic")
        self.flags, self.chunk = struct.unpack_from("<II", hdr, 16)
        if self.chunk != 32768:
            raise ValueError(f"WIM chunk size {self.chunk} is not handled")
        size, _flags, offset, _orig = _wim_reshdr(hdr, 48)
        table = self.read(offset, size)
        self.resources = {}  # SHA-1 -> (size, flags, offset, original size)
        self.metas = []
        for i in range(len(table) // 50):
            entry = table[i * 50:(i + 1) * 50]
            res = _wim_reshdr(entry, 0)
            sha = entry[30:50]
            self.resources[sha] = res
            if res[1] & 2:  # a metadata resource
                self.metas.append((res, sha))
        if not self.metas:
            raise ValueError("the WIM has no metadata resource")
        # The last image (Ultimate on both media) is the one read.
        self._metadata = self._resource(self.metas[-1][0])
        self._files = None

    def read(self, off, n):
        out = bytearray()
        while n > 0:
            for pos, length, iso_off in self.exts:
                if pos <= off < pos + length:
                    take = min(n, pos + length - off)
                    self.f.seek(iso_off + (off - pos))
                    out += self.f.read(take)
                    off += take
                    n -= take
                    break
            else:
                raise ValueError(f"WIM offset {off} is outside install.wim")
        return bytes(out)

    def _resource(self, res):
        size, flags, offset, orig = res
        if not flags & 4:  # stored plain
            return self.read(offset, size)
        nchunks = (orig + 32767) // 32768
        if nchunks == 1:
            return _wim_lzx([self.read(offset, size)], orig)
        table = self.read(offset, (nchunks - 1) * 4)
        offs = [0] + list(struct.unpack("<%dI" % (nchunks - 1), table)) + [size - (nchunks - 1) * 4]
        base = offset + (nchunks - 1) * 4
        segments = (self.read(base + offs[i], offs[i + 1] - offs[i]) for i in range(nchunks))
        return _wim_lzx(segments, orig)

    def _dentries(self, meta, subdir):
        out = []
        off = subdir
        while 0 < off < len(meta):
            length, _attrs, _secid, sub = struct.unpack_from("<QIiQ", meta, off)
            if length < 102:
                break
            name_len = struct.unpack_from("<H", meta, off + 100)[0]
            name = meta[off + 102:off + 102 + name_len].decode("utf-16-le", "replace")
            out.append((name, sub, meta[off + 64:off + 84]))
            off = (off + length + 7) & ~7
        return out

    def file_sha(self, path):
        """The SHA-1 the metadata records for `path` in the last image."""
        meta = self._metadata
        total, _entries = struct.unpack_from("<II", meta, 0)
        _length, _attrs, _secid, subdir = struct.unpack_from("<QIiQ", meta, total)
        parts = [p for p in path.split("/") if p]
        for depth, part in enumerate(parts):
            for name, sub, sha in self._dentries(meta, subdir):
                if name.lower() == part.lower():
                    if depth == len(parts) - 1:
                        return sha
                    subdir = sub
                    break
            else:
                raise ValueError(f"{path}: no {part} in the WIM's last image")
        raise ValueError(f"{path}: empty path")

    def asset(self, path):
        """A file's original bytes, verified against the WIM's own SHA-1."""
        sha = self.file_sha(path)
        res = self.resources.get(sha)
        if res is None:
            raise ValueError(f"{path}: its SHA-1 is not in the WIM offset table")
        data = self._resource(res)
        if hashlib.sha1(data).digest() != sha:
            raise ValueError(
                f"{path}: decoded bytes do not match the WIM's recorded SHA-1; "
                "skipped rather than written unverified")
        return data


def wim_extract(iso_path, wanted):
    """Pulls only `wanted` sources out of sources/install.wim, each file
    verified against the SHA-1 the WIM records. A source may be a path
    or `pe:<path>#icon-id:<n>` / `#icon-index:<n>` / `#cursor-id:<n>`
    (lot 10): the program file is decoded once, verified, and the icon
    group assembled byte for byte from its resources. Returns
    {source: bytes}; a source that cannot be verified is reported and
    left out, never written."""
    wim = Wim(iso_path)
    got = {}
    # Icon sources grouped by their carrier file: shell32/imageres/explorer
    # are decoded once, their icons taken, then the carrier is dropped
    # before the next one -- never all of them in memory at once.
    carriers = {}
    for source in wanted:
        if source.startswith("pe:"):
            carriers.setdefault(source[3:].rpartition("#")[0], []).append(source)
    for path, sources in carriers.items():
        try:
            data = wim.asset(path)
        except (ValueError, struct.error) as error:
            for source in sources:
                print(f"  ! {source}: {error}")
            continue
        for source in sources:
            try:
                got[source] = pe_asset(data, path, source[3:].rpartition("#")[2])
            except (ValueError, struct.error) as error:
                print(f"  ! {source}: {error}")
        del data
    for source in wanted:
        if source.startswith("pe:"):
            continue
        try:
            got[source] = wim.asset(source)
        except (ValueError, struct.error) as error:
            print(f"  ! {source}: {error}")
    return got



# --- Caption buttons from the era's own aero.msstyles (Athrio, 2026-12-23) ----
# "Todas as janelas adaptadas de cada era do Windows 7 e Vista estão com os
# botões essenciais de janela recriados por você, e não estão extraidos nem
# usando nada da ISO." The caption buttons (close/minimize/maximize/restore/
# help, every state) and the glass frame's own pictures are therefore cut
# from the person's aero.msstyles, locally, into <era>/caption/: the DWM
# atlas (the STREAM resource DWMWindow part 0 names as DISKSTREAM) cropped
# by each part's ATLASRECT (property 8002 in VARIANT NORMAL, class/part ids
# from CMAP), and the Basic (no-DWM) Window parts' IMAGE pictures. Crops are
# written as 32-bit BMPs (the core decodes BMP with alpha; the atlas PNG is
# decoded here, in memory, pixels untouched -- no resize, no recolour).
# Nothing Microsoft is committed or shipped; the manifest pins every crop.

# DWMWindow part -> pack name (part ids measured in both reference themes;
# Vista and 7 share this numbering for the caption/frame parts).
CAPTION_DWM_PARTS = {
    3: "caption/button-active", 4: "caption/button-inactive",
    5: "caption/button-active-end", 6: "caption/button-inactive-end",
    7: "caption/close-active", 8: "caption/close-inactive",
    9: "caption/close-alone-active", 10: "caption/close-alone-inactive",
    11: "caption/close-glow", 16: "caption/button-glow",
    12: "caption/glyph-close", 17: "caption/glyph-help",
    21: "caption/glyph-maximize", 25: "caption/glyph-minimize",
    29: "caption/glyph-restore",
    33: "caption/frame-left", 41: "caption/frame-right",
    1: "caption/frame-bottom", 56: "caption/frame-top",
}
# Window (Basic) part -> (button name, glyph name or None): IMAGEFILE (3001)
# and the glyph file (3002) the VARIANT table names for the part.
CAPTION_BASIC_PARTS = {
    1: ("caption/basic-caption", None),
    7: ("caption/basic-frame-left", None),
    8: ("caption/basic-frame-right", None),
    9: ("caption/basic-frame-bottom", None),
    15: ("caption/basic-minimize", "caption/basic-glyph-minimize"),
    17: ("caption/basic-maximize", "caption/basic-glyph-maximize"),
    18: ("caption/basic-close", "caption/basic-glyph-close"),
    21: ("caption/basic-restore", "caption/basic-glyph-restore"),
    23: ("caption/basic-help", "caption/basic-glyph-help"),
}

def _png_rgba(data, source):
    """An 8-bit RGBA/RGB PNG decoded to (width, height, rows of RGBA bytes),
    filters undone, pixels untouched. Anything else is refused by name."""
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"{source}: not a PNG")
    pos, idat, width, height, depth, colour = 8, b"", 0, 0, 0, 0
    while pos + 8 <= len(data):
        size, kind = struct.unpack_from(">I4s", data, pos)
        chunk = data[pos + 8:pos + 8 + size]
        if kind == b"IHDR":
            width, height, depth, colour = struct.unpack_from(">IIBB", chunk)
        elif kind == b"IDAT":
            idat += chunk
        elif kind == b"IEND":
            break
        pos += 12 + size
    if depth != 8 or colour not in (2, 6) or not width or not height:
        raise ValueError(f"{source}: PNG depth {depth} colour {colour} not read here")
    bpp = 4 if colour == 6 else 3
    raw = zlib.decompress(idat)
    stride = width * bpp
    rows, prev, at = [], bytearray(stride), 0
    for _y in range(height):
        kind = raw[at]
        line = bytearray(raw[at + 1:at + 1 + stride])
        at += 1 + stride
        for x in range(stride):
            left = line[x - bpp] if x >= bpp else 0
            up = prev[x]
            up_left = prev[x - bpp] if x >= bpp else 0
            if kind == 1:
                line[x] = (line[x] + left) & 255
            elif kind == 2:
                line[x] = (line[x] + up) & 255
            elif kind == 3:
                line[x] = (line[x] + (left + up) // 2) & 255
            elif kind == 4:
                p = left + up - up_left
                pa, pb, pc = abs(p - left), abs(p - up), abs(p - up_left)
                pred = left if pa <= pb and pa <= pc else up if pb <= pc else up_left
                line[x] = (line[x] + pred) & 255
            elif kind != 0:
                raise ValueError(f"{source}: PNG filter {kind}")
        if bpp == 3:
            rgba = bytearray(width * 4)
            for x in range(width):
                rgba[x * 4:x * 4 + 3] = line[x * 3:x * 3 + 3]
                rgba[x * 4 + 3] = 255
            rows.append(bytes(rgba))
        else:
            rows.append(bytes(line))
        prev = line
    return width, height, rows

def _bmp32(width, height, rows):
    """Rows of RGBA (top first) as a top-down 32-bit BMP file, alpha kept."""
    body = b"".join(
        b"".join(bytes((row[x * 4 + 2], row[x * 4 + 1], row[x * 4], row[x * 4 + 3]))
                 for x in range(width))
        for row in rows)
    header = struct.pack("<IiiHHIIiiII", 40, width, -height, 1, 32, 0,
                         len(body), 2835, 2835, 0, 0)
    return b"BM" + struct.pack("<IHHI", 14 + len(header) + len(body), 0, 0,
                               14 + len(header)) + header + body

def _crop_bmp(picture, rect, source):
    width, height, rows = picture
    left, top, right, bottom = rect
    if not (0 <= left < right <= width and 0 <= top < bottom <= height):
        raise ValueError(f"{source}: atlas rect {rect} outside {width}x{height}")
    return _bmp32(right - left, bottom - top,
                  [row[left * 4:right * 4] for row in rows[top:bottom]])

def caption_assets(theme, era):
    """{pack name: BMP bytes} for the caption/frame pictures of one
    aero.msstyles, with a note line naming every part's origin. Raises
    ValueError with the reason when the theme cannot be read; the caller
    reports it and the pack stands without caption art (reduced mode)."""
    resources = _pe_resources(theme, "aero.msstyles")
    cmap = resources.get(("CMAP", "CMAP"))
    variant = resources.get(("VARIANT", "NORMAL"))
    if cmap is None or variant is None:
        raise ValueError("aero.msstyles: no CMAP/VARIANT resources")
    classes = [c for c in cmap.decode("utf-16-le", "replace").split("\0") if c]
    # Property records: 32-byte header (name, type, class, part, state,
    # short flag, reserved, size), then the value padded to 8. A short
    # flag carries the value itself (IMAGEFILE's resource id, DISKSTREAM's).
    props = {}
    cur = 0
    while cur + 32 <= len(variant):
        name, _typ, cls, part, state, short, _res, size = \
            struct.unpack_from("<8i", variant, cur)
        cur += 32
        if short:
            value = short
        else:
            payload = variant[cur:cur + size]
            if size == 16:
                value = struct.unpack_from("<4i", payload)
            elif size == 4:
                value = struct.unpack_from("<i", payload)[0]
            else:
                value = payload
            cur = (cur + size + 7) & ~7
        if cls < len(classes):
            props.setdefault((classes[cls], part, state), {})[name] = value
    dwm = {part: p for (cls, part, state), p in props.items()
           if cls == "DWMWindow" and state == 0}
    stream_id = dwm.get(0, {}).get(213)  # DISKSTREAM: the atlas resource id
    atlas_png = resources.get(("STREAM", stream_id))
    if atlas_png is None:
        raise ValueError(f"aero.msstyles: no STREAM {stream_id} DWM atlas")
    atlas = _png_rgba(atlas_png, f"aero.msstyles STREAM {stream_id}")
    out, notes = {}, []
    for part, name in sorted(CAPTION_DWM_PARTS.items()):
        rect = dwm.get(part, {}).get(8002)  # ATLASRECT
        if rect is None:
            notes.append(f"@caption-missing = {name} (DWMWindow part {part} "
                         "has no ATLASRECT in this theme)")
            continue
        out[name] = _crop_bmp(atlas, rect, f"DWMWindow part {part}")
        count = dwm[part].get(2401, 1)  # IMAGECOUNT: states stacked
        margins = dwm[part].get(3601)  # SIZINGMARGINS (left, right, top, bottom)
        notes.append(f"@caption-{name} = DWMWindow part {part} ATLASRECT "
                     f"{rect} in STREAM {stream_id}, {count} state(s), "
                     f"sizing margins {margins}")
    window = {part: p for (cls, part, state), p in props.items()
              if cls == "Window" and state == 0}
    for part, (name, glyph) in sorted(CAPTION_BASIC_PARTS.items()):
        for prop, target in ((3001, name), (3002, glyph)):
            if target is None:
                continue
            image_id = window.get(part, {}).get(prop)
            png = resources.get(("IMAGE", image_id))
            if png is None:
                notes.append(f"@caption-missing = {target} (Window part {part} "
                             f"property {prop} names IMAGE {image_id}, absent)")
                continue
            picture = _png_rgba(png, f"aero.msstyles IMAGE {image_id}")
            out[target] = _bmp32(picture[0], picture[1], picture[2])
            count = window[part].get(2401, 1)
            notes.append(f"@caption-{target} = Window part {part} IMAGE "
                         f"{image_id} {picture[0]}x{picture[1]}, {count} state(s) "
                         "(premultiplied colours, as stored)")
    return out, notes


# --- The real Explorer (Athrio, 2026-12-22) -----------------------------------
# No recreated Explorer for Vista/7: the real explorer.exe from the person's
# own ISO runs from the pack, explorer7-style (world-windows-federation/
# explorer7, GPL-3.0, studied read-only 2026-12-22: it extracts explorer.exe,
# its mui and shell32's mui from install.wim, renames the SHLWAPI/OLE32/
# EXPLORERFRAME imports of the local copy to its wrapper wrp64.dll, and
# keeps a theme folder beside it). Here the same set is extracted locally
# into <era>/explorer-real/ -- never committed, never shipped -- the
# original stays byte for byte (explorer-original.exe), and the copy that
# runs (explorer.exe) differs only in those import names, renamed to
# wrp64.dll (Vista: BROWSEUI too, its explorerframe; DUI70 too when its
# imported names are exactly the four the wrapper carries, because
# Vista/7's InitProcessPriv call has four arguments and the host
# DUI70's has five -- 2026-12-23, after the forwarding-only wrapper
# fell back in both eras). Bevel's own wrp64.dll
# (platform/win/explorer-wrapper/, compatibility hooks and a log) is
# copied beside it by the host at launch. No system file is touched.
# A pack extracted before the DUI70 rename must be re-extracted; the
# manifest's @renamed-imports line says which names were renamed.
EXPLORER_REAL = {
    "Windows/explorer.exe": "explorer-original.exe",
    "Windows/en-US/explorer.exe.mui": "en-US/explorer.exe.mui",
    "Windows/System32/en-US/shell32.dll.mui": "en-US/shell32.dll.mui",
    "Windows/Resources/Themes/Aero/aero.msstyles": "theme/aero.msstyles",
    "Windows/Resources/Themes/Aero/en-US/aero.msstyles.mui":
        "theme/en-US/aero.msstyles.mui",
}
EXPLORER_IMPORT_RENAMES = (b"SHLWAPI.dll", b"ole32.dll",
                           b"EXPLORERFRAME.dll", b"BROWSEUI.dll")
# DUI70 is renamed only when every name explorer.exe imports from it is
# one wrp64.dll exports (InitProcessPriv reimplemented with the host's
# five-argument call, the other three forwarded). Renaming it blind
# would trade a garbage fifth argument for 0xC0000139 (entry point not
# found) on an edition that imports more of DUI70; then the manifest
# names what it imports and the host DUI70 stays in charge.
DUI70_WRAPPER_EXPORTS = {b"InitProcessPriv", b"UnInitProcessPriv",
                         b"InitThread", b"UnInitThread"}

# --- The real tray components (Athrio, 2026-12-23) ---------------------------
# "Eu nao quero coisa recriada na bandeja. Eu quero extraido da ISO e
# portado para o Windows 11 sem mudar os arquivos." Same arrangement as
# the real Explorer: the era's own tray binaries are extracted locally
# from the person's ISO into <era>/tray-real/, originals byte for byte
# (*-original.*), and the copies that run differ only in import names
# renamed to our wrp64.dll (Vista/7 x64). Nothing Microsoft is committed
# or shipped; no system file is touched.
#   volume:  SndVol.exe (Vista/7, flyout with -f, mixer with -r/plain)
#            sndvol32.exe (XP x86, tray volume with /t, mixer plain)
#   network: van.dll RunVANW/RunVANUI (Vista/7 View Available Networks,
#            the flyout the tray icon opened), pnidui.dll beside it;
#            ncpa.cpl + netshell.dll + wzcdlg.dll (XP Network Connections)
#   battery: powercfg.cpl (the era Power Options applet, CPlApplet in
#            all three eras) + batmeter.dll/powercpl.dll beside it.
# XP's binaries are x86 and run under WOW64; wrp64.dll is x64 and cannot
# wrap them, so XP copies keep their host imports and only BatMeter.dll
# is renamed to the extracted local copy (batmetr.dll) so powercfg.cpl
# loads the era's own battery meter, not the host's. That limit is named
# in the manifest (@xp-note) and docs/windows-parity.md.
TRAY_REAL_WIM = {
    "Windows/System32/SndVol.exe": "SndVol-original.exe",
    "Windows/System32/en-US/SndVol.exe.mui": "en-US/SndVol.exe.mui",
    "Windows/System32/van.dll": "van-original.dll",
    "Windows/System32/en-US/van.dll.mui": "en-US/van.dll.mui",
    "Windows/System32/pnidui.dll": "pnidui-original.dll",
    "Windows/System32/en-US/pnidui.dll.mui": "en-US/pnidui.dll.mui",
    "Windows/System32/batmeter.dll": "batmeter.dll",
    "Windows/System32/en-US/batmeter.dll.mui": "en-US/batmeter.dll.mui",
    "Windows/System32/powercfg.cpl": "powercfg-original.cpl",
    "Windows/System32/en-US/powercfg.cpl.mui": "en-US/powercfg.cpl.mui",
    "Windows/System32/powercpl.dll": "powercpl-original.dll",
    "Windows/System32/en-US/powercpl.dll.mui": "en-US/powercpl.dll.mui",
    "Windows/System32/mmsys.cpl": "mmsys-original.cpl",
    "Windows/System32/en-US/mmsys.cpl.mui": "en-US/mmsys.cpl.mui",
}
# Running copies for Vista/7: stored original -> copy that runs, imports
# renamed to wrp64.dll by patch_explorer_imports (DUI70 gated as there).
TRAY_REAL_WIM_RUNNING = {
    "SndVol-original.exe": "SndVol.exe",
    "van-original.dll": "van.dll",
    "pnidui-original.dll": "pnidui.dll",
    "powercfg-original.cpl": "powercfg.cpl",
    "powercpl-original.dll": "powercpl.dll",
    "mmsys-original.cpl": "mmsys.cpl",
}
TRAY_REAL_XP = {
    "I386/SNDVOL32.EX_": "sndvol32-original.exe",
    "I386/POWERCFG.CP_": "powercfg-original.cpl",
    "I386/BATMETER.DL_": "batmeter-original.dll",
    "I386/NCPA.CP_": "ncpa-original.cpl",
    "I386/NETSHELL.DL_": "netshell.dll",
    "I386/WZCDLG.DL_": "wzcdlg.dll",
    "I386/MMSYS.CP_": "mmsys-original.cpl",
}
TRAY_REAL_XP_RUNNING = {
    "sndvol32-original.exe": "sndvol32.exe",
    "powercfg-original.cpl": "powercfg.cpl",
    "ncpa-original.cpl": "ncpa.cpl",
    "mmsys-original.cpl": "mmsys.cpl",
}

def patch_explorer_imports(data, renames=None, wrapper=b"wrp64.dll"):
    """The local copy explorer.exe runs as: the wrapper imports renamed
    to wrp64.dll in the import directories themselves -- regular and
    delay-load (the name strings occur elsewhere in the file too; only
    the descriptors' own names change, shorter name NUL-padded).
    Returns (patched, renamed, notes); notes are manifest lines naming
    the DUI70 decision, so a pack that still needs re-extraction or an
    edition importing more of DUI70 is visible without a hex editor."""
    patched = bytearray(data)
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    sections = struct.unpack_from("<H", data, pe + 6)[0]
    opt_size = struct.unpack_from("<H", data, pe + 20)[0]
    opt = pe + 24
    magic = struct.unpack_from("<H", data, opt)[0]
    pe32plus = magic == 0x20B
    dirs = opt + (112 if pe32plus else 96)
    image_base = struct.unpack_from("<Q" if pe32plus else "<I", data,
                                    opt + (24 if pe32plus else 28))[0]
    spans = []
    for i in range(sections):
        at = opt + opt_size + i * 40
        vsize, vaddr, rsize, rptr = struct.unpack_from("<IIII", data, at + 8)
        spans.append((vaddr, max(vsize, rsize), rptr))
    def offset(rva):
        for vaddr, size, rptr in spans:
            if vaddr <= rva < vaddr + size:
                return rptr + (rva - vaddr)
        return rva
    def imported_names(thunk_rva):
        """(names, ordinals) one descriptor imports, for the DUI70 gate."""
        names, ordinals = [], []
        if not thunk_rva:
            return names, ordinals
        at = offset(thunk_rva)
        width = 8 if pe32plus else 4
        flag = 1 << (63 if pe32plus else 31)
        while True:
            value = struct.unpack_from("<Q" if pe32plus else "<I",
                                       data, at)[0]
            if not value:
                break
            if value & flag:
                ordinals.append(value & 0xFFFF)
            else:
                name_at = offset(value & 0x7FFFFFFF) + 2  # past the hint
                names.append(data[name_at:data.index(b"\0", name_at)])
            at += width
        return names, ordinals
    renamed, notes = [], []
    # (directory index, descriptor size, name field, thunk field)
    for index, size, name_field, thunk_field, delay in (
            (1, 20, 12, 0, False),      # IMAGE_DIRECTORY_ENTRY_IMPORT
            (13, 32, 4, 16, True)):     # ..._DELAY_IMPORT
        dir_rva = struct.unpack_from("<I", data, dirs + index * 8)[0]
        if not dir_rva:
            continue
        desc = offset(dir_rva)
        while True:
            fields = struct.unpack_from("<" + "I" * (size // 4), data, desc)
            if not any(fields):
                break
            name_rva = fields[name_field // 4]
            thunk_rva = fields[thunk_field // 4]
            if delay and not fields[0] & 1:
                # Old-style delay descriptors carry virtual addresses.
                name_rva -= image_base
                thunk_rva = thunk_rva - image_base if thunk_rva else 0
            elif not delay and not thunk_rva:
                thunk_rva = fields[4]  # FirstThunk when no ILT stands
            at = offset(name_rva)
            end = data.index(b"\0", at)
            name = data[at:end]
            if renames is not None:
                target = renames.get(name.lower())
                rename = target is not None
            else:
                target = wrapper
                rename = name in EXPLORER_IMPORT_RENAMES
            if renames is None and name.lower() == b"dui70.dll":
                names, ordinals = imported_names(thunk_rva)
                shown = ", ".join(
                    [n.decode(errors="replace") for n in names] +
                    [f"@{o}" for o in ordinals]) or "(none)"
                rename = (not ordinals
                          and set(names) <= DUI70_WRAPPER_EXPORTS)
                notes.append(
                    f"@dui70-imports{' (delay)' if delay else ''} = {shown}"
                    + ("" if rename else
                       " -- DUI70 not renamed, the wrapper does not "
                       "carry all of these"))
            if rename and target is not None and len(name) >= len(target):
                patched[at:end + 1] = (target + b"\0"
                                       + b"\0" * (len(name) - len(target)))
                renamed.append(name.decode() + (" (delay)" if delay
                                                else ""))
            desc += size
    return bytes(patched), renamed, notes


# The best official edition of each era (Athrio, 2026-12-21): the extractor
# recognizes them by medium markers first, the file name second, and records
# what it recognized in the manifest (@edition). Recognition never gates
# extraction: another edition of the era still builds its pack, reported.
EDITIONS = {
    "win31": "Windows 3.11 for Workgroups",
    "win95": "Windows 95 OSR 2.5",
    "win98": "Windows 98 Second Edition",
    "win2000": "Windows 2000 Professional SP4",
    "winxp": "Windows XP Professional SP3 x86",
    "vista": "Windows Vista Ultimate SP2 x64",
    "win7": "Windows 7 Ultimate SP1 x64",
}

def recognize_edition(era, files, iso_name):
    name = iso_name.lower()
    have = {f.upper() for f in files}
    def named(*words):
        return all(w in name for w in words)
    if era == "win31" and (named("3.11") or named("311") or "workgroup" in name
                           or "wfw" in name or "WFWSETUP.DL_" in have):
        return EDITIONS[era]  # WFWSETUP is Workgroups' own setup file
    if era == "win95" and ("osr" in name or any(f.startswith("WIN95/OSR") for f in have)):
        return EDITIONS[era]
    if era == "win98" and (named("second") or named("98se") or named("98_se")):
        return EDITIONS[era]
    if era == "win2000" and ("I386/SETUPLDR.BIN" in have or named("2000")) and ("sp4" in name or "service_pack_4" in name):
        return EDITIONS[era]
    if era == "winxp" and "WIN51IP.SP3" in have:
        return EDITIONS[era]  # WIN51IP.SP3 is Pro SP3's own marker file
    if era == "vista" and named("vista", "ultimate") and ("sp2" in name or "service_pack_2" in name):
        return EDITIONS[era]
    if era == "win7" and named("7", "ultimate") and ("sp1" in name or "service_pack_1" in name):
        return EDITIONS[era]
    return None

def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--era", required=True, choices=sorted(ERAS))
    ap.add_argument("--iso", required=True)
    ap.add_argument("--out", help="the pack root (the data folder's assets/)")
    ap.add_argument("--hashes", help="a sha256sum file the ISO must match (isos-sha256.txt)")
    ap.add_argument("--only", help="extract only names with this prefix (e.g. logon/)")
    ap.add_argument("--user-pictures", action="append", default=[],
                    help="the person's own account pictures for this era: a folder or a "
                         ".zip (repeatable; e.g. the HD packs Athrio sent 2026-12-17). "
                         "Copied byte for byte, pinned in the manifest. Known era names "
                         "land on the era's own slots (usertileN -> logon/user-picture-"
                         "tile-N, 'Soccer Ball' -> XP's logon/user-picture-kick, "
                         "user/guest -> the default/guest picture), Edited/ copies win "
                         "over the plain ones, everything else becomes "
                         "logon/user-picture-custom-<name>")
    ap.add_argument("--list", action="store_true",
                    help="list the era's expected files, their container form, and whether this machine can read them")
    args = ap.parse_args()
    expected = ERAS[args.era]
    if args.only:
        expected = {n: v for n, v in expected.items() if n.startswith(args.only)}
        if not expected:
            raise SystemExit(f"no {args.era} asset name starts with {args.only}")

    before = sha256_file(args.iso)
    print(f"ISO sha256 (before): {before}")
    if args.hashes:
        known = {}
        for line in open(args.hashes, encoding="utf-8"):
            parts = line.split(None, 1)
            if len(parts) == 2:
                known[parts[1].strip().lstrip("*")] = parts[0]
        want = known.get(os.path.basename(args.iso))
        if want is None:
            raise SystemExit(f"{os.path.basename(args.iso)} is not in {args.hashes}")
        if want != before:
            raise SystemExit("the ISO does not match its recorded hash; refusing to extract from it")
        print("ISO matches its recorded hash")

    medium = Medium(args.iso)
    edition = recognize_edition(args.era, medium.iso.files, os.path.basename(args.iso))
    print(f"edition: {edition or 'not recognized as ' + EDITIONS[args.era] + ' (pack still builds; reported)'}")
    if args.list:
        for name, (source, _pack) in sorted(expected.items()):
            if args.era in WIM_ERAS:
                print(f"{name}: {source} (inside sources/install.wim)")
            else:
                print(f"{name}: {source} [{medium.describe(source)}]")
        print(f"ISO sha256 (after):  {sha256_file(args.iso)}")
        return
    if not args.out:
        raise SystemExit("--out is required to extract")

    assets = {}
    failed = []
    reasons = []
    explorer_real = {}
    tray_real = {}
    if args.era in WIM_ERAS:
        wanted = [s for s, _ in expected.values()]
        if not args.only:
            wanted += list(EXPLORER_REAL) + list(TRAY_REAL_WIM)
        stored = wim_extract(args.iso, wanted)
        explorer_real = {EXPLORER_REAL[src]: stored[src]
                         for src in EXPLORER_REAL if src in stored}
        tray_real = {TRAY_REAL_WIM[src]: stored[src]
                     for src in TRAY_REAL_WIM if src in stored}
        for name, (source, _pack) in expected.items():
            if source in stored:
                assets[name] = stored[source]
            else:
                failed.append(name)
        if failed:
            reasons.append(f"{len(failed)} of {len(expected)} files could not be read "
                           "from sources/install.wim (each named above)")
    else:
        if args.era == "winxp" and not args.only:
            for source, rel in TRAY_REAL_XP.items():
                try:
                    tray_real[rel] = medium.asset(source)
                except (ValueError, struct.error, zlib.error, OSError) as error:
                    print(f"  ! tray-real {source}: {error}", flush=True)
        for name, (source, _pack) in expected.items():
            try:
                assets[name] = medium.asset(source)
            except (ValueError, struct.error, zlib.error, OSError) as error:
                print(f"  ! {name}: {error}", flush=True)
                failed.append(name)
                reasons.append(f"{name}: {error}")
    # The person's own account pictures for this era (lot 12): folders or
    # .zip packs, byte for byte. Era names land on the era's own slots so
    # the logon/menu shows the HD picture where the medium's small one
    # stood; Edited/ copies win over the plain ones in the same pack.
    import re as _re
    def _picture_name(entry):
        stem = os.path.splitext(os.path.basename(entry))[0]
        slug = _re.sub(r"[^a-z0-9]+", "-", stem.lower()).strip("-") or "picture"
        tile = _re.fullmatch(r"usertile(\d+)", slug)
        if tile:
            return f"logon/user-picture-tile-{int(tile.group(1))}"
        if slug in ("soccer-ball", "kick"):
            return "logon/user-picture-kick"  # XP's kick (Athrio, lot 12)
        if slug == "user":
            return "logon/default-picture"
        if slug == "guest":
            return "logon/guest-picture"
        return f"logon/user-picture-custom-{slug}"
    for pack_path in args.user_pictures:
        entries = []  # (entry name, bytes)
        if os.path.isdir(pack_path):
            for root, _dirs, files in os.walk(pack_path):
                for entry in sorted(files):
                    full = os.path.join(root, entry)
                    with open(full, "rb") as f:
                        entries.append((os.path.relpath(full, pack_path), f.read()))
        elif pack_path.lower().endswith(".zip"):
            import zipfile
            with zipfile.ZipFile(pack_path) as archive:
                for info in archive.infolist():
                    if not info.is_dir():
                        entries.append((info.filename, archive.read(info)))
        else:
            raise SystemExit(f"--user-pictures {pack_path}: not a folder or .zip")
        # Plain copies first, Edited/ last so the edited HD copy wins.
        entries.sort(key=lambda e: ("/edited/" in ("/" + e[0].lower()), e[0].lower()))
        for entry, data in entries:
            ext = os.path.splitext(entry)[1].lstrip(".").lower()
            if ext not in ("bmp", "png", "jpg", "jpeg"):
                continue
            name = _picture_name(entry)
            assets[name] = data  # the person's own file, byte for byte
            expected[name] = (f"user-pictures/{os.path.basename(pack_path)}:{entry}",
                              f"{name}.{ext}")
    if not assets:
        first = reasons[0] if reasons else "no file could be read from this ISO"
        raise SystemExit(
            f"nothing could be extracted from {os.path.basename(args.iso)} "
            f"for {args.era} -- first failure: {first}")

    # Caption buttons and glass frame from the era's own aero.msstyles
    # (Athrio, 2026-12-23): cut locally from the theme already extracted
    # for the real Explorer, pinned in the manifest like every asset.
    caption_notes = []
    theme = explorer_real.get("theme/aero.msstyles")
    if theme is not None and not args.only:
        try:
            caption, caption_notes = caption_assets(theme, args.era)
            for name, data in sorted(caption.items()):
                assets[name] = data
                expected[name] = ("aero.msstyles (see @caption lines below)",
                                  f"{name}.bmp")
            print(f"  caption: {len(caption)} pictures cut from aero.msstyles")
        except (ValueError, struct.error, zlib.error) as error:
            caption_notes = [f"@caption-missing = all (aero.msstyles unread: {error})"]
            print(f"  ! caption: {error}", flush=True)

    era_dir = os.path.join(args.out, args.era)
    lines = [
        f"# the {args.era} pack, extracted from the owner's own medium by tools/dev/extract-era-assets.py",
        "# Nothing here is distributed with Bevel Frutivia; delete the folder to remove it.",
        f"@source-iso = {os.path.basename(args.iso)}",
        f"@source-iso-sha256 = {before}",
        f"@edition = {edition or 'unrecognized'}",
    ] + caption_notes
    for name in sorted(assets):
        source, pack_path = expected[name]
        dest = os.path.join(era_dir, pack_path)
        os.makedirs(os.path.dirname(dest), exist_ok=True)
        with open(dest, "wb") as f:
            f.write(assets[name])  # byte for byte the original file
        digest = hashlib.sha256(assets[name]).hexdigest()
        lines += [f"# {name} from {source}", f"{name} = {pack_path}", f"{name}.sha256 = {digest}"]
        print(f"  {name}: {pack_path} ({len(assets[name])} bytes, sha256 {digest})")
    with open(os.path.join(era_dir, "manifest.txt"), "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines) + "\n")

    if explorer_real:
        real_dir = os.path.join(era_dir, "explorer-real")
        real_lines = [
            "# the real Explorer of this era, extracted from the owner's own ISO",
            "# Nothing here is distributed with Bevel Frutivia; delete the folder to remove it.",
            f"@source-iso = {os.path.basename(args.iso)}",
            f"@source-iso-sha256 = {before}",
        ]
        for rel in sorted(explorer_real):
            dest = os.path.join(real_dir, rel)
            os.makedirs(os.path.dirname(dest), exist_ok=True)
            with open(dest, "wb") as f:
                f.write(explorer_real[rel])  # byte for byte the original file
            digest = hashlib.sha256(explorer_real[rel]).hexdigest()
            real_lines += [f"{rel} = {len(explorer_real[rel])}",
                           f"{rel}.sha256 = {digest}"]
            print(f"  explorer-real/{rel}: {len(explorer_real[rel])} bytes, sha256 {digest}")
        original = explorer_real.get("explorer-original.exe")
        if original:
            patched, renamed, notes = patch_explorer_imports(original)
            with open(os.path.join(real_dir, "explorer.exe"), "wb") as f:
                f.write(patched)
            digest = hashlib.sha256(patched).hexdigest()
            real_lines += [f"explorer.exe = {len(patched)}",
                           f"explorer.exe.sha256 = {digest}",
                           f"@renamed-imports = {', '.join(renamed)}"]
            real_lines += notes
            print(f"  explorer-real/explorer.exe: local copy, imports "
                  f"{', '.join(renamed)} renamed to wrp64.dll, sha256 {digest}")
            for note in notes:
                print(f"  explorer-real/{note}")
        missing = [rel for rel in EXPLORER_REAL.values() if rel not in explorer_real]
        if missing:
            print(f"  explorer-real incomplete, missing: {', '.join(missing)}")
            real_lines.append(f"@missing = {', '.join(missing)}")
        with open(os.path.join(real_dir, "explorer-manifest.txt"), "w",
                  encoding="utf-8", newline="\n") as f:
            f.write("\n".join(real_lines) + "\n")

    if tray_real:
        tray_dir = os.path.join(era_dir, "tray-real")
        tray_lines = [
            "# the real tray components of this era, extracted from the owner's own ISO",
            "# Nothing here is distributed with Bevel Frutivia; delete the folder to remove it.",
            f"@source-iso = {os.path.basename(args.iso)}",
            f"@source-iso-sha256 = {before}",
            f"@era = {args.era}",
        ]
        if args.era == "winxp":
            tray_lines.append(
                "@xp-note = x86 binaries under WOW64; wrp64.dll is x64 and cannot wrap "
                "them, so running copies keep host imports except BatMeter.dll renamed "
                "to the extracted batmetr.dll")
        for rel in sorted(tray_real):
            dest = os.path.join(tray_dir, rel)
            os.makedirs(os.path.dirname(dest), exist_ok=True)
            with open(dest, "wb") as f:
                f.write(tray_real[rel])  # byte for byte the original file
            digest = hashlib.sha256(tray_real[rel]).hexdigest()
            tray_lines += [f"{rel} = {len(tray_real[rel])}",
                           f"{rel}.sha256 = {digest}"]
            print(f"  tray-real/{rel}: {len(tray_real[rel])} bytes, sha256 {digest}")
        running = (TRAY_REAL_XP_RUNNING if args.era == "winxp"
                   else TRAY_REAL_WIM_RUNNING)
        for original_rel, run_rel in sorted(running.items()):
            original = tray_real.get(original_rel)
            if not original:
                continue
            if args.era == "winxp":
                # Only the local battery meter is renamed in; the rest
                # are the host's own x86 DLLs (see @xp-note).
                patched, renamed, notes = patch_explorer_imports(
                    original, renames={b"batmeter.dll": b"batmetr.dll"})
            else:
                patched, renamed, notes = patch_explorer_imports(original)
            with open(os.path.join(tray_dir, run_rel), "wb") as f:
                f.write(patched)
            digest = hashlib.sha256(patched).hexdigest()
            tray_lines += [f"{run_rel} = {len(patched)}",
                           f"{run_rel}.sha256 = {digest}",
                           f"@renamed-imports-{run_rel} = {', '.join(renamed)}"]
            tray_lines += notes
            print(f"  tray-real/{run_rel}: local copy, imports "
                  f"{', '.join(renamed)} renamed, sha256 {digest}")
        if args.era == "winxp" and "batmeter-original.dll" in tray_real:
            data = tray_real["batmeter-original.dll"]
            with open(os.path.join(tray_dir, "batmetr.dll"), "wb") as f:
                f.write(data)
            digest = hashlib.sha256(data).hexdigest()
            tray_lines += [f"batmetr.dll = {len(data)}",
                           f"batmetr.dll.sha256 = {digest}"]
            print(f"  tray-real/batmetr.dll: {len(data)} bytes, sha256 {digest}")
        wanted_rels = (TRAY_REAL_XP if args.era == "winxp" else TRAY_REAL_WIM)
        missing = [rel for rel in wanted_rels.values() if rel not in tray_real]
        if missing:
            print(f"  tray-real incomplete, missing: {', '.join(missing)}")
            tray_lines.append(f"@missing = {', '.join(missing)}")
        with open(os.path.join(tray_dir, "tray-manifest.txt"), "w",
                  encoding="utf-8", newline="\n") as f:
            f.write("\n".join(tray_lines) + "\n")

    after = sha256_file(args.iso)
    print(f"ISO sha256 (after):  {after}")
    if after != before:
        raise SystemExit("THE ISO CHANGED DURING EXTRACTION -- this must never happen")
    print(f"pack written to {era_dir} ({len(assets)} files); the ISO is intact")
    if failed:
        # The pack stands with what built; the missing names are reported, and
        # those surfaces keep their drawn stand-ins until a medium carries them.
        print(f"incomplete: {len(failed)} of {len(expected)} not extracted: {', '.join(sorted(failed))}")


if __name__ == "__main__":
    # The host window shows the last stderr line, so it is always one clear
    # sentence -- never a bare "exit code: 1" (the owner's 2026-12-21 test
    # showed exactly that for 3.11 and 7). The full traceback goes to
    # stdout, which the host keeps in its per-era build log.
    try:
        main()
    except SystemExit as exit_:
        if isinstance(exit_.code, str) and exit_.code:
            print(f"ERROR: {exit_.code}", file=sys.stderr, flush=True)
            raise SystemExit(1)
        raise
    except MemoryError:
        import traceback
        traceback.print_exc()
        print("ERROR: the extractor ran out of memory reading this ISO -- "
              "install the 64-bit Python 3 from python.org and pick the ISO again",
              file=sys.stderr, flush=True)
        raise SystemExit(1)
    except BaseException as error:  # noqa: BLE001 -- reported, never hidden
        import traceback
        traceback.print_exc()
        print(f"ERROR: {type(error).__name__}: {error}", file=sys.stderr, flush=True)
        raise SystemExit(1)

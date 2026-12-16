#!/usr/bin/env python3
"""Extract a person's own era asset pack from their own Windows installation media.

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
their exact RIFF/JPEG sizes, 98's Clouds to its exact BMP size). Quantum (95) and
KWAJ (3.1) go through a tool the machine has -- expand.exe on Windows itself, or
cabextract/7-Zip for Quantum elsewhere -- detected before use, with a clear
message naming what is missing when there is none; a file that cannot be
decompressed is skipped and reported, never guessed. (GNU coreutils' `expand` is
a different program and is never used: expand.exe is only taken on Windows.)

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
match is skipped and reported, never written. That check is exact on most
resources but not all (measured 2026-12-16: 16 of 20 sampled large
resources on the 7 ISO, 9 of 20 on the Vista ISO; the aero.msstyles and
shell32.dll resources are among those that do not match, so Vista/7 icons
are not listed until the reader is exact on them).
"""
import argparse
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
# title bar, decoded and checked); 95, whose Quantum cabinets need an external
# tool, is listed the same way and must be confirmed on a machine that has one.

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

VISTA = _aero_era("Windows/Web/Wallpaper/img24.jpg", "wallpaper/img24.jpg")
WIN7 = _aero_era("Windows/Web/Wallpaper/Windows/img0.jpg", "wallpaper/img0.jpg")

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
}
ERAS = {"win31": WIN31, "win95": WIN95, "win98": WIN98, "winxp": XP, "vista": VISTA, "win7": WIN7}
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
            if out[i] == 0xE8:
                value = struct.unpack_from("<i", out, i + 1)[0]
                if -i <= value < e8_size:
                    struct.pack_into("<i", out, i + 1, value - i if value >= 0 else value + e8_size)
                i += 5
            else:
                i += 1
    return bytes(out)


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
        for bit in (1, 2):  # previous/next cabinet and disk names
            if flags & bit:
                for _ in range(2):
                    at = data.index(b"\x00", at) + 1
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
        """The folder decompressed to at least `upto` bytes (cached; a folder is
        read once, as far as its furthest wanted member reaches)."""
        have = self._streams.get(folder)
        if have is not None and have[1] >= upto:
            return have[0]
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
        elif form == 2:  # Quantum goes member by member through an external tool
            raise ValueError(f"{self.source}: a Quantum folder is read member by member")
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
        if (self.folders[folder][2] & 0x0F) == 2:
            return cabinet_external(self.data, self.source, member=name)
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


def cabinet_external(stored, source, member=None):
    """A Quantum cabinet (95's) or a KWAJ file (3.1's) through a tool the
    machine has. The tool only decompresses the container; the bytes returned
    are the original file's, untouched."""
    kind = "KWAJ" if stored[:4] == b"KWAJ" else "Quantum"
    tool = external_tool(kind)
    if tool is None:
        need = ("expand.exe (built into Windows)" if kind == "KWAJ"
                else "expand.exe (built into Windows) or cabextract/7-Zip")
        raise ValueError(f"{source} is {kind}-compressed; decompressing it needs {need} on this machine")
    with tempfile.TemporaryDirectory(prefix="era-assets-") as tmp:
        cab = os.path.join(tmp, "one.cab")
        with open(cab, "wb") as f:
            f.write(stored)
        dest = os.path.join(tmp, "out")
        os.makedirs(dest)
        if tool == "expand":
            cmd = [tool, cab, "-F:*", dest] if member is not None else [tool, cab, dest]
        elif tool == "cabextract":
            cmd = [tool, "-d", dest, cab]
        else:
            cmd = [tool, "x", "-y", f"-o{dest}", cab]
        run = subprocess.run(cmd, capture_output=True, text=True)
        found = [os.path.join(r, f) for r, _d, fs in os.walk(dest) for f in fs]
        if member is not None:
            found = [f for f in found if os.path.basename(f).lower() == member.lower()]
        if run.returncode != 0 or len(found) != 1:
            raise ValueError(f"{source}: {tool} failed ({run.stderr.strip()[:200]})")
        with open(found[0], "rb") as f:
            return f.read()


# --- Icons and cursors from a program file's resources -----------------------------
# The .ico/.cur assembled from a resource group: the group's header and entries
# as stored, with each entry's resource id replaced by its offset and the image
# bytes copied untouched -- the file Windows itself builds when it loads them.

def _pe_resources(data, source):
    if data[:2] != b"MZ":
        raise ValueError(f"{source}: not a program file (no MZ header)")
    pe, = struct.unpack_from("<I", data, 0x3C)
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
            if doff & 0x80000000:
                walk(doff & 0x7FFFFFFF, path + [name & 0x7FFFFFFF if name & 0x80000000 else name])
            else:
                rva, size, _cp, _res = struct.unpack_from("<IIII", data, base + doff)
                start = rva_to_off(rva)
                found[tuple(path[:2])] = data[start:start + size]

    walk(0, [])
    return found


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
        if image is None or len(image) != size:
            raise ValueError(f"{source}: a group image is missing or the wrong size")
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
            out = self.cabinet(cab_path).member(member)
        else:
            if source not in self.iso.files:
                raise ValueError(f"{source} is not on this ISO")
            stored = self.iso.read(source)
            if stored[:4] == b"MSCF":
                out = Cabinet(stored, source).only_member()
            elif stored[:4] == b"SZDD":
                out = szdd(stored)
            elif stored[:4] == b"KWAJ":
                out = cabinet_external(stored, source)
            else:
                out = stored  # stored plain: the bytes are already the asset's
        self._plain[source] = out
        return out

    def asset(self, source):
        if source.startswith("pe:"):
            path, _, what = source[3:].rpartition("#")
            kind, _, number = what.partition(":")
            data = self.plain(path)
            if kind == "icon-index":
                return pe_group(data, path, 14, 3, index=int(number))
            if kind == "icon-id":
                return pe_group(data, path, 14, 3, ident=int(number))
            if kind == "cursor-id":
                return pe_group(data, path, 12, 1, ident=int(number))
            raise ValueError(f"{source}: not a resource this reads")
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
        if form in ("Quantum", "KWAJ") and external_tool(form) is None:
            need = "expand.exe on Windows" if form == "KWAJ" else "expand.exe, cabextract or 7-Zip"
            return f"{form} (needs {need}; not on this machine)"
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
    """Undo LZX's E8 call translation on one 32 KiB segment (16 MiB window,
    measured: the size at which sampled resources match their SHA-1)."""
    out = bytearray(segment)
    size = 1 << 24
    i = 0
    while i < len(out) - 10:
        if out[i] == 0xE8:
            v = struct.unpack_from("<i", out, i + 1)[0]
            if -i <= v < size:
                struct.pack_into("<i", out, i + 1, v - i if v >= 0 else v + size)
            i += 5
        else:
            i += 1
    return bytes(out)


def _wim_lzx(segments, total):
    """One WIM resource's LZX segments decoded to `total` bytes (see above)."""
    out = bytearray()
    for seg_i, data in enumerate(segments):
        want = min(32768, total - seg_i * 32768)
        if len(data) >= want:  # stored whole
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
                bits.align16()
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
            while len(out) < block_end:
                sym = main_h.decode(bits)
                if sym < 256:
                    out.append(sym)
                    continue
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
    return b"".join(_e8_undo(bytes(out[i:i + 32768])) for i in range(0, len(out), 32768))


class Wim:
    """sources/install.wim on the ISO, read in place through its UDF extents."""

    def __init__(self, iso_path):
        self.udf = _Udf(iso_path)
        self.f = open(iso_path, "rb")
        self.size, self.exts = self.udf.extents_of("sources/install.wim")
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
        segments = [self.read(base + offs[i], offs[i + 1] - offs[i]) for i in range(nchunks)]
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
    """Pulls only `wanted` paths out of sources/install.wim, each verified
    against the SHA-1 the WIM records. Returns {path: bytes}; a path that
    cannot be verified is reported and left out."""
    wim = Wim(iso_path)
    got = {}
    for source in wanted:
        try:
            got[source] = wim.asset(source)
        except (ValueError, struct.error) as error:
            print(f"  ! {source}: {error}")
    return got


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--era", required=True, choices=sorted(ERAS))
    ap.add_argument("--iso", required=True)
    ap.add_argument("--out", help="the pack root (the data folder's assets/)")
    ap.add_argument("--hashes", help="a sha256sum file the ISO must match (isos-sha256.txt)")
    ap.add_argument("--list", action="store_true",
                    help="list the era's expected files, their container form, and whether this machine can read them")
    args = ap.parse_args()
    expected = ERAS[args.era]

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
    if args.era in WIM_ERAS:
        stored = wim_extract(args.iso, [s for s, _ in expected.values()])
        for name, (source, _pack) in expected.items():
            if source in stored:
                assets[name] = stored[source]
            else:
                failed.append(name)
    else:
        for name, (source, _pack) in expected.items():
            try:
                assets[name] = medium.asset(source)
            except (ValueError, struct.error, zlib.error) as error:
                print(f"  ! {name}: {error}")
                failed.append(name)
    if not assets:
        raise SystemExit("nothing extracted")

    era_dir = os.path.join(args.out, args.era)
    lines = [
        f"# the {args.era} pack, extracted from the owner's own medium by tools/dev/extract-era-assets.py",
        "# Nothing here is distributed with Bevel Frutivia; delete the folder to remove it.",
        f"@source-iso = {os.path.basename(args.iso)}",
        f"@source-iso-sha256 = {before}",
    ]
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

    after = sha256_file(args.iso)
    print(f"ISO sha256 (after):  {after}")
    if after != before:
        raise SystemExit("THE ISO CHANGED DURING EXTRACTION -- this must never happen")
    print(f"pack written to {era_dir} ({len(assets)} files); the ISO is intact")
    if failed:
        print(f"incomplete: {len(failed)} of {len(expected)} not extracted: {', '.join(sorted(failed))}")
        raise SystemExit(1)


if __name__ == "__main__":
    main()

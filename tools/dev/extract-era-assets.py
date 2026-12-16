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
compressed (XP's cabinet `.JP_` / `.WA_`, 3.1's SZDD `.BM_` / `.WA_`), the stored
form is decompressed to the original bytes -- the cabinet/SZDD container is not
the asset -- and never recompressed, transcoded, resized or resampled. Any
conversion happens in memory at runtime only. The pack's manifest.txt records the
source ISO's name and SHA-256 and every file's SHA-256; the loader verifies a
file's fingerprint before using it.

Usage:
  extract-era-assets.py --era winxp --iso <xp.iso> --out <data folder>/assets
  extract-era-assets.py --era winxp --iso <xp.iso> --list
  extract-era-assets.py --era win7  --iso <7.iso>  --out <data folder>/assets

Vista/7 keep their files in sources/install.wim; reading a WIM needs 7-Zip
(7z/7zz) or wimlib-imagex on the machine -- only the listed files are extracted,
never the whole image. Their expected paths below are UNVERIFIED (2026-12-16:
the owner's Vista/7 ISOs are temporarily missing; nothing was extracted or
invented for them) and must be checked against the real media when it returns.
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

# --- The expected files, per era -------------------------------------------------
# name -> (source inside the medium, file inside the pack). Names are the pack's
# well-known ones (core/src/era_assets.rs); the desktop front owns wallpaper/* and
# sounds/*. Sources for vista/win7 are paths inside sources/install.wim.

def _sounds(pairs):
    return {f"sounds/{name}": (src, f"sounds/{name}.wav") for name, src in pairs}

XP = {
    "wallpaper/default": ("I386/BLISS.JP_", "wallpaper/bliss.jpg"),
    # The XP* names are TXTSETUP.SIF's own (XPLogon = "Windows XP Logon Sound.wav"
    # and kin), read on the owner's XP SP3 ISO, 2026-12-16.
    **_sounds([
        ("empty-recycle-bin", "I386/XPRECYCL.WA_"),
        ("asterisk", "I386/XPDING.WA_"),
        ("exclamation", "I386/XPEXCL.WA_"),
        ("error", "I386/XPERROR.WA_"),
        ("navigate", "I386/XPSTART.WA_"),
        ("logon", "I386/XPLOGON.WA_"),
        ("logoff", "I386/XPLOGOFF.WA_"),
        ("startup", "I386/XPSTARTU.WA_"),
        ("shutdown", "I386/XPSHUTDN.WA_"),
        ("minimize", "I386/XPMIN.WA_"),
        ("restore", "I386/XPRESTOR.WA_"),
        ("notify", "I386/XPNOTIFY.WA_"),
    ]),
}

# UNVERIFIED without the media (see the header): the installed systems' known
# layout, to be measured and corrected -- hashes included -- on the real ISOs.
VISTA = {
    "wallpaper/default": ("Windows/Web/Wallpaper/img24.jpg", "wallpaper/img24.jpg"),
    **_sounds([(name, f"Windows/Media/{src}") for name, src in [
        ("navigate", "Windows Navigation Start.wav"),
        ("empty-recycle-bin", "Windows Recycle.wav"),
        ("logon", "Windows Vista Logon Sound.wav"),
        ("logoff", "Windows Vista Logoff Sound.wav"),
        ("startup", "Windows Vista Startup.wav"),
        ("shutdown", "Windows Vista Shutdown.wav"),
        ("error", "Windows Vista Error.wav"),
        ("exclamation", "Windows Vista Exclamation.wav"),
        ("asterisk", "Windows Vista Asterisk.wav"),
        ("question", "Windows Vista Question.wav"),
        ("minimize", "Windows Vista Minimize.wav"),
        ("maximize", "Windows Vista Maximize.wav"),
        ("restore", "Windows Vista Restore.wav"),
    ]]),
}
WIN7 = {
    "wallpaper/default": ("Windows/Web/Wallpaper/Windows/img0.jpg", "wallpaper/img0.jpg"),
    **_sounds([(name, f"Windows/Media/{src}") for name, src in [
        ("navigate", "Windows Navigation Start.wav"),
        ("empty-recycle-bin", "Windows Recycle.wav"),
        ("logon", "Windows Logon.wav"),
        ("logoff", "Windows Logoff.wav"),
        ("startup", "Windows Startup.wav"),
        ("shutdown", "Windows Shutdown.wav"),
        ("error", "Windows Error.wav"),
        ("exclamation", "Windows Exclamation.wav"),
        ("asterisk", "Windows Asterisk.wav"),
        ("question", "Windows Question.wav"),
        ("minimize", "Windows Minimize.wav"),
        ("maximize", "Windows Maximize.wav"),
        ("restore", "Windows Restore.wav"),
    ]]),
}
WIN31 = {
    "wallpaper/default": ("ARCADE.BM_", "wallpaper/arcade.bmp"),
    **_sounds([
        ("asterisk", "CHIMES.WA_"),
        ("exclamation", "CHORD.WA_"),
        ("error", "DING.WA_"),
        ("startup", "TADA.WA_"),
    ]),
}
# Cabinet members are `cabinet!member` (the member lists read on the owner's
# 95/98 SE ISOs, 2026-12-16; 95's cabinets are Quantum, 98's LZX -- both go
# through expand.exe/cabextract, MSZIP/stored cabinets are read here directly).
WIN95 = {
    "wallpaper/default": ("WIN95/WIN95_03.CAB!clouds.bmp", "wallpaper/clouds.bmp"),
    **_sounds([
        ("startup", "WIN95/WIN95_27.CAB!tada.wav"),
        ("asterisk", "WIN95/WIN95_25.CAB!chimes.wav"),
        ("exclamation", "WIN95/WIN95_25.CAB!chord.wav"),
        ("error", "WIN95/WIN95_25.CAB!ding.wav"),
    ]),
}
WIN98 = {
    "wallpaper/default": ("WIN98/WIN98_22.CAB!clouds.bmp", "wallpaper/clouds.bmp"),
    **_sounds([
        ("startup", "WIN98/WIN98_73.CAB!tada.wav"),
        ("asterisk", "WIN98/WIN98_70.CAB!chimes.wav"),
        ("exclamation", "WIN98/WIN98_70.CAB!chord.wav"),
        ("error", "WIN98/WIN98_70.CAB!ding.wav"),
        ("empty-recycle-bin", "WIN98/WIN98_72.CAB!recycle.wav"),
    ]),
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


# --- The stored forms, decompressed to the original bytes ------------------------

def cabinet(data):
    """A Microsoft cabinet's files as {name: original bytes}: MSZIP (XP's .JP_ /
    .WA_) or stored. LZX/Quantum are refused, never guessed."""
    if data[:4] != b"MSCF":
        raise ValueError("not a cabinet")
    coff_files, = struct.unpack_from("<I", data, 16)
    n_folders, n_files = struct.unpack_from("<HH", data, 26)
    flags, = struct.unpack_from("<H", data, 30)
    at = 36
    if flags & 4:  # reserved area
        cb_cfheader, cb_cffolder, cb_cfdata = struct.unpack_from("<HBB", data, at)
        at += 4 + cb_cfheader
    else:
        cb_cffolder = cb_cfdata = 0
    for bit in (1, 2):  # previous/next cabinet and disk names
        if flags & bit:
            for _ in range(2):
                at = data.index(b"\x00", at) + 1
    folders = []
    for _ in range(n_folders):
        coff, n_blocks, kind = struct.unpack_from("<IHH", data, at)
        folders.append((coff, n_blocks, kind, cb_cfdata))
        at += 8 + cb_cffolder
    files = []
    at = coff_files
    for _ in range(n_files):
        size, offset, folder = struct.unpack_from("<IIH", data, at)
        end = data.index(b"\x00", at + 16)
        name = data[at + 16:end].decode("ascii", "replace")
        files.append((name, size, offset, folder))
        at = end + 1
    streams = {}
    for i, (coff, n_blocks, kind, cb) in enumerate(folders):
        if kind not in (0, 1):
            raise ValueError(f"cabinet compression {kind} is not MSZIP/stored; refusing")
        out = bytearray()
        at = coff
        for _ in range(n_blocks):
            _csum, cb_data, cb_uncomp = struct.unpack_from("<IHH", data, at)
            block = data[at + 8 + cb:at + 8 + cb + cb_data]
            if kind == 1:
                if block[:2] != b"CK":
                    raise ValueError("an MSZIP block without its CK signature")
                # MSZIP blocks share the 32 KB dictionary of what came before.
                out += zlib.decompressobj(-15, zdict=bytes(out[-32768:])).decompress(block[2:])
            else:
                out += block[:cb_uncomp]
            at += 8 + cb + cb_data
        streams[i] = bytes(out)
    return {name: streams[folder][offset:offset + size] for name, size, offset, folder in files}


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


def cabinet_external(stored, source, member=None):
    """An LZX cabinet (XP's) through a tool the machine has: expand.exe, which is
    part of Windows itself, or cabextract/7z elsewhere. The tool only decompresses
    the container; the bytes written are the original file's, untouched."""
    tool = next((t for t in ("expand", "cabextract", "7zz", "7z") if shutil.which(t)), None)
    if tool is None:
        raise SystemExit(
            f"{source} is an LZX cabinet; decompressing it needs expand.exe (built into "
            "Windows) or cabextract/7-Zip on this machine")
    with tempfile.TemporaryDirectory(prefix="era-assets-") as tmp:
        cab = os.path.join(tmp, "one.cab")
        with open(cab, "wb") as f:
            f.write(stored)
        dest = os.path.join(tmp, "out")
        os.makedirs(dest)
        if tool == "expand":
            cmd = [tool, cab, "-F:*", dest]
        elif tool == "cabextract":
            cmd = [tool, "-d", dest, cab]
        else:
            cmd = [tool, "x", "-y", f"-o{dest}", cab]
        run = subprocess.run(cmd, capture_output=True, text=True)
        found = [os.path.join(r, f) for r, _d, fs in os.walk(dest) for f in fs]
        if member is not None:
            found = [f for f in found if os.path.basename(f).lower() == member.lower()]
        if run.returncode != 0 or len(found) != 1:
            raise SystemExit(f"{source}: {tool} failed ({run.stderr.strip()[:200]})")
        with open(found[0], "rb") as f:
            return f.read()


def original_bytes(stored, source):
    """The asset's own bytes from its stored form on the medium."""
    if stored[:4] == b"MSCF":
        member = source.split("!", 1)[1] if "!" in source else None
        try:
            files = cabinet(stored)
        except ValueError:
            return cabinet_external(stored, source, member)
        if member is not None:
            match = [v for k, v in files.items() if k.lower() == member.lower()]
            if len(match) != 1:
                raise SystemExit(f"{source}: the cabinet does not hold that member")
            return match[0]
        if len(files) != 1:
            raise ValueError(f"{source}: a cabinet of {len(files)} files, expected one")
        return next(iter(files.values()))
    if stored[:4] == b"SZDD":
        return szdd(stored)
    if stored[:4] == b"KWAJ":
        return cabinet_external(stored, source)  # 3.1's COMPRESS form; expand.exe reads it
    return stored  # stored plain: the bytes are already the asset's


# --- Vista/7: the WIM, through a tool the machine has ----------------------------

def wim_extract(iso, wanted, tmp):
    """Pulls only `wanted` paths out of sources/install.wim. The WIM is first
    copied out of the ISO (read-only) to a scratch file -- it is several GB, so
    this is the one heavy step, and the scratch is removed after."""
    tool = next((t for t in ("wimlib-imagex", "7zz", "7z") if shutil.which(t)), None)
    if tool is None:
        raise SystemExit("reading sources/install.wim needs wimlib-imagex or 7-Zip (7z/7zz) on this machine")
    names = [n for n in iso.files if n.upper() in ("SOURCES/INSTALL.WIM",)]
    if not names:
        raise SystemExit("no SOURCES/INSTALL.WIM on this ISO (split .swm media is not handled yet)")
    wim = os.path.join(tmp, "install.wim")
    extent, size = iso.files[names[0]]
    with open(wim, "wb") as out:
        left = size
        while left > 0:
            chunk = iso._sector(extent)
            out.write(chunk[:min(left, 2048)])
            left -= 2048
            extent += 1
    got = {}
    for source in wanted:
        dest = os.path.join(tmp, "one")
        shutil.rmtree(dest, ignore_errors=True)
        os.makedirs(dest)
        if tool == "wimlib-imagex":
            cmd = [tool, "extract", wim, "1", source.replace("/", "\\"), f"--dest-dir={dest}"]
        else:
            cmd = [tool, "x", "-y", f"-o{dest}", wim, source]
        run = subprocess.run(cmd, capture_output=True, text=True)
        found = [os.path.join(r, f) for r, _d, fs in os.walk(dest) for f in fs]
        if run.returncode != 0 or len(found) != 1:
            print(f"  ! {source}: not extracted ({tool} said: {run.stderr.strip()[:200]})")
            continue
        with open(found[0], "rb") as f:
            got[source] = f.read()
    os.remove(wim)
    return got


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--era", required=True, choices=sorted(ERAS))
    ap.add_argument("--iso", required=True)
    ap.add_argument("--out", help="the pack root (the data folder's assets/)")
    ap.add_argument("--hashes", help="a sha256sum file the ISO must match (isos-sha256.txt)")
    ap.add_argument("--list", action="store_true", help="list the era's expected files and whether the ISO holds them")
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

    iso = Iso(args.iso)
    if args.list:
        for name, (source, _pack) in sorted(expected.items()):
            if args.era in WIM_ERAS:
                print(f"{name}: {source} (inside sources/install.wim; unverified without the medium)")
            else:
                print(f"{name}: {source} {'present' if source.split('!')[0] in iso.files else 'MISSING'}")
        print(f"ISO sha256 (after):  {sha256_file(args.iso)}")
        return
    if not args.out:
        raise SystemExit("--out is required to extract")

    if args.era in WIM_ERAS:
        with tempfile.TemporaryDirectory(prefix="era-assets-") as tmp:
            stored = wim_extract(iso, [s for s, _ in expected.values()], tmp)
        assets = {name: stored[source] for name, (source, _p) in expected.items() if source in stored}
    else:
        assets = {}
        for name, (source, _pack) in expected.items():
            stored_path = source.split("!", 1)[0]
            if stored_path not in iso.files:
                print(f"  ! {name}: {source} is not on this ISO; skipped")
                continue
            assets[name] = original_bytes(iso.read(stored_path), source)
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
        _source, pack_path = expected[name]
        dest = os.path.join(era_dir, pack_path)
        os.makedirs(os.path.dirname(dest), exist_ok=True)
        with open(dest, "wb") as f:
            f.write(assets[name])  # byte for byte the original file
        digest = hashlib.sha256(assets[name]).hexdigest()
        lines += [f"{name} = {pack_path}", f"{name}.sha256 = {digest}"]
        print(f"  {name}: {pack_path} ({len(assets[name])} bytes, sha256 {digest})")
    with open(os.path.join(era_dir, "manifest.txt"), "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines) + "\n")

    after = sha256_file(args.iso)
    print(f"ISO sha256 (after):  {after}")
    if after != before:
        raise SystemExit("THE ISO CHANGED DURING EXTRACTION -- this must never happen")
    print(f"pack written to {era_dir} ({len(assets)} files); the ISO is intact")


if __name__ == "__main__":
    main()

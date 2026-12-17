#!/usr/bin/env python3
"""Make the Frutivia flavor's own letters (lot 8: the frutivia-only build).

The generic looks draw with the core's stored letters, which were made from
Windows' own fonts and live in bevel-art. The Frutivia flavor must not carry
them, so its letters are rasterized here from Noto Sans (SIL Open Font
License 1.1; see src/frutivia_letters/LICENSE-OFL.txt) into the core's
smoothed-letter format (`Font::from_stored_gray`): b'G', cell height,
baseline, then per letter its character (2 bytes, little-endian), advance,
ink start (signed), ink width, and the ink's share (0..=255) a pixel.

Usage: make-frutivia-letters.py [regular.ttf] [bold.ttf]
Defaults are the Debian fonts-noto-core paths. Needs Pillow and fontTools.
The output is committed; rebuilding it is only needed to change the letters.
"""

import sys
from pathlib import Path

from fontTools.ttLib import TTFont
from PIL import Image, ImageDraw, ImageFont

SIZE = 10
HEIGHT = 14  # Noto Sans at 10 px: ascent 11, descent 3; the cell keeps both
ASCENT = 11

# Latin, Latin-1, the punctuation a menu uses, and a few symbols. A character
# the font lacks is skipped (the core draws its stand-in or '?').
CHARS = (
    [chr(c) for c in range(0x20, 0x7F)]
    + [chr(c) for c in range(0xA0, 0x100)]
    + list("ŒœŠšŸŽžƒˆ˜–—‘’‚“”„†‡•…‰‹›€™←→↑↓↔●○★☆✓✗⚠♥♪")
)


def make(ttf: Path, out: Path) -> None:
    cmap = TTFont(ttf).getBestCmap()
    font = ImageFont.truetype(str(ttf), SIZE)
    data = bytearray([ord("G"), HEIGHT, ASCENT])
    kept = 0
    for ch in CHARS:
        if ord(ch) not in cmap:
            continue
        advance = round(font.getlength(ch))
        # Draw wide, then cut to the ink box inside the cell.
        img = Image.new("L", (advance + 8, HEIGHT + 4), 0)
        ImageDraw.Draw(img).text((4, 2), ch, font=font, fill=255)
        px = img.load()
        cols = [x for x in range(img.width) if any(px[x, y] for y in range(img.height))]
        if cols:
            ink_x = cols[0] - 4
            ink_w = cols[-1] - cols[0] + 1
            share = bytes(
                px[cols[0] + dx, 2 + dy] if 0 <= 2 + dy < img.height else 0
                for dy in range(HEIGHT)
                for dx in range(ink_w)
            )
        else:  # space and friends: advance only
            ink_x, ink_w, share = 0, 0, b""
        data += ord(ch).to_bytes(2, "little")
        data += bytes([advance, ink_x & 0xFF, ink_w]) + share
        kept += 1
    out.write_bytes(bytes(data))
    print(f"{out}: {kept} letters, {len(data)} bytes (from {ttf})")


if __name__ == "__main__":
    here = Path(__file__).resolve().parent.parent
    regular = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf")
    bold = Path(sys.argv[2]) if len(sys.argv) > 2 else Path("/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf")
    make(regular, here / "src/frutivia_letters/regular.gray")
    make(bold, here / "src/frutivia_letters/bold.gray")

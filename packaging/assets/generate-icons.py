#!/usr/bin/env python3
"""Regenerate the shared packaging icon assets from the application tray icon.

Usage:
    python packaging/assets/generate-icons.py

Requires Pillow. The source crates/tuneunseal-app/assets/tray.ico contains
16x16 and 32x32 frames; only its largest 32x32 frame is used as the single
visual source for every generated file.
"""

import io
import struct
from pathlib import Path

from PIL import Image

ASSETS_DIR = Path(__file__).resolve().parent
REPO_ROOT = ASSETS_DIR.parents[1]
SOURCE = REPO_ROOT / "crates" / "tuneunseal-app" / "assets" / "tray.ico"
ICONS_DIR = ASSETS_DIR / "icons"

PNG_SIZES = (16, 24, 32, 48, 64, 128, 256)
ICO_SIZES = (16, 24, 32, 48, 64, 128, 256)
ICNS_CHUNKS = (
    (b"icp4", 16),
    (b"icp5", 32),
    (b"icp6", 64),
    (b"ic07", 128),
    (b"ic08", 256),
    (b"ic09", 512),
    (b"ic10", 1024),
    (b"ic11", 32),   # 16@2x
    (b"ic12", 64),   # 32@2x
    (b"ic13", 256),  # 128@2x
    (b"ic14", 512),  # 256@2x
)


def main() -> None:
    with Image.open(SOURCE) as source:
        # Pillow opens the largest embedded frame (32x32); ignore the 16x16 frame.
        tray = source.convert("RGBA")
        assert tray.size == (32, 32), f"unexpected tray.ico master frame: {tray.size}"
    # >32 px icons use a 1024x1024 upscale of the 32x32 master before shrinking.
    master = tray.resize((1024, 1024), Image.LANCZOS)

    for size in PNG_SIZES:
        out_dir = ICONS_DIR / f"{size}x{size}"
        out_dir.mkdir(parents=True, exist_ok=True)
        frame = tray.resize((size, size), Image.LANCZOS) if size <= 32 else master.resize((size, size), Image.LANCZOS)
        frame.save(out_dir / "tuneunseal.png", "PNG", optimize=True)

    # Windows multi-resolution ICO built from a 256x256 base image.
    ico_base = master.resize((256, 256), Image.LANCZOS)
    ico_base.save(ASSETS_DIR / "tuneunseal.ico", format="ICO", sizes=[(s, s) for s in ICO_SIZES])

    # macOS ICNS container with PNG payloads.
    def png_bytes(size: int) -> bytes:
        buf = io.BytesIO()
        master.resize((size, size), Image.LANCZOS).save(buf, "PNG", optimize=True)
        return buf.getvalue()

    body = bytearray()
    for tag, size in ICNS_CHUNKS:
        data = png_bytes(size)
        body += tag + struct.pack(">I", len(data) + 8) + data
    with open(ASSETS_DIR / "tuneunseal.icns", "wb") as handle:
        handle.write(b"icns" + struct.pack(">I", len(body) + 8) + bytes(body))

    print(f"Generated icons in {ASSETS_DIR} from {SOURCE}")


if __name__ == "__main__":
    main()

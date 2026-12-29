#!/usr/bin/env python3
"""Generate the synthetic audio samples and placeholder screenshots.

Everything written by this script is fictional or synthesized by code:

* Audio fixtures are sine-wave tones carrying synthetic tags, written with
  PyAV (FFmpeg bindings) so each format can be decoded independently.
* Screenshots are Pillow-drawn placeholder illustrations, not captures of a
  real library.

Usage (from the repository root, Python 3.11+):

    python tools/generate_synthetic_assets.py
    python tools/generate_synthetic_assets.py --only audio,screenshots

Requirements: Pillow, numpy and av (PyAV) with encoders libmp3lame, flac,
libvorbis, aac and pcm_s16le. No network access or third-party assets are used.
"""

from __future__ import annotations

import argparse
import json
import math
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

AUDIO_DIR = ROOT / "crates/tuneunseal-player/tests/fixtures/audio"
DESIGN_DIR = ROOT / "docs/design"
SHOTS_DIR = DESIGN_DIR / "screenshots"

SCREENSHOT_SIZES = {
    "app-screenshot.png": (1942, 1286),
    "app-screenshot-immersive.png": (1942, 1241),
    "app-screenshot-lyrics.png": (1942, 1286),
    "app-screenshot-mini.png": (742, 341),
    "app-screenshot-playing.png": (1942, 1286),
    "01-home-dark.png": (1280, 820),
    "02-library-dark.png": (1280, 820),
    "03-online-search-dark.png": (1280, 820),
    "04-lyrics-drawer-dark.png": (1280, 820),
    "05-immersive-lyrics-dark.png": (1280, 820),
    "06-new-playlist-modal-dark.png": (1280, 820),
    "07-mini-player-dark.png": (480, 220),
    "08-library-light.png": (1280, 820),
    "09-settings-light.png": (1280, 820),
    "10-settings-dark.png": (1280, 820),
    "11-equalizer-dark.png": (1280, 820),
    "12-home-collapsed-sidebar-dark.png": (1280, 820),
}

SHOT_CAPTIONS = {
    "app-screenshot.png": "Home",
    "app-screenshot-immersive.png": "Immersive Lyrics",
    "app-screenshot-lyrics.png": "Lyrics Drawer",
    "app-screenshot-mini.png": "Mini Player",
    "app-screenshot-playing.png": "Now Playing",
    "01-home-dark.png": "Home (Dark)",
    "02-library-dark.png": "Library (Dark)",
    "03-online-search-dark.png": "Online Search (Dark)",
    "04-lyrics-drawer-dark.png": "Lyrics Drawer (Dark)",
    "05-immersive-lyrics-dark.png": "Immersive Lyrics (Dark)",
    "06-new-playlist-modal-dark.png": "New Playlist Modal (Dark)",
    "07-mini-player-dark.png": "Mini Player (Dark)",
    "08-library-light.png": "Library (Light)",
    "09-settings-light.png": "Settings (Light)",
    "10-settings-dark.png": "Settings (Dark)",
    "11-equalizer-dark.png": "Equalizer (Dark)",
    "12-home-collapsed-sidebar-dark.png": "Home, Collapsed Sidebar (Dark)",
}


def write_json(path: Path, value: object, *, bom: bool = False, pretty: bool = False) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    if pretty:
        text = json.dumps(value, ensure_ascii=False, indent=2) + "\n"
    else:
        text = json.dumps(value, ensure_ascii=False, separators=(",", ":"))
    data = ("\ufeff" if bom else "") + text
    path.write_text(data, encoding="utf-8", newline="\n")


# ------------------------------------------------------------------ audio fixtures


def tone_frames(seconds: float, sample_rate: int, channels: int, frequency: float, amplitude: float = 0.2):
    import numpy as np

    count = int(round(seconds * sample_rate))
    t = np.arange(count, dtype=np.float32) / sample_rate
    envelope = np.minimum(1.0, np.minimum(t * 20.0, (seconds - t) * 20.0))
    mono = (np.sin(2.0 * math.pi * frequency * t) * amplitude * envelope).astype(np.float32)
    if channels == 1:
        return mono.reshape(-1, 1)
    stereo = np.stack([mono, mono * 0.8], axis=1)
    return stereo.astype(np.float32)


def write_audio(path: Path, *, codec: str, container: str, seconds: float, sample_rate: int,
                channels: int, frequency: float, bit_rate: int | None = None) -> None:
    import av
    import numpy as np

    path.parent.mkdir(parents=True, exist_ok=True)
    path.unlink(missing_ok=True)
    out = av.open(str(path), mode="w", format=container)
    out.metadata.update({
        "title": "Synthetic Tone",
        "artist": "TuneUnseal Tests",
        "album": "Synthetic Fixtures",
    })
    try:
        stream = out.add_stream(codec, rate=sample_rate)
        if channels == 1:
            stream.layout = "mono"
        else:
            stream.layout = "stereo"
        stream.metadata.update({
            "title": "Synthetic Tone",
            "artist": "TuneUnseal Tests",
            "album": "Synthetic Fixtures",
        })
        if bit_rate is not None:
            stream.bit_rate = bit_rate
        samples = tone_frames(seconds, sample_rate, channels, frequency)
        # Write in chunks of 1024 frames to keep packet sizes moderate.
        for start in range(0, samples.shape[0], 1024):
            chunk = samples[start:start + 1024]
            data = np.ascontiguousarray(chunk.T)
            frame = av.AudioFrame.from_ndarray(data, format="fltp", layout="mono" if channels == 1 else "stereo")
            frame.sample_rate = sample_rate
            frame.pts = start
            for packet in stream.encode(frame):
                out.mux(packet)
        for packet in stream.encode(None):
            out.mux(packet)
    finally:
        out.close()


def normalize_ogg_serial(path: Path, serial: int = 0x54554E53) -> None:
    """Replace the random Ogg stream serial and recompute page CRCs for determinism."""
    data = bytearray(path.read_bytes())
    crc_table = []
    for i in range(256):
        r = i << 24
        for _ in range(8):
            r = ((r << 1) ^ 0x04C11DB7) & 0xFFFFFFFF if r & 0x80000000 else (r << 1) & 0xFFFFFFFF
        crc_table.append(r)
    pos = 0
    while pos < len(data):
        if data[pos:pos + 4] != b"OggS":
            raise ValueError(f"invalid Ogg page at offset {pos} in {path}")
        segments = data[pos + 26]
        header_len = 27 + segments
        body_len = sum(data[pos + 27:pos + header_len])
        page_len = header_len + body_len
        data[pos + 14:pos + 18] = serial.to_bytes(4, "little")
        data[pos + 22:pos + 26] = b"\x00\x00\x00\x00"
        crc = 0
        for byte in data[pos:pos + page_len]:
            crc = ((crc << 8) & 0xFFFFFFFF) ^ crc_table[((crc >> 24) & 0xFF) ^ byte]
        data[pos + 22:pos + 26] = crc.to_bytes(4, "little")
        pos += page_len
    path.write_bytes(bytes(data))


def generate_audio() -> None:
    import av  # noqa: F401  (fail early with a clear error when PyAV is missing)

    AUDIO_DIR.mkdir(parents=True, exist_ok=True)
    write_audio(AUDIO_DIR / "beep.wav", codec="pcm_s16le", container="wav", seconds=10.0,
                sample_rate=44100, channels=1, frequency=440.0)
    for name, codec, container, seconds, channels, freq, bitrate in [
        ("beep3.ogg", "libvorbis", "ogg", 10.0, 1, 440.0, 96_000),
        ("music.flac", "flac", "flac", 10.0, 2, 261.63, None),
        ("music.m4a", "aac", "mp4", 10.0, 2, 261.63, 128_000),
        ("music.mp3", "libmp3lame", "mp3", 10.0, 2, 261.63, 128_000),
    ]:
        write_audio(AUDIO_DIR / name, codec=codec, container=container, seconds=seconds,
                    sample_rate=44100, channels=channels, frequency=freq, bit_rate=bitrate)
    normalize_ogg_serial(AUDIO_DIR / "beep3.ogg")


# ------------------------------------------------------------------ screenshots


def draw_screenshot(path: Path, size: tuple[int, int], caption: str, *, light: bool) -> None:
    from PIL import Image, ImageDraw, ImageFont

    width, height = size
    palette = (
        {
            "bg": (245, 247, 243),
            "panel": (255, 255, 255),
            "sidebar": (232, 240, 233),
            "accent": (34, 139, 84),
            "accent2": (64, 163, 108),
            "text": (32, 48, 38),
            "muted": (120, 140, 128),
            "bar": (225, 235, 227),
        }
        if light
        else {
            "bg": (20, 16, 18),
            "panel": (32, 25, 28),
            "sidebar": (40, 22, 26),
            "accent": (218, 72, 88),
            "accent2": (244, 120, 104),
            "text": (245, 235, 236),
            "muted": (176, 150, 154),
            "bar": (56, 40, 44),
        }
    )
    image = Image.new("RGBA", (width, height), palette["bg"] + (255,))
    draw = ImageDraw.Draw(image)

    def font(px: int):
        try:
            return ImageFont.truetype("arial.ttf", px)
        except OSError:
            return ImageFont.load_default()

    margin = max(12, int(min(width, height) * 0.03))
    top_h = max(30, int(height * 0.08))
    side_w = 0 if width < 700 else max(150, int(width * 0.19))
    player_h = max(48, int(height * 0.12))
    # Top bar.
    draw.rectangle([0, 0, width, top_h], fill=palette["panel"])
    draw.ellipse([margin, margin // 2, margin + top_h - margin, top_h - margin // 2], fill=palette["accent"])
    draw.text((margin * 2 + top_h, max(4, top_h // 4)), "TuneUnseal - synthetic UI placeholder", font=font(max(11, top_h // 3)), fill=palette["text"])
    # Sidebar.
    if side_w:
        draw.rectangle([0, top_h, side_w, height - player_h], fill=palette["sidebar"])
        for i in range(6):
            y = top_h + margin * 2 + i * int(top_h * 0.9)
            if y + top_h * 0.5 > height - player_h:
                break
            draw.rounded_rectangle([margin, y, side_w - margin, y + max(14, top_h // 3)], radius=5,
                                   fill=palette["accent"] if i == 0 else palette["bar"])
    # Content cards.
    x0 = side_w + margin * 2
    y0 = top_h + margin * 2
    available_w = width - x0 - margin * 2
    available_h = height - y0 - player_h - margin * 2
    if available_w > 80 and available_h > 80:
        cols = 3 if available_w > 560 else 1
        rows = 2 if available_h > 360 else 1
        gap = margin
        card_w = max(60, (available_w - gap * (cols - 1)) // cols)
        card_h = max(50, (available_h - gap * (rows - 1)) // rows)
        for row in range(rows):
            for col in range(cols):
                cx = x0 + col * (card_w + gap)
                cy = y0 + row * (card_h + gap)
                draw.rounded_rectangle([cx, cy, cx + card_w, cy + card_h], radius=10, fill=palette["panel"])
                art = min(card_w, card_h) - margin * 2
                ax = cx + margin
                ay = cy + margin
                draw.rounded_rectangle([ax, ay, ax + art, ay + art], radius=8,
                                       fill=palette["accent2"] if (row + col) % 2 == 0 else palette["accent"])
                # Fake waveform bars.
                bars = 12
                bw = max(2, (card_w - margin * 3) // bars)
                for b in range(bars):
                    bh = int(art * (0.2 + 0.5 * abs(math.sin((b + row * 3 + col) * 0.9))))
                    bx = ax + art + margin + b * (bw + 2)
                    if bx + bw < cx + card_w - margin:
                        draw.rectangle([bx, ay + (art - bh) // 2, bx + bw, ay + (art + bh) // 2], fill=palette["muted"])
    # Bottom player bar.
    draw.rectangle([0, height - player_h, width, height], fill=palette["panel"])
    dot = max(10, player_h // 2 - 10)
    draw.ellipse([margin, height - player_h + (player_h - dot) // 2, margin + dot, height - player_h + (player_h + dot) // 2], fill=palette["accent"])
    draw.text((margin * 2 + dot, height - player_h + max(6, player_h // 3)), "Synthetic Tone - TuneUnseal Tests", font=font(max(10, player_h // 4)), fill=palette["text"])
    # Caption overlay.
    label = f"SYNTHETIC PLACEHOLDER - {caption}"
    label_font = font(max(12, int(min(width, height) * 0.032)))
    bbox = draw.textbbox((0, 0), label, font=label_font)
    tw, th = bbox[2] - bbox[0], bbox[3] - bbox[1]
    lx, ly = max(margin, (width - tw) // 2), height - player_h - th - margin * 2
    draw.rounded_rectangle([lx - margin // 2, ly - margin // 3, lx + tw + margin // 2, ly + th + margin // 3],
                           radius=6, fill=palette["accent"])
    draw.text((lx, ly), label, font=label_font, fill=(255, 255, 255))
    path.parent.mkdir(parents=True, exist_ok=True)
    image.convert("RGB").save(path, format="PNG", optimize=True)


def generate_screenshots() -> None:
    for name, size in SCREENSHOT_SIZES.items():
        target = (SHOTS_DIR if name[0].isdigit() else DESIGN_DIR) / name
        caption = SHOT_CAPTIONS.get(name, name)
        draw_screenshot(target, size, caption, light="light" in name)


# ------------------------------------------------------------------ entry point


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate synthetic audio and screenshots")
    parser.add_argument("--only", default="audio,screenshots",
                        help="comma-separated subset of: audio,screenshots")
    args = parser.parse_args()
    selected = {part.strip() for part in args.only.split(",") if part.strip()}
    unknown = selected - {"audio", "screenshots"}
    if unknown:
        raise SystemExit(f"unknown selection: {sorted(unknown)}")

    if "audio" in selected:
        generate_audio()
        print(f"[synthetic-assets] audio: {len(list(AUDIO_DIR.glob('*')))} files in {AUDIO_DIR}")
    if "screenshots" in selected:
        generate_screenshots()
        print(f"[synthetic-assets] screenshots: {len(SCREENSHOT_SIZES)} PNG placeholders")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

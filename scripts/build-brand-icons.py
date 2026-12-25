#!/usr/bin/env python3
"""Render canonical Homefellow crane SVGs in assets/brand/ to crisp PNGs in assets/brand/rendered/.

Uses headless Chrome/Chromium for exact SVG gradient/filter rendering and Pillow to verify dimensions
and guarantee 24-bit opaque RGB (no alpha channel) on App Store / Google Play icon assets.

Usage:
    python3 scripts/build-brand-icons.py
"""

from __future__ import annotations

import pathlib
import shutil
import subprocess
import sys
import tempfile
from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parent.parent
BRAND = ROOT / "assets" / "brand"
OUT = BRAND / "rendered"


def find_browser() -> str:
    for candidate in ("google-chrome", "chromium", "chromium-browser"):
        found = shutil.which(candidate)
        if found:
            return found
    sys.exit("error: google-chrome or chromium is required to render brand icons")


def render_svg(
    browser: str,
    svg_path: pathlib.Path,
    out_path: pathlib.Path,
    width: int,
    height: int,
    opaque_rgb: bool,
) -> None:
    svg_text = svg_path.read_text(encoding="utf-8")
    sized_svg = svg_text.replace(
        "<svg ",
        f'<svg width="{width}" height="{height}" ',
        1,
    )
    html = (
        "<!doctype html><html><head><meta charset='utf-8'>"
        "<style>html,body{margin:0;padding:0;background:transparent;overflow:hidden}"
        "svg{display:block}</style></head><body>"
        f"{sized_svg}</body></html>"
    )
    with tempfile.TemporaryDirectory() as tmp:
        tmp_dir = pathlib.Path(tmp)
        html_path = tmp_dir / "icon.html"
        raw_png = tmp_dir / "raw.png"
        html_path.write_text(html, encoding="utf-8")

        cmd = [
            browser,
            "--headless=new",
            "--disable-gpu",
            "--no-sandbox",
            "--hide-scrollbars",
            "--force-device-scale-factor=1",
            "--default-background-color=00000000",
            f"--window-size={width},{height}",
            f"--screenshot={raw_png}",
            html_path.as_uri(),
        ]
        res = subprocess.run(cmd, capture_output=True, text=True)
        if res.returncode != 0 or not raw_png.is_file():
            sys.exit(f"chrome render failed for {svg_path.name}:\n{res.stderr}")

        img = Image.open(raw_png)
        if img.size != (width, height):
            img = img.crop((0, 0, width, height))
        if opaque_rgb:
            # App Store Connect and Google Play reject alpha channels on store icons.
            img = img.convert("RGB")
        else:
            img = img.convert("RGBA")
        out_path.parent.mkdir(parents=True, exist_ok=True)
        img.save(out_path, format="PNG", optimize=True)


def main() -> None:
    browser = find_browser()
    jobs = [
        # iOS / iPadOS AppIcon (Light, Dark, Tinted — 1024x1024 opaque RGB sRGB)
        ("crane-icon-light.svg", "ios-icon-light.png", 1024, 1024, True),
        ("crane-icon-dark.svg", "ios-icon-dark.png", 1024, 1024, True),
        ("crane-icon-tinted.svg", "ios-icon-tinted.png", 1024, 1024, True),
        # iOS UILaunchScreen crane mark (@1x / @2x / @3x, transparent RGBA)
        ("crane-mark.svg", "ios-launch-crane-1x.png", 120, 68, False),
        ("crane-mark.svg", "ios-launch-crane-2x.png", 240, 136, False),
        ("crane-mark.svg", "ios-launch-crane-3x.png", 360, 204, False),
        # macOS AppIcon (1024x1024 squircle-padded transparent RGBA)
        ("crane-icon-macos.svg", "macos-icon-1024.png", 1024, 1024, False),
        # Google Play Console hi-res store icon (512x512 opaque RGB)
        ("crane-icon-light.svg", "play-icon-512.png", 512, 512, True),
    ]
    for src_name, dst_name, w, h, opaque in jobs:
        render_svg(browser, BRAND / src_name, OUT / dst_name, w, h, opaque)
        img = Image.open(OUT / dst_name)
        print(f"wrote assets/brand/rendered/{dst_name} ({img.size[0]}x{img.size[1]} {img.mode})")


if __name__ == "__main__":
    main()

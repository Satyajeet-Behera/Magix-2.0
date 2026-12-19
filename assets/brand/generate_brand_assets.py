"""Generate Magix brand assets (Windows & Android) using Pillow supersampling."""

import math
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent
WIN_DIR = ROOT / "windows"
AND_DIR = ROOT / "android"

BG_DARK = (6, 11, 24, 255)        # #060B18
BG_MID = (13, 27, 54, 255)        # #0D1B36
CYAN = (0, 229, 255, 255)         # #00E5FF
COBALT = (30, 136, 229, 255)      # #1E88E5
CORE_WHITE = (230, 255, 255, 255) # #E6FFFF
WHITE = (255, 255, 255, 255)
TRANSPARENT = (0, 0, 0, 0)


def draw_arc_ring(
    draw: ImageDraw.ImageDraw,
    cx: float,
    cy: float,
    radius: float,
    width: float,
    segments: list[tuple[float, float]],
    color: tuple[int, int, int, int],
    rounded_caps: bool = True,
) -> None:
    """Draw segmented circular arcs with optional rounded endcaps."""
    bbox = [cx - radius, cy - radius, cx + radius, cy + radius]
    w_int = max(1, int(round(width)))
    for start_deg, end_deg in segments:
        draw.arc(bbox, start=start_deg, end=end_deg, fill=color, width=w_int)
        if rounded_caps and w_int >= 3:
            cap_r = width / 2.0
            for deg in (start_deg, end_deg):
                rad = math.radians(deg)
                px = cx + radius * math.cos(rad)
                py = cy + radius * math.sin(rad)
                draw.ellipse(
                    [px - cap_r, py - cap_r, px + cap_r, py + cap_r],
                    fill=color,
                )


def draw_radial_ticks(
    draw: ImageDraw.ImageDraw,
    cx: float,
    cy: float,
    r_inner: float,
    r_outer: float,
    angles_deg: list[float],
    width: int,
    color: tuple[int, int, int, int],
) -> None:
    """Draw radial tick marks around center."""
    for deg in angles_deg:
        rad = math.radians(deg)
        x1 = cx + r_inner * math.cos(rad)
        y1 = cy + r_inner * math.sin(rad)
        x2 = cx + r_outer * math.cos(rad)
        y2 = cy + r_outer * math.sin(rad)
        draw.line([(x1, y1), (x2, y2)], fill=color, width=width)


def render_hud_emblem(size: int = 1024, scale: float = 1.0, monochrome: bool = False) -> Image.Image:
    """Render the transparent-background HUD emblem at `size` x `size`."""
    img = Image.new("RGBA", (size, size), TRANSPARENT)
    cx = cy = size / 2.0
    s = (size / 1024.0) * scale

    glow_layer = Image.new("RGBA", (size, size), TRANSPARENT)
    gdraw = ImageDraw.Draw(glow_layer)

    c_cyan = WHITE if monochrome else CYAN
    c_cobalt = WHITE if monochrome else COBALT
    c_cobalt_soft = WHITE if monochrome else (30, 136, 229, 130)
    c_cyan_soft = WHITE if monochrome else (0, 229, 255, 160)
    c_core = WHITE if monochrome else CORE_WHITE

    if not monochrome:
        # Ambient core glow on glow_layer
        for r_mult, alpha in [(140, 40), (105, 75), (72, 130)]:
            rr = r_mult * s
            gdraw.ellipse([cx - rr, cy - rr, cx + rr, cy + rr], fill=(0, 229, 255, alpha))

    # 1. Outer thin reference ring (r=410)
    if not monochrome:
        draw_arc_ring(gdraw, cx, cy, 410 * s, max(2, 4 * s), [(0, 360)], c_cobalt_soft, rounded_caps=False)

    # 2. Outer cobalt segmented track (r=374)
    outer_segs = [(15, 95), (125, 175), (205, 315), (345, 370)]
    draw_arc_ring(gdraw, cx, cy, 374 * s, max(3, 14 * s), outer_segs, c_cobalt)

    # 3. Companion thin cyan track (r=352)
    if not monochrome:
        comp_segs = [(i * 30, i * 30 + 16) for i in range(12)]
        draw_arc_ring(gdraw, cx, cy, 352 * s, max(2, 3 * s), comp_segs, c_cyan_soft, rounded_caps=False)

    # 4. Radial HUD ticks
    draw_radial_ticks(
        gdraw, cx, cy, 308 * s, 344 * s, [0, 90, 180, 270], max(2, int(round(7 * s))), c_cyan
    )
    if not monochrome:
        draw_radial_ticks(
            gdraw, cx, cy, 316 * s, 340 * s, [45, 135, 225, 315], max(1, int(round(5 * s))), c_cyan_soft
        )

    # 5. Primary glowing electric-cyan HUD arc ring (r=286)
    primary_segs = [(-15, 100), (132, 215), (247, 315)]
    draw_arc_ring(gdraw, cx, cy, 286 * s, max(4, 24 * s), primary_segs, c_cyan)

    # 6. Mid cobalt counter-arc ring (r=228)
    mid_segs = [(40, 135), (168, 232), (265, 365)]
    draw_arc_ring(gdraw, cx, cy, 228 * s, max(3, 15 * s), mid_segs, c_cobalt)

    # 7. Fine cyan dashed reticle ring (r=194)
    if not monochrome:
        reticle_segs = [(i * 20, i * 20 + 10) for i in range(18)]
        draw_arc_ring(gdraw, cx, cy, 194 * s, max(2, 4 * s), reticle_segs, c_cyan_soft, rounded_caps=False)

    # 8. Inner precision ring (r=150)
    inner_segs = [(20, 155), (200, 335)]
    draw_arc_ring(gdraw, cx, cy, 150 * s, max(3, 11 * s), inner_segs, c_cyan)

    # 9. Central core ring & dot
    r_ring = 68 * s
    draw_arc_ring(gdraw, cx, cy, r_ring, max(2, 7 * s), [(0, 360)], c_cyan, rounded_caps=False)
    r_dot = 34 * s
    gdraw.ellipse([cx - r_dot, cy - r_dot, cx + r_dot, cy + r_dot], fill=c_cyan)

    if not monochrome:
        # Composite soft bloom + crisp foreground
        bloom = glow_layer.filter(ImageFilter.GaussianBlur(radius=max(1.0, 14 * s)))
        img = Image.alpha_composite(img, bloom)

    img = Image.alpha_composite(img, glow_layer)

    # Crisp inner white-cyan core highlight
    if not monochrome:
        cdraw = ImageDraw.Draw(img)
        r_hi = 15 * s
        cdraw.ellipse([cx - r_hi, cy - r_hi, cx + r_hi, cy + r_hi], fill=c_core)

    return img


def render_radial_bg(size: int = 1024) -> Image.Image:
    """Render deep obsidian/navy radial background."""
    img = Image.new("RGBA", (size, size), BG_DARK)
    glow = Image.new("RGBA", (size, size), TRANSPARENT)
    draw = ImageDraw.Draw(glow)
    cx = cy = size / 2.0
    for frac, alpha in [(0.45, 160), (0.32, 200), (0.18, 220)]:
        r = size * frac
        draw.ellipse([cx - r, cy - r, cx + r, cy + r], fill=(13, 27, 54, alpha))
    glow = glow.filter(ImageFilter.GaussianBlur(radius=size * 0.14))
    return Image.alpha_composite(img, glow)


def render_master_square(size: int = 1024, emblem_scale: float = 1.0) -> Image.Image:
    """Render full square brand icon."""
    bg = render_radial_bg(size)
    fg = render_hud_emblem(size, scale=emblem_scale, monochrome=False)
    return Image.alpha_composite(bg, fg)


def apply_mask(img: Image.Image, mode: str = "circle") -> Image.Image:
    """Mask square image to circle or rounded-rect squircle."""
    w, h = img.size
    mask = Image.new("L", (w, h), 0)
    mdraw = ImageDraw.Draw(mask)
    if mode == "circle":
        mdraw.ellipse([0, 0, w - 1, h - 1], fill=255)
    else:
        radius = int(round(w * 0.22))
        mdraw.rounded_rectangle([0, 0, w - 1, h - 1], radius=radius, fill=255)
    out = Image.new("RGBA", (w, h), TRANSPARENT)
    out.paste(img, (0, 0), mask)
    return out


def save_resized(img: Image.Image, path: Path, size: tuple[int, int]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    resized = img.resize(size, Image.Resampling.LANCZOS)
    resized.save(path, format="PNG")


def generate_windows_assets(master_1024: Image.Image) -> None:
    WIN_DIR.mkdir(parents=True, exist_ok=True)

    # 1. magix.ico (rounded squircle with transparent corners for crisp Windows desktop/taskbar icon)
    ico_master = apply_mask(master_1024, mode="squircle")
    ico_sizes = [(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
    ico_master.save(WIN_DIR / "magix.ico", format="ICO", sizes=ico_sizes)

    # 2. magix_tray.png (32x32) & magix_tray_64.png (64x64) - circular badge with transparent outer background
    tray_master = apply_mask(render_master_square(1024, emblem_scale=1.08), mode="circle")
    save_resized(tray_master, WIN_DIR / "magix_tray.png", (32, 32))
    save_resized(tray_master, WIN_DIR / "magix_tray_64.png", (64, 64))

    # 3. magix_header.png (512x128 wide HUD banner) & magix_splash_256.png (256x256)
    banner_w, banner_h = 1024, 256
    banner = Image.new("RGBA", (banner_w, banner_h), BG_DARK)
    bdraw = ImageDraw.Draw(banner)
    # Subtle horizontal HUD accent lines
    bdraw.line([(48, banner_h // 2), (380, banner_h // 2)], fill=(30, 136, 229, 90), width=3)
    bdraw.line([(644, banner_h // 2), (976, banner_h // 2)], fill=(30, 136, 229, 90), width=3)
    bdraw.line([(96, banner_h // 2 - 22), (340, banner_h // 2 - 22)], fill=(0, 229, 255, 65), width=2)
    bdraw.line([(684, banner_h // 2 + 22), (928, banner_h // 2 + 22)], fill=(0, 229, 255, 65), width=2)
    emblem_small = render_hud_emblem(224, scale=1.05, monochrome=False)
    banner.alpha_composite(emblem_small, ((banner_w - 224) // 2, (banner_h - 224) // 2))
    save_resized(banner, WIN_DIR / "magix_header.png", (512, 128))
    save_resized(master_1024, WIN_DIR / "magix_splash_256.png", (256, 256))


def generate_android_assets(master_1024: Image.Image) -> None:
    AND_DIR.mkdir(parents=True, exist_ok=True)

    # Adaptive icon foreground (safe-zone scaled ~66/108 = 0.611, slightly generous 0.62)
    fg_master = render_hud_emblem(1024, scale=0.62, monochrome=False)
    bg_master = render_radial_bg(1024)

    adaptive_densities = {
        "mipmap-mdpi": 108,
        "mipmap-hdpi": 162,
        "mipmap-xhdpi": 216,
        "mipmap-xxhdpi": 324,
        "mipmap-xxxhdpi": 432,
    }
    for folder, px in adaptive_densities.items():
        save_resized(fg_master, AND_DIR / folder / "ic_launcher_foreground.png", (px, px))
        save_resized(bg_master, AND_DIR / folder / "ic_launcher_background.png", (px, px))

    # Legacy ic_launcher & ic_launcher_round
    legacy_squircle = apply_mask(master_1024, mode="squircle")
    legacy_round = apply_mask(master_1024, mode="circle")
    legacy_densities = {
        "mipmap-mdpi": 48,
        "mipmap-hdpi": 72,
        "mipmap-xhdpi": 96,
        "mipmap-xxhdpi": 144,
        "mipmap-xxxhdpi": 192,
    }
    for folder, px in legacy_densities.items():
        save_resized(legacy_squircle, AND_DIR / folder / "ic_launcher.png", (px, px))
        save_resized(legacy_round, AND_DIR / folder / "ic_launcher_round.png", (px, px))

    # Monochrome status-bar/notification icon (ic_stat_magix.png)
    mono_master = render_hud_emblem(1024, scale=1.02, monochrome=True)
    stat_densities = {
        "drawable-mdpi": 24,
        "drawable-hdpi": 36,
        "drawable-xhdpi": 48,
        "drawable-xxhdpi": 72,
        "drawable-xxxhdpi": 96,
    }
    for folder, px in stat_densities.items():
        save_resized(mono_master, AND_DIR / folder / "ic_stat_magix.png", (px, px))

    # Splash screen PNG (512x512)
    save_resized(master_1024, AND_DIR / "magix_splash.png", (512, 512))


def write_android_vector_xmls() -> None:
    drawable_dir = AND_DIR / "drawable"
    drawable_dir.mkdir(parents=True, exist_ok=True)

    # Pure vector status bar icon (24dp viewport)
    ic_stat_xml = """<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <!-- Outer segmented HUD arcs -->
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFFFFF"
        android:strokeWidth="1.4"
        android:strokeLineCap="round"
        android:pathData="M 12,2.8 A 9.2,9.2 0 0,1 20.6,8.8 M 20.6,15.2 A 9.2,9.2 0 0,1 12,21.2 M 6.2,19.1 A 9.2,9.2 0 0,1 3.4,8.8"/>
    <!-- Inner cyan-style HUD arcs -->
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFFFFF"
        android:strokeWidth="1.6"
        android:strokeLineCap="round"
        android:pathData="M 12,5.6 A 6.4,6.4 0 0,1 18.4,12 M 15.2,17.5 A 6.4,6.4 0 0,1 5.6,12 M 8.8,6.5 A 6.4,6.4 0 0,1 12,5.6"/>
    <!-- Central core ring and dot -->
    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFFFFF"
        android:strokeWidth="1.2"
        android:pathData="M 12,9.4 A 2.6,2.6 0 1,1 11.99,9.4 Z"/>
    <path
        android:fillColor="#FFFFFF"
        android:pathData="M 12,10.7 A 1.3,1.3 0 1,1 11.99,10.7 Z"/>
</vector>
"""
    (drawable_dir / "ic_stat_magix.xml").write_text(ic_stat_xml, encoding="utf-8")

    # Adaptive icon foreground vector (108dp viewport, 66dp safe zone centered)
    ic_fg_xml = """<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
    <!-- Outer cobalt HUD arcs (r=26) -->
    <path
        android:fillColor="#00000000"
        android:strokeColor="#1E88E5"
        android:strokeWidth="2.4"
        android:strokeLineCap="round"
        android:pathData="M 54,28 A 26,26 0 0,1 78.4,45 M 78.4,63 A 26,26 0 0,1 54,80 M 37.6,74 A 26,26 0 0,1 29.6,45"/>
    <!-- Primary electric-cyan HUD arcs (r=20) -->
    <path
        android:fillColor="#00000000"
        android:strokeColor="#00E5FF"
        android:strokeWidth="3.2"
        android:strokeLineCap="round"
        android:pathData="M 54,34 A 20,20 0 0,1 74,54 M 64,71.3 A 20,20 0 0,1 34,54 M 44,36.7 A 20,20 0 0,1 54,34"/>
    <!-- Inner cobalt counter-arcs (r=14) -->
    <path
        android:fillColor="#00000000"
        android:strokeColor="#1E88E5"
        android:strokeWidth="2.0"
        android:strokeLineCap="round"
        android:pathData="M 65.5,46 A 14,14 0 0,1 54,68 M 40,54 A 14,14 0 0,1 54,40"/>
    <!-- Central core -->
    <path
        android:fillColor="#00000000"
        android:strokeColor="#00E5FF"
        android:strokeWidth="1.6"
        android:pathData="M 54,46.5 A 7.5,7.5 0 1,1 53.99,46.5 Z"/>
    <path
        android:fillColor="#00E5FF"
        android:pathData="M 54,50 A 4,4 0 1,1 53.99,50 Z"/>
    <path
        android:fillColor="#E6FFFF"
        android:pathData="M 54,52.2 A 1.8,1.8 0 1,1 53.99,52.2 Z"/>
</vector>
"""
    (drawable_dir / "ic_launcher_foreground.xml").write_text(ic_fg_xml, encoding="utf-8")


def main() -> None:
    master_1024 = render_master_square(1024, emblem_scale=1.0)
    generate_windows_assets(master_1024)
    generate_android_assets(master_1024)
    write_android_vector_xmls()
    print("Generated all Magix brand assets successfully.")


if __name__ == "__main__":
    main()

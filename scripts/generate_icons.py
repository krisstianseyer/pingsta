from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
ICONS = ROOT / "src-tauri" / "icons"
BUILD = ROOT / "assets"
ICONS.mkdir(parents=True, exist_ok=True)
BUILD.mkdir(parents=True, exist_ok=True)

GREEN = (15, 122, 74, 255)
WHITE = (255, 255, 255, 255)
STATUS = {
    "ok": (23, 163, 94, 255),
    "slow": (201, 138, 18, 255),
    "down": (194, 65, 58, 255),
    "paused": (124, 140, 131, 255),
    "idle": (170, 182, 174, 255),
}


def rounded_icon(size: int = 1024) -> Image.Image:
    image = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)
    margin = int(size * 0.03)
    radius = int(size * 0.22)
    draw.rounded_rectangle(
        (margin, margin, size - margin, size - margin),
        radius=radius,
        fill=GREEN,
    )
    points = [
        (0.15, 0.55),
        (0.34, 0.55),
        (0.435, 0.32),
        (0.56, 0.70),
        (0.65, 0.46),
        (0.85, 0.46),
    ]
    scaled = [(int(x * size), int(y * size)) for x, y in points]
    draw.line(scaled, fill=WHITE, width=int(size * 0.058), joint="curve")
    for point in (scaled[0], scaled[-1]):
        r = int(size * 0.029)
        draw.ellipse(
            (point[0] - r, point[1] - r, point[0] + r, point[1] + r),
            fill=WHITE,
        )
    return image


def tray_icon(color: tuple[int, int, int, int], size: int = 64) -> Image.Image:
    scale = 4
    canvas = size * scale
    image = Image.new("RGBA", (canvas, canvas), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)
    pad = int(canvas * 0.06)
    draw.ellipse((pad, pad, canvas - pad, canvas - pad), fill=color)
    points = [
        (0.20, 0.53),
        (0.36, 0.53),
        (0.44, 0.34),
        (0.55, 0.68),
        (0.63, 0.46),
        (0.80, 0.46),
    ]
    scaled = [(int(x * canvas), int(y * canvas)) for x, y in points]
    draw.line(scaled, fill=WHITE, width=int(canvas * 0.075), joint="curve")
    return image.resize((size, size), Image.LANCZOS)


def main() -> None:
    source = rounded_icon(1024)
    source.save(BUILD / "app-icon.png")
    for name, color in STATUS.items():
        tray_icon(color).save(ICONS / f"tray-{name}.png")
    print("wrote", BUILD / "app-icon.png")
    for name in STATUS:
        print("wrote", ICONS / f"tray-{name}.png")


if __name__ == "__main__":
    main()

"""生成清映品牌应用图标（双矩形反射 + 中心光点）。

输出：
  src-tauri/icons/*         Tauri 打包所需图标（默认深靛蓝底）
  public/brand/*.png        深靛蓝 / 冷黑 / 银灰三版 512px 预览
  brand-preview.png         三版并排预览图

用法：python scripts/gen-icons.py
"""

import os

import numpy as np
from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ICON_DIR = os.path.join(ROOT, "src-tauri", "icons")
PUB_DIR = os.path.join(ROOT, "public", "brand")
PREVIEW = os.path.join(os.path.dirname(ROOT), "brand-preview.png")

# 品牌色
COLD_BLACK = (11, 13, 16)
GRAPHITE = (26, 29, 34)
SILVER = (184, 194, 204)
INDIGO = (30, 58, 138)
INDIGO_LIGHT = (59, 130, 246)
INDIGO_PALE = (147, 197, 253)


def linear_gradient(w: int, h: int, c1, c2) -> Image.Image:
    x = np.linspace(0.0, 1.0, w)[None, :]
    y = np.linspace(0.0, 1.0, h)[:, None]
    t = np.clip(0.68 * x + 0.32 * y, 0.0, 1.0)[..., None]
    a = np.array(c1, dtype=float)[None, None, :]
    b = np.array(c2, dtype=float)[None, None, :]
    arr = (a * (1.0 - t) + b * t).astype(np.uint8)
    return Image.fromarray(arr, "RGBA")


def make_mark(size: int, frame, sheet_a, sheet_b, edge, dot) -> Image.Image:
    """无背景的符号层（size x size，RGBA）。"""
    s = size
    layer = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)

    # 取景框
    d.rounded_rectangle(
        (int(s * 0.102), int(s * 0.305), int(s * 0.898), int(s * 0.883)),
        radius=int(s * 0.109),
        outline=frame,
        width=max(2, int(s * 0.066)),
    )

    # 反射片（自身画布旋转 -9°）
    sw, sh = int(s * 0.446), int(s * 0.531)
    pad = int(s * 0.20)
    sheet = Image.new("RGBA", (sw + pad * 2, sh + pad * 2), (0, 0, 0, 0))
    grad = linear_gradient(sw, sh, sheet_a, sheet_b)
    mask = Image.new("L", (sw, sh), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        (0, 0, sw - 1, sh - 1), radius=max(2, int(s * 0.070)), fill=255
    )
    sheet.paste(grad, (pad, pad), mask)
    ImageDraw.Draw(sheet).rounded_rectangle(
        (pad, pad, pad + sw - 1, pad + sh - 1),
        radius=max(2, int(s * 0.070)),
        outline=edge + (140,),
        width=max(1, int(s * 0.010)),
    )
    sheet = sheet.rotate(
        -7, resample=Image.BICUBIC, center=(pad + sw / 2, pad + sh / 2)
    )
    layer.alpha_composite(sheet, (int(s * 0.469) - pad, int(s * 0.086) - pad))

    # 中心光点
    dot_size = int(s * 0.36)
    ys, xs = np.mgrid[0:dot_size, 0:dot_size]
    cx = cy = dot_size / 2.0
    r = np.sqrt((xs - cx) ** 2 + (ys - cy) ** 2)
    core = np.clip(1.0 - r / (s * 0.045), 0.0, 1.0)
    halo = np.clip(1.0 - r / (s * 0.125), 0.0, 1.0) ** 2 * 0.45
    alpha = np.clip(np.maximum(core, halo), 0.0, 1.0)
    rgba = np.zeros((dot_size, dot_size, 4), dtype=np.uint8)
    rgba[..., 0:3] = dot[:3]
    rgba[..., 3] = (alpha * 255).astype(np.uint8)
    dot_img = Image.fromarray(rgba, "RGBA")
    layer.alpha_composite(
        dot_img, (int(s * 0.477) - dot_size // 2, int(s * 0.586) - dot_size // 2)
    )
    return layer


VARIANTS = {
    "indigo": dict(
        bg=INDIGO + (255,),
        frame=SILVER + (255,),
        sheet_a=INDIGO_LIGHT + (235,),
        sheet_b=(37, 99, 235, 235),
        edge=INDIGO_PALE,
        dot=(245, 249, 255),
    ),
    "black": dict(
        bg=COLD_BLACK + (255,),
        frame=SILVER + (255,),
        sheet_a=INDIGO_LIGHT + (235,),
        sheet_b=INDIGO + (235,),
        edge=INDIGO_PALE,
        dot=(245, 249, 255),
    ),
    "silver": dict(
        bg=SILVER + (255,),
        frame=INDIGO + (255,),
        sheet_a=INDIGO_LIGHT + (240,),
        sheet_b=INDIGO + (240,),
        edge=(255, 255, 255),
        dot=(255, 255, 255),
    ),
}


def render(variant: str, size: int) -> Image.Image:
    v = VARIANTS[variant]
    master = 1024
    bg = Image.new("RGBA", (master, master), (0, 0, 0, 0))
    ImageDraw.Draw(bg).rounded_rectangle(
        (0, 0, master - 1, master - 1), radius=int(master * 0.225), fill=v["bg"]
    )
    bg.alpha_composite(
        make_mark(master, v["frame"], v["sheet_a"], v["sheet_b"], v["edge"], v["dot"])
    )
    return bg.resize((size, size), Image.LANCZOS)


def main() -> None:
    os.makedirs(ICON_DIR, exist_ok=True)
    os.makedirs(PUB_DIR, exist_ok=True)

    # 默认图标：深靛蓝底（品牌感最强）
    default = render("indigo", 1024)
    sizes = {
        "32x32.png": 32,
        "128x128.png": 128,
        "128x128@2x.png": 256,
        "icon.png": 512,
        "Square30x30Logo.png": 30,
        "Square44x44Logo.png": 44,
        "Square71x71Logo.png": 71,
        "Square89x89Logo.png": 89,
        "Square107x107Logo.png": 107,
        "Square142x142Logo.png": 142,
        "Square150x150Logo.png": 150,
        "Square284x284Logo.png": 284,
        "Square310x310Logo.png": 310,
        "StoreLogo.png": 50,
    }
    for name, px in sizes.items():
        default.resize((px, px), Image.LANCZOS).save(os.path.join(ICON_DIR, name))

    default.save(
        os.path.join(ICON_DIR, "icon.ico"),
        format="ICO",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )
    try:
        default.save(os.path.join(ICON_DIR, "icon.icns"), format="ICNS")
    except Exception as e:  # macOS 图标在 Windows 上不参与打包
        print(f"icns skipped: {e}")

    # 三版预览
    for variant in VARIANTS:
        render(variant, 512).save(os.path.join(PUB_DIR, f"icon-{variant}.png"))

    # 并排预览图
    tile, gap = 256, 56
    canvas = Image.new("RGBA", (tile * 3 + gap * 4, tile + gap * 2), (11, 13, 16, 255))
    for i, variant in enumerate(["indigo", "black", "silver"]):
        canvas.alpha_composite(
            render(variant, tile), (gap + i * (tile + gap), gap)
        )
    canvas.convert("RGB").save(PREVIEW)
    print(f"done: {PREVIEW}")


if __name__ == "__main__":
    main()



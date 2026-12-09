"""Probe only (dwarf variants study, assets/concept/dwarf-variants/ETUDE.md): derives colour-region
masks from the dwarf's baked Tripo texture, with no hand painting, and writes
godot/probes/dwarf_regions.png for godot/probes/variants.gd. Headless:

    blender -b --factory-startup -P tools/blender/probe_regions.py

Each pixel of the base colour is classified by hue, saturation and value (sRGB as stored):
R = beard and hair (bright saturated orange), G = tunic (crimson), B = skin (light, weakly
saturated peach). Soft edges (smoothstep), then a 5x5 box blur against speckle. Prints each
region's share of the texture and its mean colour, which the shader uses as the reference to
keep the shading when it recolours. Not used by the game.
"""

import os

import bpy
import numpy as np

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
TEXTURE = os.path.join(ROOT, "godot/models/dwarf_Color_75c87484-4261-4254-86fa-036ab5515afc.jpg")
OUT = os.path.join(ROOT, "godot/probes/dwarf_regions.png")


def smooth(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0.0, 1.0)
    return t * t * (3 - 2 * t)


def band(lo, hi, soft, x):
    return smooth(lo - soft, lo, x) * (1.0 - smooth(hi, hi + soft, x))


def blur(m, r=2):
    p = np.pad(m, r, mode="edge")
    out = np.zeros_like(m)
    for dy in range(2 * r + 1):
        for dx in range(2 * r + 1):
            out += p[dy:dy + m.shape[0], dx:dx + m.shape[1]]
    return out / (2 * r + 1) ** 2


def main():
    img = bpy.data.images.load(TEXTURE)
    w, h = img.size
    px = np.array(img.pixels[:], dtype=np.float32).reshape(h, w, 4)[:, :, :3]
    r, g, b = px[..., 0], px[..., 1], px[..., 2]
    mx = px.max(2)
    d = mx - px.min(2) + 1e-6
    hue = np.where(mx == r, ((g - b) / d) % 6, np.where(mx == g, (b - r) / d + 2, (r - g) / d + 4)) * 60.0
    sat = d / (mx + 1e-6)
    hue_s = np.where(hue > 180, hue - 360, hue)  # -180..180: crimson sits around -5
    # Beard: very saturated (shadowed strands too), or saturated and bright; the leather apron
    # has the same hue but is darker and less saturated.
    beard = band(6, 30, 4, hue_s) * np.maximum(smooth(0.72, 0.8, sat) * smooth(0.3, 0.38, mx),
                                               smooth(0.62, 0.68, sat) * smooth(0.55, 0.62, mx))
    tunic = band(-28, 4, 4, hue_s) * smooth(0.45, 0.55, sat) * smooth(0.12, 0.2, mx)
    # Skin: redder than the brass helmet (hue about 30 to 35 there), weakly saturated, light.
    skin = band(8, 24, 3, hue_s) * band(0.25, 0.52, 0.05, sat) * smooth(0.55, 0.65, mx)
    masks = [blur(m) for m in (beard, tunic, skin)]
    for name, m in zip(("beard", "tunic", "skin"), masks):
        wsum = m.sum()
        mean = (px * m[..., None]).sum((0, 1)) / max(wsum, 1e-6)
        print(f"probe_regions: {name}: share {float((m > 0.5).mean()):.3f}, mean sRGB "
              f"{tuple(round(float(c), 3) for c in mean)}", flush=True)
    rgba = np.stack(masks + [np.ones_like(masks[0])], 2).astype(np.float32)
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    out = bpy.data.images.new("regions", w, h, alpha=False)
    out.pixels = rgba.ravel()
    out.filepath_raw = OUT
    out.file_format = "PNG"
    out.save()
    print("probe_regions: wrote", OUT, flush=True)


if __name__ == "__main__":
    main()

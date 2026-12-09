#!/usr/bin/env bash
# Regenerates app logos/icons for Desktop, Android TV, Apple TV (tvOS), and Vega OS
# from packaging/icon.svg (or an optional SVG path passed as $1).
# Needs: inkscape, python3.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

if [[ $# -gt 0 ]]; then
  SRC_SVG="$1"
  if [[ ! -f "$SRC_SVG" ]]; then
    echo "error: SVG not found: $SRC_SVG" >&2
    exit 1
  fi
  cp "$SRC_SVG" packaging/icon.svg
fi

SVG="packaging/icon.svg"
if [[ ! -f "$SVG" ]]; then
  echo "error: $SVG not found" >&2
  exit 1
fi

for cmd in inkscape python3; do
  command -v "$cmd" >/dev/null 2>&1 || { echo "error: $cmd is required" >&2; exit 1; }
done

echo "==> Desktop icons (macOS, Linux, Windows, Slint)"
bash packaging/make_icons.sh

echo "==> Mobile/TV assets (Android TV, Apple TV, Vega OS)"
python3 - <<'PY'
import json
import os
import re
import subprocess
import tempfile
import xml.etree.ElementTree as ET

SVG_PATH = "packaging/icon.svg"
SVG_NS = "http://www.w3.org/2000/svg"
ANDROID_NS = "http://schemas.android.com/apk/res/android"

def parse_color(val, default="#0C0E11"):
    if not val or val == "none":
        return None
    val = val.strip()
    m = re.match(r"rgb\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*\)", val)
    if m:
        r, g, b = (int(x) for x in m.groups())
        return f"#{r:02X}{g:02X}{b:02X}"
    if val.startswith("#"):
        if len(val) == 4:
            return "#" + "".join(c * 2 for c in val[1:]).upper()
        return val.upper()
    return default

def strip_ns(tag):
    return tag.split("}", 1)[-1]

tree = ET.parse(SVG_PATH)
root = tree.getroot()
vb = root.attrib.get("viewBox", "0 0 96 96").split()
vb_x, vb_y, vb_w, vb_h = (float(v) for v in vb)

# Extract inner elements, detecting a full-bleed background <rect> if present.
bg_color = "#0C0E11"
fg_elements = []
for i, child in enumerate(list(root)):
    tag = strip_ns(child.tag)
    if i == 0 and tag == "rect":
        w = float(child.attrib.get("width", "0"))
        h = float(child.attrib.get("height", "0"))
        if w >= vb_w * 0.95 and h >= vb_h * 0.95:
            c = parse_color(child.attrib.get("fill"))
            if c:
                bg_color = c
            continue
    fg_elements.append(child)

def elem_to_svg(el):
    # Serialize element without ns0 prefix
    s = ET.tostring(el, encoding="unicode")
    return re.sub(r'\s+xmlns(?::\w+)?="[^"]*"', "", s).replace("ns0:", "")

fg_inner_svg = "\n".join(elem_to_svg(e) for e in fg_elements)

def render_svg(svg_str, w, h, out_path):
    os.makedirs(os.path.dirname(out_path), exist_ok=True)
    with tempfile.NamedTemporaryFile(suffix=".svg", mode="w", delete=False) as f:
        f.write(svg_str)
        tmp = f.name
    try:
        subprocess.run(
            ["inkscape", tmp, "-w", str(w), "-h", str(h), "-o", out_path],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
    finally:
        os.unlink(tmp)

def compose_svg(w, h, with_bg=True, scale_ratio=0.72):
    size = min(w, h) * scale_ratio
    scale = size / vb_w
    tx = (w - size) / 2.0 - vb_x * scale
    ty = (h - size) / 2.0 - vb_y * scale
    bg = f'<rect width="{w}" height="{h}" fill="{bg_color}"/>' if with_bg else ""
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">'
        f'{bg}<g transform="translate({tx:.3f} {ty:.3f}) scale({scale:.6f})">{fg_inner_svg}</g></svg>'
    )

# 1. Android TV (apps/android/tv)
android_res = "apps/android/tv/src/main/res"
if os.path.isdir(android_res):
    with open(os.path.join(android_res, "values/colors.xml"), "w") as f:
        f.write(f'<?xml version="1.0" encoding="utf-8"?>\n<resources>\n    <color name="brand_surface">{bg_color}</color>\n</resources>\n')

    render_svg(compose_svg(640, 360, with_bg=True, scale_ratio=0.667), 640, 360, os.path.join(android_res, "drawable-xhdpi/banner.png"))

    def svg_to_vd_nodes(el, indent="        "):
        tag = strip_ns(el.tag)
        out = []
        if tag == "g":
            tf = el.attrib.get("transform", "")
            attrs = []
            # Support matrix(a b c d e f) when pure rotation+translation, or translate/scale/rotate
            m_rot = re.match(r"matrix\(\s*([-\d.]+)[,\s]+([-\d.]+)[,\s]+([-\d.]+)[,\s]+([-\d.]+)[,\s]+([-\d.]+)[,\s]+([-\d.]+)\s*\)", tf)
            if m_rot:
                import math
                a, b, c, d, e, f = (float(x) for x in m_rot.groups())
                deg = math.degrees(math.atan2(b, a))
                attrs.append(f'android:rotation="{deg:.4f}".rstrip("0").rstrip(".")')
                # Decompose rotation around (0,0) then translate(e, f)
                attrs = [f'android:translateX="{e}"', f'android:translateY="{f}"', f'android:rotation="{deg:.4f}"']
            attr_str = (" " + " ".join(attrs)) if attrs else ""
            out.append(f"{indent}<group{attr_str}>")
            for ch in el:
                out.extend(svg_to_vd_nodes(ch, indent + "    "))
            out.append(f"{indent}</group>")
        elif tag in ("path", "circle", "rect"):
            d = el.attrib.get("d", "")
            if tag == "circle":
                cx = float(el.attrib.get("cx", 0))
                cy = float(el.attrib.get("cy", 0))
                r = float(el.attrib.get("r", 0))
                d = f"M{cx},{cy - r} A{r},{r} 0 1,1 {cx},{cy + r} A{r},{r} 0 1,1 {cx},{cy - r} Z"
            elif tag == "rect":
                x = float(el.attrib.get("x", 0))
                y = float(el.attrib.get("y", 0))
                rw = float(el.attrib.get("width", 0))
                rh = float(el.attrib.get("height", 0))
                d = f"M{x},{y} h{rw} v{rh} h{-rw} Z"
            attrs = []
            fill = parse_color(el.attrib.get("fill", "black"))
            stroke = parse_color(el.attrib.get("stroke", "none"))
            op = el.attrib.get("opacity")
            if fill:
                attrs.append(f'android:fillColor="#FF{fill[1:]}"')
                if op:
                    attrs.append(f'android:fillAlpha="{op}"')
            if stroke:
                attrs.append(f'android:strokeColor="#FF{stroke[1:]}"')
                sw = re.sub(r"px$", "", el.attrib.get("stroke-width", "1"))
                attrs.append(f'android:strokeWidth="{sw}"')
                if "stroke-linecap" in el.attrib:
                    attrs.append(f'android:strokeLineCap="{el.attrib["stroke-linecap"]}"')
                if "stroke-linejoin" in el.attrib:
                    attrs.append(f'android:strokeLineJoin="{el.attrib["stroke-linejoin"]}"')
                if op:
                    attrs.append(f'android:strokeAlpha="{op}"')
            attrs.append(f'android:pathData="{d}"')
            joined = f"\n{indent}    ".join(attrs)
            out.append(f"{indent}<path\n{indent}    {joined} />")
        return out

    vd_body = "\n".join(line for el in fg_elements for line in svg_to_vd_nodes(el))
    safe = 66.0 / vb_w
    off = (108.0 - 66.0) / 2.0
    fg_group = (
        f'    <group\n'
        f'        android:translateX="{off:.2f}"\n'
        f'        android:translateY="{off:.2f}"\n'
        f'        android:scaleX="{safe:.6f}"\n'
        f'        android:scaleY="{safe:.6f}">\n'
        f'{vd_body}\n'
        f'    </group>'
    )
    with open(os.path.join(android_res, "drawable/ic_launcher_foreground.xml"), "w") as f:
        f.write(
            '<vector xmlns:android="http://schemas.android.com/apk/res/android"\n'
            '    android:width="108dp"\n'
            '    android:height="108dp"\n'
            '    android:viewportWidth="108"\n'
            '    android:viewportHeight="108">\n'
            f'{fg_group}\n'
            '</vector>\n'
        )
    with open(os.path.join(android_res, "mipmap-anydpi/ic_launcher.xml"), "w") as f:
        f.write(
            '<vector xmlns:android="http://schemas.android.com/apk/res/android"\n'
            '    android:width="108dp"\n'
            '    android:height="108dp"\n'
            '    android:viewportWidth="108"\n'
            '    android:viewportHeight="108">\n'
            f'    <path android:fillColor="#FF{bg_color[1:]}" android:pathData="M0,0h108v108h-108z" />\n'
            f'{fg_group}\n'
            '</vector>\n'
        )
    print("  updated Android TV")

# 2. Apple TV (apps/apple/ParaboleTV)
apple_assets = "apps/apple/ParaboleTV/Assets.xcassets"
if os.path.isdir("apps/apple/ParaboleTV"):
    brand = os.path.join(apple_assets, "App Icon & Top Shelf Image.brandassets")
    info = {"author": "xcode", "version": 1}

    def write_json(path, obj):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as f:
            json.dump(obj, f, indent=2)
            f.write("\n")

    write_json(os.path.join(apple_assets, "Contents.json"), {"info": info})
    write_json(os.path.join(brand, "Contents.json"), {
        "assets": [
            {"filename": "App Icon - App Store.imagestack", "idiom": "tv", "role": "primary-app-icon", "size": "1280x768"},
            {"filename": "App Icon.imagestack", "idiom": "tv", "role": "primary-app-icon", "size": "400x240"},
            {"filename": "Top Shelf Image Wide.imageset", "idiom": "tv", "role": "top-shelf-image-wide", "size": "2320x720"},
            {"filename": "Top Shelf Image.imageset", "idiom": "tv", "role": "top-shelf-image", "size": "1920x720"},
        ],
        "info": info,
    })

    for stack_name, sizes in [
        ("App Icon.imagestack", [("1x", 400, 240), ("2x", 800, 480)]),
        ("App Icon - App Store.imagestack", [("1x", 1280, 768)]),
    ]:
        stack = os.path.join(brand, stack_name)
        write_json(os.path.join(stack, "Contents.json"), {
            "info": info,
            "layers": [{"filename": "Front.imagestacklayer"}, {"filename": "Back.imagestacklayer"}],
        })
        for layer, is_bg in [("Back", True), ("Front", False)]:
            layer_dir = os.path.join(stack, f"{layer}.imagestacklayer")
            write_json(os.path.join(layer_dir, "Contents.json"), {"info": info})
            cset = os.path.join(layer_dir, "Content.imageset")
            images = []
            for scale_str, w, h in sizes:
                fname = f"{layer.lower()}_{scale_str}.png"
                svg = (
                    f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect width="{w}" height="{h}" fill="{bg_color}"/></svg>'
                    if is_bg
                    else compose_svg(w, h, with_bg=False)
                )
                render_svg(svg, w, h, os.path.join(cset, fname))
                images.append({"filename": fname, "idiom": "tv", "scale": scale_str})
            write_json(os.path.join(cset, "Contents.json"), {"images": images, "info": info})

    for set_name, sizes in [
        ("Top Shelf Image.imageset", [("1x", 1920, 720), ("2x", 3840, 1440)]),
        ("Top Shelf Image Wide.imageset", [("1x", 2320, 720), ("2x", 4640, 1440)]),
    ]:
        cset = os.path.join(brand, set_name)
        images = []
        for scale_str, w, h in sizes:
            fname = f"top_shelf_{scale_str}.png"
            render_svg(compose_svg(w, h, with_bg=True), w, h, os.path.join(cset, fname))
            images.append({"filename": fname, "idiom": "tv", "scale": scale_str})
        write_json(os.path.join(cset, "Contents.json"), {"images": images, "info": info})
    print("  updated Apple TV")

# 3. Vega OS (apps/vega, when present on branch)
if os.path.isdir("apps/vega"):
    render_svg(open(SVG_PATH).read(), 512, 512, "apps/vega/assets/image/parabole.png")
    print("  updated Vega OS (apps/vega/assets/image/parabole.png)")
else:
    print("  skipped Vega OS (apps/vega not present on this branch)")
PY

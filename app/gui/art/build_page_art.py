# Renders the art for KLL's public download page (app/gui/redesign/download/) in Blender, in the same
# clay style as the app art: rounded slabs with raised symbols, soft studio light, transparent background.
#
#   blender -b --factory-startup -P app/gui/art/build_page_art.py -- --out DIR [--only name,name] [--samples 80]
#
# Writes DIR/<name>.png at 2x the size the page uses; app/gui/art/export_page.mjs scales them down into
# app/gui/redesign/download/assets/ (webp, plus og.png and the favicons, all built from these renders).
#
# The helpers and the mark come from build_icons.py itself (its source is run up to its render loop),
# so the page's mark is the app icon's mark. Illustrations mix KLL blue with luaulifter's lavender.
#
#   mark            the KLL mark, hero size (also the source of og.png and the favicons)
#   how-install     install & connect: the app window, a cable and plug up to a cloud
#   how-capture     capture in-game: a game window with capture brackets around the player
#   how-lift        get the lifted source: a page of code rising out of a crate
#   why-potassium   your own executor: a chip with a shield on its core
#   why-server      server-side lift: a server stack and an up arrow
#   why-keys        keys never leave the box: a padlock with a key on its face
#   why-ui          the glass app: a frosted panel over colour

import bpy, math, os, sys

HERE = os.path.dirname(os.path.abspath(globals().get("__file__") or sys.argv[sys.argv.index("-P") + 1]))
_src = open(os.path.join(HERE, "build_icons.py")).read()
_cut = "\nfor name, (build, size, style) in ICONS.items():"
assert _cut in _src, "build_icons.py changed shape: its render loop marker was not found"
# defines arg/OUT/SAMPLES/ONLY (same CLI), rgb, COL, mat, clear, slab, tube, ball, rounded_rect, ring, rot,
# CIRCLE, icon_mark and stage
exec(compile(_src.split(_cut)[0], os.path.join(HERE, "build_icons.py"), "exec"), globals())

OUT = arg("--out", "kll-page-art")
SAMPLES = int(arg("--samples", "80"))

# luaulifter's tokens next to KLL's (lsdc-d1213/art/icons/build.py, luaulifter/static/console.css)
COL.update({"lavender": "#b4befe", "lavink": "#2b2d55", "lavdeep": "#8f9ae8", "llgreen": "#8fbf8a",
            "glass": "#f2f4ff"})

def accent():
    return mat("Accent", "accent", 0.42, 0.35)

def lavender():
    return mat("Lavender", "lavender", 0.5, 0.25)

def paper():
    return mat("Paper", "paper", 0.5, 0.2)

def ink():
    return mat("Ink", "ink", 0.45)

def arc(cx, cy, r, a0, a1, step=6):
    n = max(2, int(abs(a1 - a0) / step))
    return [(cx + r * math.cos(math.radians(a0 + (a1 - a0) * i / n)),
             cy + r * math.sin(math.radians(a0 + (a1 - a0) * i / n))) for i in range(n + 1)]

def curve(p0, p1, p2, p3, n=24):
    """A cubic bezier sampled into poly points (for cables)."""
    out = []
    for i in range(n + 1):
        t = i / n
        u = 1 - t
        out.append(tuple(u ** 3 * a + 3 * u * u * t * b + 3 * u * t * t * c + t ** 3 * d
                         for a, b, c, d in zip(p0, p1, p2, p3)))
    return out

def cloud(cx, cy, s):
    """A cloud outline: the union of three bumps and a flat base, traced by rays from its middle."""
    circles = [(-0.42, -0.06, 0.3), (0.02, 0.14, 0.42), (0.44, -0.04, 0.3)]
    box = (-0.42, 0.44, -0.36, 0.0)  # x0, x1, y0, y1
    pts = []
    for i in range(120):
        a = 2 * math.pi * i / 120
        dx, dy = math.cos(a), math.sin(a)
        best = 0.0
        for ccx, ccy, r in circles:
            b = dx * ccx + dy * ccy
            disc = b * b - (ccx * ccx + ccy * ccy) + r * r
            if disc >= 0:
                best = max(best, b + math.sqrt(disc))
        ts = []
        for t in ((box[0] / dx, box[1] / dx) if abs(dx) > 1e-6 else ()) + ((box[2] / dy, box[3] / dy) if abs(dy) > 1e-6 else ()):
            if t > 0:
                x, y = t * dx, t * dy
                if box[0] - 1e-6 <= x <= box[1] + 1e-6 and box[2] - 1e-6 <= y <= box[3] + 1e-6:
                    ts.append(t)
        if ts:
            best = max(best, max(ts))
        pts.append((cx + s * best * dx, cy + s * best * dy, "VECTOR"))
    return pts

def window(cx, cy, w, h, body, bar_dots, depth=0.05, bevel=0.07):
    """An app/game window: a body slab with three title-bar dots in its top-left corner."""
    slab("Window", rounded_rect(w, h, 0.14, cx=cx, cy=cy), body, depth=depth, bevel=bevel)
    top = cy + h / 2 - 0.1
    for i in range(3):
        ball(f"Dot{i}", cx - w / 2 + 0.13 + i * 0.12, top, 0.042, bar_dots, z=depth + bevel + 0.02)

# ------------------------------------------------------------------ how it works (512 px, shown ~160)
def how_install():
    # the KLL app (a blue window, its screen showing the fork-and-crate in small) plugged up into a cloud
    window(-0.4, -0.38, 1.12, 0.9, accent(), ink())
    slab("Screen", rounded_rect(0.9, 0.56, 0.08, cx=-0.4, cy=-0.48), paper(), depth=0.02, bevel=0.03, z=0.1)
    deep = mat("AccentDeep", "accentdeep", 0.45)
    tube("Row1", [(-0.72, -0.38), (-0.2, -0.38)], deep, radius=0.04, z=0.2)
    tube("Row2", [(-0.72, -0.56), (-0.36, -0.56)], deep, radius=0.04, z=0.2)
    ball("Live", 0.0, -0.56, 0.055, mat("Ok", "ok", 0.4, 0.2, emit=0.3), z=0.2)
    slab("Cloud", cloud(0.38, 0.48, 0.72), lavender(), depth=0.06, bevel=0.1)
    # cable from the window's right edge up to a plug seated under the cloud
    k = ink()
    tube("Cable", curve((0.2, -0.3), (0.62, -0.3), (0.42, -0.1), (0.42, 0.04)), k, radius=0.058, z=0.05)
    slab("Plug", rounded_rect(0.28, 0.2, 0.05, cx=0.42, cy=0.1), k, depth=0.04, bevel=0.04, z=0.05)
    p = paper()
    tube("Prong1", [(0.36, 0.22), (0.36, 0.32)], p, radius=0.032, z=0.05)
    tube("Prong2", [(0.48, 0.22), (0.48, 0.32)], p, radius=0.032, z=0.05)

def how_capture():
    # a lavender game window; on its dark screen a blocky player stands on the ground, framed by blue brackets
    window(0, -0.02, 1.62, 1.3, lavender(), mat("LavInk", "lavink", 0.45))
    slab("Screen", rounded_rect(1.38, 0.98, 0.1, cy=-0.1), ink(), depth=0.02, bevel=0.03, z=0.1)
    g = mat("Ground", "llgreen", 0.5, 0.2)
    tube("Ground", [(-0.6, -0.42), (0.6, -0.42)], g, radius=0.05, z=0.2)
    p = paper()
    slab("Body", rounded_rect(0.2, 0.26, 0.05, cy=-0.24), p, depth=0.03, bevel=0.04, z=0.22)
    slab("Head", rounded_rect(0.18, 0.16, 0.05, cy=0.0), p, depth=0.03, bevel=0.04, z=0.22)
    # capture frame: four corner brackets, raised above the screen
    a = mat("Bracket", "accent", 0.4, 0.3, emit=0.4)
    x0, x1, y0, y1, l = -0.36, 0.36, -0.36, 0.22, 0.16
    for nm, (cx, cy, sx, sy) in {"BL": (x0, y0, 1, 1), "BR": (x1, y0, -1, 1), "TL": (x0, y1, 1, -1),
                                 "TR": (x1, y1, -1, -1)}.items():
        tube(nm, [(cx, cy + sy * l), (cx, cy), (cx + sx * l, cy)], a, radius=0.045, z=0.4)
    # record dot in the top-right of the title bar
    ball("Rec", 0.66, 0.53, 0.06, mat("Rec", "accent", 0.4, 0.3, emit=0.8), z=0.14)

def how_lift():
    # a page of code rises out of a blue crate; a lavender chevron says "up"
    page = rounded_rect(0.88, 1.06, 0.1, cy=0.14)
    slab("Page", page, paper(), depth=0.03, bevel=0.05, z=0.0)
    k, lv, bl = ink(), mat("LavDeep", "lavdeep", 0.45, 0.2), mat("AccentDeep", "accentdeep", 0.45)
    rows = [(0.52, -0.28, 0.12, k), (0.38, -0.16, 0.24, bl), (0.24, -0.16, 0.06, lv), (0.10, -0.28, -0.02, k)]
    for i, (y, x0, x1, m) in enumerate(rows):
        tube(f"Row{i}", [(x0, y), (x1, y)], m, radius=0.038, z=0.1)
    tube("Row0b", [(0.2, 0.52), (0.28, 0.52)], lv, radius=0.038, z=0.1)
    tube("Row1b", [(0.08, 0.24), (0.26, 0.24)], k, radius=0.038, z=0.1)
    slab("Crate", rounded_rect(1.26, 0.66, 0.12, cy=-0.56), accent(), depth=0.06, bevel=0.08, z=0.3)
    deep = mat("AccentDeep", "accentdeep", 0.45)
    tube("Slat", [(-0.46, -0.56), (0.46, -0.56)], deep, radius=0.045, z=0.45)
    tube("Up", [(-0.18, 0.86), (0, 1.0), (0.18, 0.86)], lavender(), radius=0.06, z=0.1)

# ------------------------------------------------------------------ why KLL (256 px, shown ~64)
def why_potassium():
    # a chip: blue body, paper pins, a dark core carrying a lavender shield
    slab("Chip", rounded_rect(1.04, 1.04, 0.18), accent(), depth=0.06, bevel=0.08)
    p = paper()
    for i, t in enumerate((-0.3, 0, 0.3)):
        tube(f"PinL{i}", [(-0.62, t), (-0.84, t)], p, radius=0.055, z=0)
        tube(f"PinR{i}", [(0.62, t), (0.84, t)], p, radius=0.055, z=0)
        tube(f"PinT{i}", [(t, 0.62), (t, 0.84)], p, radius=0.055, z=0)
        tube(f"PinB{i}", [(t, -0.62), (t, -0.84)], p, radius=0.055, z=0)
    slab("Core", rounded_rect(0.58, 0.58, 0.1), ink(), depth=0.03, bevel=0.04, z=0.16)
    shield = [(-0.17, 0.19, "VECTOR"), (0.17, 0.19, "VECTOR"), (0.16, -0.01, "AUTO"), (0, -0.21, "VECTOR"),
              (-0.16, -0.01, "AUTO")]
    slab("Shield", shield, lavender(), depth=0.03, bevel=0.04, z=0.27)

def why_server():
    # three lavender server units, each with a blue light; a blue arrow lifts off to the right
    lv, k = lavender(), ink()
    led = mat("Led", "accent", 0.4, 0.3, emit=0.8)
    for i, y in enumerate((0.46, 0.0, -0.46)):
        slab(f"Unit{i}", rounded_rect(0.98, 0.34, 0.1, cx=-0.28, cy=y), lv, depth=0.05, bevel=0.06)
        tube(f"Slot{i}", [(-0.6, y), (-0.3, y)], k, radius=0.04, z=0.14)
        ball(f"Led{i}", 0.04, y, 0.055, led, z=0.14)
    a = mat("Arrow", "accent", 0.4, 0.3, emit=0.35)
    tube("Shaft", [(0.6, -0.62), (0.6, 0.56)], a, radius=0.075, z=0.1)
    tube("Head", [(0.36, 0.34), (0.6, 0.6), (0.84, 0.34)], a, radius=0.075, z=0.1)

def why_keys():
    # a closed padlock; on its face a dark key: the key stays locked in
    slab("Body", rounded_rect(1.34, 0.98, 0.24, cy=-0.3), accent(), depth=0.06, bevel=0.08)
    shackle = [(0.36, -0.02)] + arc(0, 0.38, 0.36, 0, 180) + [(-0.36, -0.02)]
    tube("Shackle", shackle, paper(), radius=0.085, z=0.0)
    k = ink()
    tube("Bow", ring(-0.28, -0.3, 0.14, 36), k, radius=0.055, z=0.2, closed=True)
    tube("Blade", [(-0.14, -0.3), (0.38, -0.3)], k, radius=0.055, z=0.2)
    tube("Tooth1", [(0.2, -0.3), (0.2, -0.44)], k, radius=0.05, z=0.2)
    tube("Tooth2", [(0.34, -0.3), (0.34, -0.42)], k, radius=0.05, z=0.2)

def glass_mat():
    m = bpy.data.materials.get("Glass") or bpy.data.materials.new("Glass")
    m.use_nodes = True
    p = m.node_tree.nodes.get("Principled BSDF")
    p.inputs["Base Color"].default_value = rgb(COL["glass"])
    p.inputs["Transmission Weight"].default_value = 1.0
    p.inputs["Roughness"].default_value = 0.4
    p.inputs["IOR"].default_value = 1.3
    p.inputs["Coat Weight"].default_value = 0.4
    p.inputs["Coat Roughness"].default_value = 0.05
    return m

def why_ui():
    # a frosted panel over a blue and a lavender blob that peek out past its corners; paper UI rows on the glass
    ball("BlobA", -0.42, 0.34, 0.5, mat("BlobA", "accent", 0.35, 0.3, emit=0.25), z=-0.45)
    ball("BlobB", 0.44, -0.32, 0.46, mat("BlobB", "lavender", 0.35, 0.3, emit=0.25), z=-0.45)
    slab("Panel", rounded_rect(1.36, 1.16, 0.22), glass_mat(), depth=0.05, bevel=0.06)
    p = paper()
    for i in range(3):
        ball(f"Dot{i}", -0.48 + i * 0.13, 0.4, 0.045, p, z=0.16)
    tube("Row1", [(-0.46, 0.08), (0.42, 0.08)], p, radius=0.05, z=0.16)
    tube("Row2", [(-0.46, -0.14), (0.2, -0.14)], p, radius=0.05, z=0.16)
    tube("Row3", [(-0.46, -0.36), (0.32, -0.36)], p, radius=0.05, z=0.16)

# name -> (builder, page px, tilt (x, z) in degrees, framing); rendered at 2x page px.
# framing: a number is a fixed ortho scale centred on the origin (the mark keeps the app icon's 1.98);
# ("fit", m) fits the camera to the art's silhouette with a margin of m (fraction of the frame) per side
ART = {
    "mark": (icon_mark, 768, (8, -9), 1.98),
    "how-install": (how_install, 512, (10, -14), ("fit", 0.06)),
    "how-capture": (how_capture, 512, (10, -14), ("fit", 0.06)),
    "how-lift": (how_lift, 512, (10, -14), ("fit", 0.06)),
    "why-potassium": (why_potassium, 256, (12, -16), ("fit", 0.04)),
    "why-server": (why_server, 256, (12, -16), ("fit", 0.04)),
    "why-keys": (why_keys, 256, (12, -16), ("fit", 0.04)),
    "why-ui": (why_ui, 256, (12, -16), ("fit", 0.04)),
}

def fit_camera(margin):
    """Centre the ortho camera on the art's projected silhouette (world X/Z: the camera looks along +Y)."""
    bpy.context.view_layer.update()
    dg = bpy.context.evaluated_depsgraph_get()
    xs, zs = [], []
    for ob in bpy.context.scene.objects:
        if ob.type not in ("MESH", "CURVE"):
            continue
        ev = ob.evaluated_get(dg)
        me = ev.to_mesh()
        mw = ev.matrix_world
        for v in me.vertices:
            w = mw @ v.co
            xs.append(w.x)
            zs.append(w.z)
        ev.to_mesh_clear()
    cx, cz = (min(xs) + max(xs)) / 2, (min(zs) + max(zs)) / 2
    span = max(max(xs) - min(xs), max(zs) - min(zs))
    cam = bpy.context.scene.camera
    cam.data.ortho_scale = span / (1 - 2 * margin)
    cam.location.x, cam.location.z = cx, cz

for name, (build, size, tilt, frame) in ART.items():
    if ONLY and name not in ONLY:
        continue
    clear()
    build()
    root = bpy.data.objects.new("Root", None)
    bpy.context.collection.objects.link(root)
    for ob in list(bpy.context.scene.objects):
        if ob is not root:
            ob.parent = root
    root.rotation_euler = (math.radians(90 - tilt[0]), 0, math.radians(tilt[1]))
    stage(size * 2, "clay", frame if isinstance(frame, float) else 2.0)
    scene = bpy.context.scene
    if not isinstance(frame, float):
        fit_camera(frame[1])
    if name == "why-ui":
        # let the frosted glass pass the page through where nothing is behind it
        scene.cycles.film_transparent_glass = True
        scene.cycles.film_transparent_roughness = 1.0
    scene.cycles.samples = SAMPLES
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    os.makedirs(OUT, exist_ok=True)
    scene.render.filepath = os.path.join(OUT, name + ".png")
    bpy.ops.render.render(write_still=True)
    print("kll-page-art", name, "->", scene.render.filepath)

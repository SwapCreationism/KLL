# Renders the KLL GUI art in Blender, in luaulifter's clay icon style (art/icons/build.py there):
# rounded slabs with a raised symbol, soft studio light, transparent background.
#
#   blender -b --factory-startup -P app/gui/art/build_icons.py -- --out DIR [--only name,name] [--samples 96]
#
# Writes DIR/<name>.png at 4x the size it is used at; app/gui/art/export.py scales them down
# into the paths the app loads (and builds the Windows .ico).
#
#   mark          the KLL mark (app icon, title-bar logo): a fork lifting a crate on an accent slab
#   state-ok      setup / step state: ready (green disc, check)
#   state-warn    setup / step state: missing (slate disc, bar and dot)
#   step-*        progress glyphs, one line set in the accent: prescreen, capture, scrub, upload, lift

import bpy, math, os, sys
from mathutils import Vector

argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
def arg(name, default=None):
    return argv[argv.index(name) + 1] if name in argv else default

OUT = arg("--out", "kll-art")
SAMPLES = int(arg("--samples", "96"))
ONLY = set(filter(None, (arg("--only", "") or "").split(",")))

def rgb(h):
    h = h.lstrip("#")
    c = [int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    return [x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c] + [1.0]

# KLL's tokens (app/gui/web/style.css): accent blue, ok green; ink is the dark UI, paper its text
COL = {"accent": "#6ea8fe", "accentdeep": "#4f86e0", "ink": "#16233f", "ok": "#5fd08a", "okink": "#163a24",
       "slate": "#5b6170", "paper": "#e8eaf0"}

def mat(name, hexkey, rough=0.55, coat=0.15, emit=0.0):
    m = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    m.use_nodes = True
    p = m.node_tree.nodes.get("Principled BSDF")
    p.inputs["Base Color"].default_value = rgb(COL[hexkey])
    p.inputs["Roughness"].default_value = rough
    p.inputs["Coat Weight"].default_value = coat
    p.inputs["Coat Roughness"].default_value = 0.35
    if emit:
        p.inputs["Emission Color"].default_value = rgb(COL[hexkey])
        p.inputs["Emission Strength"].default_value = emit
    return m

def clear():
    for ob in list(bpy.data.objects):
        bpy.data.objects.remove(ob, do_unlink=True)
    for c in (bpy.data.curves, bpy.data.meshes, bpy.data.lights, bpy.data.cameras):
        for x in list(c):
            c.remove(x)

def slab(name, pts, material, depth=0.1, bevel=0.14, z=0.0):
    """A closed 2D outline, filled, extruded and rounded (VECTOR points: the bevel rounds corners)."""
    cu = bpy.data.curves.new(name, "CURVE")
    cu.dimensions = "2D"
    cu.fill_mode = "BOTH"
    cu.extrude = depth
    cu.bevel_depth = bevel
    cu.bevel_resolution = 6
    cu.resolution_u = 24
    sp = cu.splines.new("BEZIER")
    sp.bezier_points.add(len(pts) - 1)
    for bp, (x, y, kind) in zip(sp.bezier_points, pts):
        bp.co = (x, y, 0)
        bp.handle_left_type = bp.handle_right_type = kind
    sp.use_cyclic_u = True
    ob = bpy.data.objects.new(name, cu)
    ob.location.z = z
    bpy.context.collection.objects.link(ob)
    ob.data.materials.append(material)
    return ob

def tube(name, pts, material, radius=0.075, z=0.27, closed=False):
    """A stroke (poly line) with a round cross-section."""
    cu = bpy.data.curves.new(name, "CURVE")
    cu.dimensions = "3D"
    cu.bevel_depth = radius
    cu.bevel_resolution = 8
    cu.use_fill_caps = True
    sp = cu.splines.new("POLY")
    sp.points.add(len(pts) - 1)
    for p, (x, y) in zip(sp.points, pts):
        p.co = (x, y, z, 1)
    sp.use_cyclic_u = closed
    ob = bpy.data.objects.new(name, cu)
    bpy.context.collection.objects.link(ob)
    ob.data.materials.append(material)
    return ob

def ball(name, x, y, r, material, z=0.27):
    bpy.ops.mesh.primitive_uv_sphere_add(radius=r, location=(x, y, z), segments=48, ring_count=24)
    ob = bpy.context.object
    ob.name = name
    bpy.ops.object.shade_smooth()
    ob.data.materials.append(material)
    return ob

def rounded_rect(w, h, r, cx=0.0, cy=0.0, n=10, kind="VECTOR"):
    pts = []
    for qx, qy, a0 in ((cx + w / 2 - r, cy + h / 2 - r, 0), (cx - w / 2 + r, cy + h / 2 - r, 90),
                       (cx - w / 2 + r, cy - h / 2 + r, 180), (cx + w / 2 - r, cy - h / 2 + r, 270)):
        for i in range(n + 1):
            a = math.radians(a0 + 90 * i / n)
            pts.append((qx + r * math.cos(a), qy + r * math.sin(a), kind))
    return pts

def ring(cx, cy, r, n=48):
    return [(cx + r * math.cos(2 * math.pi * i / n), cy + r * math.sin(2 * math.pi * i / n)) for i in range(n + 1)]

def rot(pts, deg, cx=0.0, cy=0.0):
    a = math.radians(deg)
    return [(cx + x * math.cos(a) - y * math.sin(a), cy + x * math.sin(a) + y * math.cos(a)) for x, y in pts]

CIRCLE = [(0.8, 0, "AUTO"), (0, 0.8, "AUTO"), (-0.8, 0, "AUTO"), (0, -0.8, "AUTO")]

# ------------------------------------------------------------------ the mark
def icon_mark():
    # app-icon squircle in the accent; a dark fork (mast + tine) lifts a light crate; a chevron says "up"
    slab("Slab", rounded_rect(1.64, 1.64, 0.36), mat("Accent", "accent", 0.42, 0.35), depth=0.06, bevel=0.1)
    ink = mat("Ink", "ink", 0.45)
    tube("Fork", [(-0.46, 0.5), (-0.46, -0.44), (0.5, -0.44)], ink, radius=0.085)
    # the crate rests on the tine: a raised paper block with its lid line in the deep accent
    slab("Crate", rounded_rect(0.66, 0.58, 0.1, cx=0.1, cy=-0.07), mat("Paper", "paper", 0.5, 0.2),
         depth=0.03, bevel=0.05, z=0.2)
    tube("Lid", [(-0.2, 0.08), (0.4, 0.08)], mat("AccentDeep", "accentdeep", 0.45), radius=0.04, z=0.3)
    tube("Up", [(-0.08, 0.44), (0.1, 0.6), (0.28, 0.44)], ink, radius=0.07)

# ------------------------------------------------------------------ state marks
def icon_state_ok():
    slab("Slab", CIRCLE, mat("Ok", "ok"))
    tube("Check", [(-0.34, 0.04), (-0.08, -0.22), (0.38, 0.3)], mat("OkInk", "okink", 0.45), radius=0.09)

def icon_state_warn():
    slab("Slab", CIRCLE, mat("Slate", "slate"))
    paper = mat("Paper", "paper", 0.45)
    tube("Bar", [(0, 0.38), (0, -0.08)], paper, radius=0.09)
    ball("Dot", 0, -0.36, 0.1, paper)

# ------------------------------------------------------------------ step glyphs (line set)
def line_mat():
    return mat("Line", "accent", 0.4, 0.2, emit=0.35)

LINE = 0.085

def step_prescreen():
    m = line_mat()
    tube("Lens", ring(-0.14, 0.14, 0.4), m, LINE, z=0)
    tube("Handle", [(0.15, -0.15), (0.58, -0.58)], m, LINE * 1.15, z=0)

def step_capture():
    m = line_mat()
    tube("Ring", ring(0, 0, 0.6), m, LINE, z=0)
    ball("Dot", 0, 0, 0.26, m, z=0)

def step_scrub():
    m = line_mat()
    # an eraser at an angle, its sleeve marked, rubbing along a line
    body = rot([(-0.5, -0.2), (0.5, -0.2), (0.5, 0.2), (-0.5, 0.2)], 38, 0.06, 0.14)
    tube("Eraser", body + body[:1], m, LINE, z=0, closed=True)
    tube("Sleeve", rot([(-0.12, -0.2), (-0.12, 0.2)], 38, 0.06, 0.14), m, LINE * 0.8, z=0)
    tube("Line", [(-0.62, -0.6), (0.62, -0.6)], m, LINE, z=0)

def step_upload():
    m = line_mat()
    tube("Shaft", [(0, -0.22), (0, 0.6)], m, LINE, z=0)
    tube("Head", [(-0.3, 0.3), (0, 0.6), (0.3, 0.3)], m, LINE, z=0)
    tube("Tray", [(-0.58, -0.14), (-0.58, -0.56), (0.58, -0.56), (0.58, -0.14)], m, LINE, z=0)

def step_lift():
    m = line_mat()
    tube("Fork", [(-0.56, 0.6), (-0.56, -0.56), (0.6, -0.56)], m, LINE, z=0)
    box = [(-0.3, -0.38), (0.42, -0.38), (0.42, 0.24), (-0.3, 0.24)]
    tube("Crate", box + box[:1], m, LINE, z=0, closed=True)
    tube("Up", [(-0.06, 0.44), (0.06, 0.58), (0.18, 0.44)], m, LINE * 0.85, z=0)

# name -> (builder, size in px, style); style "clay" tilts and lights, "line" faces the camera
ICONS = {
    "mark": (icon_mark, 1024, "clay"),
    "state-ok": (icon_state_ok, 256, "clay"),
    "state-warn": (icon_state_warn, 256, "clay"),
    "step-prescreen": (step_prescreen, 256, "line"),
    "step-capture": (step_capture, 256, "line"),
    "step-scrub": (step_scrub, 256, "line"),
    "step-upload": (step_upload, 256, "line"),
    "step-lift": (step_lift, 256, "line"),
}

def stage(size, style, ortho):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    try:
        prefs.compute_device_type = "METAL"
        prefs.get_devices()
        for d in prefs.devices:
            d.use = True
        scene.cycles.device = "GPU"
    except Exception:
        pass
    scene.cycles.samples = SAMPLES
    scene.cycles.use_denoising = True
    scene.render.film_transparent = True
    scene.render.resolution_x = scene.render.resolution_y = size
    scene.render.resolution_percentage = 100
    scene.view_settings.view_transform = "Standard"
    scene.view_settings.look = "None"
    world = bpy.data.worlds.get("World") or bpy.data.worlds.new("World")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs["Color"].default_value = (0.02, 0.02, 0.025, 1)
    world.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.6 if style == "clay" else 1.0
    scene.world = world
    def light(name, loc, energy, sz, color=(1, 1, 1)):
        l = bpy.data.lights.new(name, "AREA")
        l.energy, l.size, l.color = energy, sz, color
        o = bpy.data.objects.new(name, l)
        o.location = loc
        o.rotation_euler = (Vector((0, 0, 0.1)) - Vector(loc)).to_track_quat("-Z", "Y").to_euler()
        scene.collection.objects.link(o)
    # the camera sits on -Y looking along +Y; the icon stands up facing it
    light("Key", (-2.2, -3.4, 2.6), 200, 2.6)
    light("Fill", (2.8, -2.4, 0.4), 60, 3.0, (0.85, 0.88, 1.0))
    light("Rim", (0.5, 2.0, 3.0), 110, 1.8, (0.75, 0.8, 1.0))
    cam = bpy.data.cameras.new("Cam")
    cam.type = "ORTHO"
    cam.ortho_scale = ortho
    co = bpy.data.objects.new("Cam", cam)
    co.location = (0, -6, 0)
    co.rotation_euler = (math.radians(90), 0, 0)
    scene.collection.objects.link(co)
    scene.camera = co

for name, (build, size, style) in ICONS.items():
    if ONLY and name not in ONLY:
        continue
    clear()
    build()
    root = bpy.data.objects.new("Root", None)
    bpy.context.collection.objects.link(root)
    for ob in list(bpy.context.scene.objects):
        if ob is not root:
            ob.parent = root
    if style == "clay":
        # a small tilt so the bevel reads as 3D (less for the square mark, so it fills the icon)
        tilt = (8, -9) if name == "mark" else (12, -16)
        root.rotation_euler = (math.radians(90 - tilt[0]), 0, math.radians(tilt[1]))
        ortho = 1.98 if name == "mark" else 2.0
    else:
        root.rotation_euler = (math.radians(90), 0, 0)
        ortho = 1.86
    stage(size, style, ortho)
    os.makedirs(OUT, exist_ok=True)
    scene = bpy.context.scene
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.filepath = os.path.join(OUT, name + ".png")
    bpy.ops.render.render(write_still=True)
    print("kll-art", name, "->", scene.render.filepath)

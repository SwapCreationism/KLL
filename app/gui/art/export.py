# Scales build_icons.py's renders into the paths the KLL app loads, and builds the Windows .ico.
#
#   python3 -I app/gui/art/export.py RENDER_DIR      (run from the KLL repo root; needs macOS sips)
#
#   src-tauri/assets/icon.png     512   app/window icon (tauri.conf.json bundle.icon)
#   src-tauri/icons/256x256.png   256   same art
#   src-tauri/icons/icon.ico      16..256, PNG entries (tauri-build's Windows exe icon resource)
#   web/assets/logo.png           96    title-bar mark (shown at 24-48 px)
#   web/assets/state-*.png        32    setup / step state: ok (ready), warn (missing); @2x at 64
#   web/assets/step-*.png         32    progress glyphs; @2x at 64

import os, struct, subprocess, sys, tempfile

src = sys.argv[1]
gui = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")

def scale(name, size, out):
    os.makedirs(os.path.dirname(out), exist_ok=True)
    subprocess.run(["sips", "-z", str(size), str(size), os.path.join(src, name + ".png"), "--out", out],
                   check=True, capture_output=True)

def ico(out, sizes):
    blobs = []
    with tempfile.TemporaryDirectory() as tmp:
        for s in sizes:
            p = os.path.join(tmp, f"{s}.png")
            scale("mark", s, p)
            blobs.append((s, open(p, "rb").read()))
    head = struct.pack("<HHH", 0, 1, len(blobs))
    offset = 6 + 16 * len(blobs)
    entries, data = b"", b""
    for s, b in blobs:
        dim = 0 if s >= 256 else s
        entries += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(b), offset + len(data))
        data += b
    with open(out, "wb") as f:
        f.write(head + entries + data)

scale("mark", 512, os.path.join(gui, "src-tauri/assets/icon.png"))
scale("mark", 256, os.path.join(gui, "src-tauri/icons/256x256.png"))
ico(os.path.join(gui, "src-tauri/icons/icon.ico"), [16, 24, 32, 48, 64, 128, 256])
scale("mark", 96, os.path.join(gui, "web/assets/logo.png"))
for n in ("state-ok", "state-warn", "step-prescreen", "step-capture", "step-scrub", "step-upload", "step-lift"):
    scale(n, 32, os.path.join(gui, f"web/assets/{n}.png"))
    scale(n, 64, os.path.join(gui, f"web/assets/{n}@2x.png"))
print("exported to", os.path.normpath(gui))

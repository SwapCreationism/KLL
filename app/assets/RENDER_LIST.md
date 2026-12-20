# Blender render list — KLL GUI assets

All UI art is **pre-rendered static** (PNG/WebP), so the window idles at ~0 GPU and
never costs Roblox frames. No emoji icons, ever (house rule). Render in the owner's
icon style (the Buckeye/Primal pipeline). Export to `app/gui/web/assets/` with these
exact names; the frontend references them and degrades gracefully if missing.

| File | What | Size | Notes |
|---|---|---|---|
| `logo.webp` | KLL mark for the title bar | 48×48 @2x | flat, legible at 24px |
| `icon.png` | app/window + bundle icon | 512×512 | referenced by tauri.conf.json `bundle.icon` |
| `bg-shell.webp` | subtle header/panel backdrop | 1000×120 | very low contrast; static |
| `step-prescreen.webp` | step glyph: sandbox prescreen | 32×32 | rendered icon, not emoji |
| `step-capture.webp` | step glyph: capture on executor | 32×32 | |
| `step-scrub.webp` | step glyph: scrub/redact | 32×32 | |
| `step-upload.webp` | step glyph: upload | 32×32 | |
| `step-lift.webp` | step glyph: server lift | 32×32 | |
| `state-ok.webp` / `state-warn.webp` | step state marks | 16×16 | green/amber, rendered |

Motion (optional): only short pre-baked WebP loops, and the frontend must pause them
when Roblox is the foreground window. Default to fully static.

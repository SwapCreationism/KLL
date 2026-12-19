"""Potassium extension-point detection — READ-ONLY, Windows-side.

This module answers the design's one load-bearing, box-dependent question
(see ../docs/DESIGN.md, "Riding Potassium"): does the user's *own* Potassium
install expose a non-invasive extension point KLL could ride — an autoexec
folder, a local API, or a plugin hook?

What this does:    check whether known locations EXIST on disk.
What it NEVER does: write, inject, launch, drive, or patch anything; read file
contents; or touch Potassium's binary or updater. It is an existence probe and
nothing more. Confirming an extension point here does NOT start a capture — the
capture engine is server-supplied, gated, and intentionally absent from this
repo (see ../SECURITY.md, ../harness/README.md).

Point the probe at a specific folder with ``KLL_POTASSIUM_HOME``; otherwise it
checks a short list of conventional Windows locations and reports what it finds.
"""
import os

# Known extension-point shapes, as (relative path, kind). "dir" = a folder that
# would hold autoexec scripts / plugins; "file" = a local-API marker. These are
# existence checks only; nothing is read or executed.
_POINT_SUBPATHS = {
    "autoexec": [("autoexec", "dir"),
                 ("autoexecute", "dir"),
                 (os.path.join("scripts", "autoexec"), "dir")],
    "local_api": [("api.port", "file"),
                  (".potassium-api", "file")],
    "plugin_hook": [("plugins", "dir")],
}

SAFETY_NOTE = (
    "read-only existence probe; no executor was touched, nothing was launched, "
    "injected, or run. A found extension point does not start a capture."
)


def _candidate_homes():
    """Conventional Windows base folders for a Potassium install, best-effort.

    ``KLL_POTASSIUM_HOME`` wins if set. The rest are common per-user install
    locations; non-existent ones are simply skipped by the caller.
    """
    env = os.environ.get("KLL_POTASSIUM_HOME")
    if env:
        # An explicit override is exclusive: respect it and do not silently
        # fall back to auto-discovery if it does not exist.
        return [env]
    homes = []
    local = os.environ.get("LOCALAPPDATA")
    if local:
        homes.append(os.path.join(local, "Potassium"))
        homes.append(os.path.join(local, "Programs", "Potassium"))
    return homes


def _probe_home(home):
    """Return {point_name: path_or_None} for one base folder (read-only)."""
    points = {}
    for name, candidates in _POINT_SUBPATHS.items():
        hit = None
        for rel, kind in candidates:
            path = os.path.join(home, rel)
            exists = os.path.isdir(path) if kind == "dir" else os.path.isfile(path)
            if exists:
                hit = path
                break
        points[name] = hit
    return points


def detect_extension_points(home=None):
    """Probe for a Potassium extension point (read-only existence check).

    Returns a plain dict::

        {
          "home": <the base folder probed, or None if none exists>,
          "found": <bool: at least one extension point exists>,
          "points": {"autoexec": path|None, "local_api": path|None,
                      "plugin_hook": path|None},
          "safety_note": SAFETY_NOTE,
        }

    With ``home`` given, only that folder is probed. Otherwise the first
    existing candidate from :func:`_candidate_homes` is used; if none exists,
    ``home`` is ``None`` and ``found`` is ``False``.
    """
    homes = [home] if home is not None else _candidate_homes()
    chosen = next((h for h in homes if os.path.isdir(h)), None)

    empty = {name: None for name in _POINT_SUBPATHS}
    points = _probe_home(chosen) if chosen else empty
    return {
        "home": chosen,
        "found": any(points.values()),
        "points": points,
        "safety_note": SAFETY_NOTE,
    }

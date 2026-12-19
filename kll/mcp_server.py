"""KLL local MCP server (skeleton).

Exposes a narrow verb set to an agent — ``capture`` / ``status`` / ``report`` —
bounded by a SERVER-ISSUED session tier that the client can never raise. The real
capture path (driving the user's own Potassium via its extension point) is not
wired yet: it is blocked on the Potassium extension-point check, so ``capture``
returns a gated, explanatory stub and touches no executor.

The verb logic lives in SDK-independent ``do_*`` helpers so it stays unit-testable
without the MCP SDK installed; ``build_server`` wraps them as MCP tools.
"""
import os
import uuid

from kll.permissions import Tier, authorize, effective_tier, Denied
from kll.telemetry import build_error_report

try:  # SDK is optional at import time (unit tests don't need it)
    from mcp.server.fastmcp import FastMCP
    _HAVE_MCP = True
except Exception:  # pragma: no cover - depends on local install
    FastMCP = None
    _HAVE_MCP = False

# No endpoint is baked into the client; it comes from the environment, per user.
LL_ENDPOINT = os.environ.get("KLL_LL_ENDPOINT")


def _granted_tier() -> Tier:
    """The tier the LL server issued for this session.

    In production this is derived from the validated LL token. Here it reads an
    env default (BASIC) — and, per the iron rule, the client can never raise it.
    """
    name = os.environ.get("KLL_SESSION_TIER", "BASIC").upper()
    try:
        return Tier[name]
    except KeyError:
        return Tier.BASIC


class BridgeUnavailable(RuntimeError):
    pass


def _potassium_bridge():
    """Return the Potassium extension-point bridge, or raise.

    Not implemented: blocked on confirming Potassium's extension point
    (autoexec / local API / plugin hook). Until then, no real capture runs.
    """
    raise BridgeUnavailable(
        "Potassium bridge not wired yet (extension-point check pending). "
        "No executor was touched."
    )


# ---- SDK-independent verb implementations -------------------------------

def do_capture(script_ref: str, place_id: int, requested_tier: str = "BASIC") -> dict:
    """Validate authority, then (eventually) run the server-supplied harness.

    The agent names WHICH script to analyse; it never supplies code to run.
    """
    tier = effective_tier(_granted_tier(), Tier[requested_tier.upper()])
    if not authorize(tier, "capture"):
        raise Denied("capture requires at least BASIC")
    capture_id = uuid.uuid4().hex[:12]
    try:
        _potassium_bridge()  # raises until the bridge exists
    except BridgeUnavailable as exc:
        return {
            "capture_id": capture_id,
            "status": "blocked",
            "tier": tier.name,
            "place_id": place_id,
            "script_ref": script_ref,
            "reason": str(exc),
        }


def do_status(capture_id: str) -> dict:
    return {
        "capture_id": capture_id,
        "status": "unknown",
        "note": "no capture backend yet (extension-point check pending)",
    }


def do_report(stage: str, cause_code: str, stack: str = "", layer_hashes=None) -> dict:
    """Shape a debug report, redacted at the source before it leaves the machine."""
    return build_error_report(stage, cause_code, stack, layer_hashes or [])


# ---- MCP wiring ----------------------------------------------------------

def build_server():
    if not _HAVE_MCP:
        raise RuntimeError("mcp SDK not installed; cannot build the MCP server")
    mcp = FastMCP("kll")

    @mcp.tool()
    def capture(script_ref: str, place_id: int, requested_tier: str = "BASIC") -> dict:
        """Run the server-supplied harness over `script_ref` on the user's Potassium."""
        return do_capture(script_ref, place_id, requested_tier)

    @mcp.tool()
    def status(capture_id: str) -> dict:
        """Progress / kick-abort / completion for a capture."""
        return do_status(capture_id)

    @mcp.tool()
    def report(stage: str, cause_code: str, stack: str = "", layer_hashes: list = None) -> dict:
        """Build a redacted debug report for the LL debug endpoint."""
        return do_report(stage, cause_code, stack, layer_hashes)

    return mcp


if __name__ == "__main__":  # pragma: no cover
    build_server().run()

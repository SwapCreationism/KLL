"""KLL local MCP server (skeleton).

Exposes a narrow verb set to an agent — ``preflight`` / ``capture`` /
``status`` / ``report`` — bounded by a SERVER-ISSUED session tier that the
client can never raise. The real capture path (driving the user's own Potassium
via its extension point) is NOT wired: it is server-supplied, gated, and absent
from this repo. ``capture`` therefore always returns a gated, explanatory stub
and touches no executor.

The verb logic lives in SDK-independent ``do_*`` helpers so it stays
unit-testable without the MCP SDK installed; ``build_server`` wraps them as MCP
tools.
"""
import os
import uuid

from kll.bridge import detect_extension_points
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

# Explicit, out-of-band account-risk consent. A capture runs an adversarial
# loader on the USER'S real Roblox account and can get it kicked/banned
# (SECURITY.md, "Account-risk consent"). This is a human action taken before a
# run; it is read from the environment, never settable by the agent mid-run.
_CONSENT_VALUES = {"1", "yes", "true", "i_accept"}
CONSENT_ENV = "KLL_ACCOUNT_RISK_CONSENT"
CONSENT_REQUIRED_MSG = (
    "account-risk consent not given. A capture runs an untrusted loader on "
    "YOUR Roblox account on YOUR Potassium and can get that account banned. "
    "This is opt-in, out of band, per the operator — set %s explicitly to "
    "proceed. No executor was touched." % CONSENT_ENV
)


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


def _consent_given() -> bool:
    return os.environ.get(CONSENT_ENV, "").strip().lower() in _CONSENT_VALUES


class BridgeUnavailable(RuntimeError):
    pass


def _potassium_bridge():
    """Return the Potassium extension-point bridge, or raise.

    NEVER returns a live bridge: even when an extension point is detected, the
    capture engine (server-supplied harness + executor driver) is intentionally
    not implemented in this repo. This only produces an accurate, read-only
    status so the ``capture`` stub can explain itself. No executor is touched.
    """
    det = detect_extension_points()
    if det["found"]:
        names = ", ".join(k for k, v in det["points"].items() if v)
        raise BridgeUnavailable(
            "Potassium extension-point candidate(s) detected (%s) under %s, but "
            "the capture engine is server-supplied and not present in this repo; "
            "no capture was run. No executor was touched."
            % (names, det["home"]))
    raise BridgeUnavailable(
        "Potassium extension-point not confirmed on this machine"
        "%s; capture engine is not wired. No executor was touched."
        % ((" (checked %s)" % det["home"]) if det["home"] else
           " (no install found; set KLL_POTASSIUM_HOME)"))


# ---- SDK-independent verb implementations -------------------------------

def do_preflight() -> dict:
    """Read-only Potassium extension-point check. Touches no executor."""
    return detect_extension_points()


def do_capture(script_ref: str, place_id: int, requested_tier: str = "BASIC") -> dict:
    """Validate authority, then (eventually) run the server-supplied harness.

    The agent names WHICH script to analyse; it never supplies code to run.
    Returns a ``blocked`` stub today: no executor is ever touched here.
    """
    tier = effective_tier(_granted_tier(), Tier[requested_tier.upper()])
    if not authorize(tier, "capture"):
        raise Denied("capture requires at least BASIC")
    capture_id = uuid.uuid4().hex[:12]
    base = {
        "capture_id": capture_id,
        "tier": tier.name,
        "place_id": place_id,
        "script_ref": script_ref,
    }

    # Gate 1: is a capture even possible? (extension point + engine). Reported
    # first because it is the unconditional blocker today.
    try:
        _potassium_bridge()  # always raises in this repo
    except BridgeUnavailable as exc:
        return dict(base, status="blocked", reason=str(exc))

    # Gate 2 (reached only once a real bridge exists): explicit account-risk
    # consent, a human action taken before the run.
    if not _consent_given():
        return dict(base, status="blocked", reason=CONSENT_REQUIRED_MSG)

    # A real bridge + consent would hand off to the server-supplied harness,
    # which is not shipped here. Fail closed rather than run anything.
    return dict(base, status="blocked",
                reason="capture engine is server-supplied and not present in "
                       "this repo; nothing was executed.")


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
    def preflight() -> dict:
        """Read-only Potassium extension-point check; touches no executor."""
        return do_preflight()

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

"""Capture-pipeline orchestration — the box-independent core of the agent.

Encodes the flow proven end-to-end against sportsclub/Drill City (2026-12-19):

    prescreen in the sandbox (tiers 1-2, free, safe)
      -> if the sandbox lifted it: done, no executor touched
      -> if a gate defeats the sandbox: escalate to a tier-3 capture on the user's
         own Potassium (via the bridge, which rides Potassium's confirmed extension
         point: the autoexec folder)
      -> any failure: a redacted report, no raw capture

Permissions are enforced here (the agent can never raise its own tier — requested
is clamped to granted), and every error leaves through telemetry.build_error_report
so keys / HWIDs never appear. The Potassium bridge is injected (duck-typed:
`.capture(script_ref, place_id) -> dict`), so this module is fully unit-testable
without an executor and without the MCP SDK.
"""
from kll.permissions import Tier, authorize, effective_tier, Denied
from kll.telemetry import build_error_report

# Potassium's confirmed extension point (verified live 2026-12-19): the autoexec folder.
EXTENSION_POINT = "autoexec"


def decide(prescreen: dict) -> str:
    """Given a sandbox prescreen, decide the next step.

    prescreen: {"lifted": bool, "gated": bool}
      lifted  -> the sandbox recovered it; stop (no box).
      gated   -> a client-/server-validated gate beat the sandbox; escalate to capture.
      neither -> inconclusive.
    """
    if prescreen.get("lifted"):
        return "done"
    if prescreen.get("gated"):
        return "capture"
    return "inconclusive"


def run(sample_ref, place_id, granted_tier, requested_tier,
        *, prescreen, bridge=None, action="capture"):
    """Orchestrate one sample. Returns a plain result dict; never raises on a
    bridge failure (that becomes a redacted report). Raises Denied only when the
    effective tier does not permit `action`."""
    tier = effective_tier(granted_tier, requested_tier)   # clamp down; no self-escalation
    if not authorize(tier, action):                       # unknown action also -> Denied
        raise Denied("%r not permitted at tier %s" % (action, tier.name))

    pre = prescreen(sample_ref)
    step = decide(pre)

    if step == "done":
        return {"status": "lifted", "via": "sandbox", "tier": tier.name}
    if step == "inconclusive":
        return {"status": "inconclusive", "prescreen": pre, "tier": tier.name}

    # step == "capture": needs the real client (tier 3)
    if bridge is None:
        return {
            "status": "blocked",
            "reason": "no Potassium bridge wired (extension point: %s)" % EXTENSION_POINT,
            "tier": tier.name,
            "place_id": place_id,
        }
    try:
        cap = bridge.capture(sample_ref, place_id)
    except Exception as exc:  # any bridge/executor failure -> redacted report, no raw data
        return {
            "status": "error",
            "report": build_error_report("capture", "bridge_error", str(exc), []),
            "tier": tier.name,
        }
    return {
        "status": "captured",
        "capture_id": (cap or {}).get("capture_id"),
        "tier": tier.name,
        "place_id": place_id,
    }

"""Capability tiers for the KLL MCP.

Tiers are SERVER-ISSUED. The client may only ever *request* a level; the server
grants a scoped token and this module decides what that grant allows. Nothing
here can raise a tier — see `effective_tier`, which only ever downscopes. That is
the mechanical form of the iron rule: an agent processing an (adversarial)
capture can never escalate its own authority.

See ../docs/PERMISSIONS.md.
"""
from enum import IntEnum


class Tier(IntEnum):
    BASIC = 0      # fixed server-supplied harness, core verbs — every user
    ADVANCED = 1   # more knobs on the same fixed harness (config, not code)
    CUSTOM = 2      # user-supplied instrumentation snippet (arbitrary code, gated)
    ALL = 3         # raw executor, no restrictions (human-gated, owner/red-team)


class Denied(Exception):
    """Raised for an unknown action — deny by default."""


# Minimum tier each action requires. The advanced->custom line is the real
# boundary: everything at or below ADVANCED expands *configuration*; CUSTOM and
# ALL are the only tiers that introduce arbitrary code execution.
ACTION_MIN_TIER = {
    "capture": Tier.BASIC,
    "status": Tier.BASIC,
    "report": Tier.BASIC,
    "capture.custom_identity": Tier.ADVANCED,
    "capture.select_hooks": Tier.ADVANCED,
    "capture.preset": Tier.ADVANCED,
    "capture.custom_harness": Tier.CUSTOM,
    "raw_exec": Tier.ALL,
}


def authorize(granted: Tier, action: str) -> bool:
    """True iff a session holding `granted` may perform `action`.

    Unknown actions are denied by default (raises Denied), so a new verb that
    nobody has placed in ACTION_MIN_TIER can never be silently permitted.
    """
    need = ACTION_MIN_TIER.get(action)
    if need is None:
        raise Denied("unknown action: %r" % (action,))
    return int(granted) >= int(need)


def effective_tier(granted: Tier, requested: Tier) -> Tier:
    """The tier a session actually operates at.

    Only ever the lower of the two: a request for more than was granted is
    clamped to the grant (no self-escalation); a request for less is honoured
    (voluntary downscoping is fine).
    """
    return Tier(min(int(granted), int(requested)))

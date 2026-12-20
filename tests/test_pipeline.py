"""Capture-pipeline orchestration: prescreen (sandbox, tiers 1-2) -> escalate to
tier-3 capture only when gated -> report. Permission clamp (no self-escalation)
and redacted reporting are enforced here. The Potassium bridge is injected."""
import unittest

from kll.permissions import Tier, Denied
from kll import pipeline


class FakeBridge:
    def __init__(self, result=None, err=None):
        self.result, self.err, self.calls = result, err, []

    def capture(self, script_ref, place_id):
        self.calls.append((script_ref, place_id))
        if self.err:
            raise self.err
        return self.result or {"capture_id": "cap123", "status": "captured"}


def pre_lifted(ref):
    return {"lifted": True, "gated": False}


def pre_gated(ref):
    return {"lifted": False, "gated": True}


class DecideTests(unittest.TestCase):
    def test_sandbox_lifted_is_done(self):
        self.assertEqual(pipeline.decide({"lifted": True}), "done")

    def test_gated_goes_to_capture(self):
        self.assertEqual(pipeline.decide({"lifted": False, "gated": True}), "capture")

    def test_neither_is_inconclusive(self):
        self.assertEqual(pipeline.decide({"lifted": False, "gated": False}), "inconclusive")


class RunTests(unittest.TestCase):
    def test_lifted_in_sandbox_never_touches_bridge(self):
        b = FakeBridge()
        r = pipeline.run("s", 1, Tier.ALL, Tier.ALL, prescreen=pre_lifted, bridge=b)
        self.assertEqual(r["status"], "lifted")
        self.assertEqual(r["via"], "sandbox")
        self.assertEqual(b.calls, [])            # no box needed

    def test_gated_captures_via_bridge(self):
        b = FakeBridge(result={"capture_id": "xyz", "status": "captured"})
        r = pipeline.run("s", 42, Tier.ALL, Tier.ALL, prescreen=pre_gated, bridge=b)
        self.assertEqual(r["status"], "captured")
        self.assertEqual(r["capture_id"], "xyz")
        self.assertEqual(b.calls, [("s", 42)])

    def test_gated_without_bridge_is_blocked(self):
        r = pipeline.run("s", 1, Tier.ALL, Tier.ALL, prescreen=pre_gated, bridge=None)
        self.assertEqual(r["status"], "blocked")
        self.assertIn("autoexec", r["reason"])   # names the confirmed extension point

    def test_requested_tier_is_clamped_to_granted(self):
        # agent cannot self-escalate: granted BASIC, requests ALL -> effective BASIC
        b = FakeBridge()
        r = pipeline.run("s", 1, Tier.BASIC, Tier.ALL, prescreen=pre_gated, bridge=b)
        self.assertEqual(r["tier"], "BASIC")

    def test_bridge_error_is_redacted_report(self):
        # secret-shaped fakes (never a real key in a repo): an LSB HWID + a 32-hex token
        fake_key = "deadbeefdeadbeefdeadbeefdeadbeef"   # 32 hex -> long-hex rule scrubs it
        b = FakeBridge(err=RuntimeError("boom LSB-HWID-DEADBEEF script_key=" + fake_key))
        r = pipeline.run("s", 1, Tier.ALL, Tier.ALL, prescreen=pre_gated, bridge=b)
        self.assertEqual(r["status"], "error")
        blob = str(r["report"])
        self.assertNotIn("DEADBEEF", blob)       # HWID scrubbed at the source
        self.assertNotIn(fake_key, blob)         # 32-hex token scrubbed

    def test_unknown_action_denied_by_default(self):
        with self.assertRaises(Denied):
            pipeline.run("s", 1, Tier.BASIC, Tier.BASIC, prescreen=pre_gated,
                         bridge=FakeBridge(), action="raw_exec")


if __name__ == "__main__":
    unittest.main()

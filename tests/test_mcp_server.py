import os
import unittest

from kll import mcp_server as m


class TestPreflight(unittest.TestCase):
    def test_preflight_is_read_only_and_shaped(self):
        r = m.do_preflight()
        self.assertEqual(
            set(r.keys()), {"home", "found", "points", "safety_note"})
        self.assertIn("read-only", r["safety_note"])
        self.assertIn(r["found"], (True, False))


class TestCaptureStub(unittest.TestCase):
    def test_capture_blocked_without_bridge(self):
        r = m.do_capture("sha256:abc", 1818)
        self.assertEqual(r["status"], "blocked")
        self.assertIn("extension-point", r["reason"])
        self.assertEqual(len(r["capture_id"]), 12)

    def test_capture_never_returns_none(self):
        # The old skeleton could fall through to None on a live bridge.
        self.assertIsInstance(m.do_capture("sha256:abc", 1818), dict)

    def test_requested_tier_cannot_self_escalate(self):
        os.environ["KLL_SESSION_TIER"] = "BASIC"
        try:
            r = m.do_capture("sha256:abc", 1818, requested_tier="ALL")
            self.assertEqual(r["tier"], "BASIC")
        finally:
            os.environ.pop("KLL_SESSION_TIER", None)


class TestConsentGate(unittest.TestCase):
    """Once a real bridge exists, capture still refuses without explicit
    out-of-band account-risk consent — and still never runs an executor."""

    def setUp(self):
        self._orig = m._potassium_bridge
        m._potassium_bridge = lambda: object()  # pretend a bridge exists

    def tearDown(self):
        m._potassium_bridge = self._orig
        os.environ.pop(m.CONSENT_ENV, None)

    def test_blocked_without_consent(self):
        os.environ.pop(m.CONSENT_ENV, None)
        r = m.do_capture("sha256:abc", 1818)
        self.assertEqual(r["status"], "blocked")
        self.assertIn("consent", r["reason"].lower())

    def test_with_consent_still_fails_closed_no_engine(self):
        os.environ[m.CONSENT_ENV] = "i_accept"
        r = m.do_capture("sha256:abc", 1818)
        self.assertEqual(r["status"], "blocked")
        self.assertIn("not present in this repo", r["reason"])


class TestReport(unittest.TestCase):
    def test_report_redacts_and_shapes(self):
        r = m.do_report(
            "real_capture", "vm_not_lifted",
            stack="LSB-HWID-DEADBEEF00 boom", layer_hashes=["a"],
        )
        self.assertNotIn("DEADBEEF00", r["stack_shape"])
        self.assertEqual(r["cause_code"], "vm_not_lifted")
        self.assertNotIn("capture", r)


if __name__ == "__main__":
    unittest.main()

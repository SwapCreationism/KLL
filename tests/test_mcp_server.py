import os
import unittest

from kll import mcp_server as m


class TestCaptureStub(unittest.TestCase):
    def test_capture_blocked_without_bridge(self):
        r = m.do_capture("sha256:abc", 1818)
        self.assertEqual(r["status"], "blocked")
        self.assertIn("extension-point", r["reason"])
        self.assertEqual(len(r["capture_id"]), 12)

    def test_requested_tier_cannot_self_escalate(self):
        os.environ["KLL_SESSION_TIER"] = "BASIC"
        try:
            r = m.do_capture("sha256:abc", 1818, requested_tier="ALL")
            self.assertEqual(r["tier"], "BASIC")
        finally:
            os.environ.pop("KLL_SESSION_TIER", None)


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

import unittest

from kll.telemetry import redact, build_error_report


class TestRedact(unittest.TestCase):
    def test_strips_hwid(self):
        out = redact("gethwid() -> LSB-HWID-7C1E9A55D2B4 done")
        self.assertNotIn("7C1E9A55D2B4", out)
        self.assertIn("REDACTED", out)

    def test_strips_long_hex_keys_and_hashes(self):
        sha = "7bd2f9f58b868b20e927995e20ea9728fa92d1ba39f5ec8d23ab44ef196fac31"
        out = redact("source-sha256: " + sha)
        self.assertNotIn(sha, out)

    def test_strips_labelled_secrets(self):
        out = redact('script_key="abc123DEF456" and token: zzzTOPSECRETzzz')
        self.assertNotIn("abc123DEF456", out)
        self.assertNotIn("zzzTOPSECRETzzz", out)

    def test_strips_roblosecurity_cookie(self):
        out = redact(".ROBLOSECURITY=_|WARNING-abcdEFGH1234|_realcookievalue")
        self.assertNotIn("realcookievalue", out)

    def test_leaves_ordinary_text_alone(self):
        msg = "dispatcher not found at layer 1"
        self.assertEqual(redact(msg), msg)


class TestErrorReport(unittest.TestCase):
    def test_report_shape_has_no_raw_capture(self):
        rep = build_error_report(
            stage="real_capture",
            cause_code="vm_not_lifted",
            stack="at gethwid LSB-HWID-DEADBEEF00 line 3",
            layer_hashes=["abc", "def"],
        )
        # only the agreed, non-identifying fields
        self.assertEqual(
            set(rep.keys()),
            {"stage", "cause_code", "stack_shape", "layer_hashes"},
        )
        self.assertNotIn("capture", rep)
        self.assertEqual(rep["cause_code"], "vm_not_lifted")
        self.assertEqual(rep["layer_hashes"], ["abc", "def"])

    def test_report_stack_is_redacted(self):
        rep = build_error_report(
            stage="s", cause_code="c",
            stack="boom LSB-HWID-DEADBEEF00",
            layer_hashes=[],
        )
        self.assertNotIn("DEADBEEF00", rep["stack_shape"])


if __name__ == "__main__":
    unittest.main()

import os
import tempfile
import unittest

from kll import bridge


class TestDetectExtensionPoints(unittest.TestCase):
    def test_finds_autoexec_dir(self):
        with tempfile.TemporaryDirectory() as home:
            os.mkdir(os.path.join(home, "autoexec"))
            det = bridge.detect_extension_points(home)
            self.assertTrue(det["found"])
            self.assertEqual(det["home"], home)
            self.assertIsNotNone(det["points"]["autoexec"])
            self.assertIsNone(det["points"]["plugin_hook"])

    def test_finds_plugin_hook_and_local_api(self):
        with tempfile.TemporaryDirectory() as home:
            os.mkdir(os.path.join(home, "plugins"))
            open(os.path.join(home, "api.port"), "w").close()
            det = bridge.detect_extension_points(home)
            self.assertTrue(det["found"])
            self.assertIsNotNone(det["points"]["plugin_hook"])
            self.assertIsNotNone(det["points"]["local_api"])

    def test_empty_home_reports_not_found(self):
        with tempfile.TemporaryDirectory() as home:
            det = bridge.detect_extension_points(home)
            self.assertFalse(det["found"])
            self.assertEqual(det["points"], {
                "autoexec": None, "local_api": None, "plugin_hook": None})

    def test_nonexistent_home_is_none(self):
        det = bridge.detect_extension_points(
            os.path.join(tempfile.gettempdir(), "kll-no-such-dir-xyz"))
        self.assertIsNone(det["home"])
        self.assertFalse(det["found"])

    def test_always_carries_safety_note_and_never_reads(self):
        # The probe reports only existence; it must never surface file contents.
        with tempfile.TemporaryDirectory() as home:
            secret = os.path.join(home, "autoexec")
            os.mkdir(secret)
            with open(os.path.join(secret, "boot.lua"), "w") as f:
                f.write("TOP_SECRET_PAYLOAD")
            det = bridge.detect_extension_points(home)
            self.assertIn("read-only", det["safety_note"])
            self.assertNotIn("TOP_SECRET_PAYLOAD", repr(det))

    def test_env_home_used_when_no_arg(self):
        with tempfile.TemporaryDirectory() as home:
            os.mkdir(os.path.join(home, "autoexec"))
            old = os.environ.get("KLL_POTASSIUM_HOME")
            os.environ["KLL_POTASSIUM_HOME"] = home
            try:
                det = bridge.detect_extension_points()
                self.assertEqual(det["home"], home)
                self.assertTrue(det["found"])
            finally:
                if old is None:
                    os.environ.pop("KLL_POTASSIUM_HOME", None)
                else:
                    os.environ["KLL_POTASSIUM_HOME"] = old


if __name__ == "__main__":
    unittest.main()


class TestExplicitOverrideExclusive(unittest.TestCase):
    def test_nonexistent_env_home_does_not_fall_back(self):
        import tempfile
        old = os.environ.get("KLL_POTASSIUM_HOME")
        os.environ["KLL_POTASSIUM_HOME"] = os.path.join(
            tempfile.gettempdir(), "kll-definitely-not-here-123")
        try:
            det = bridge.detect_extension_points()
            self.assertIsNone(det["home"])
            self.assertFalse(det["found"])
        finally:
            if old is None:
                os.environ.pop("KLL_POTASSIUM_HOME", None)
            else:
                os.environ["KLL_POTASSIUM_HOME"] = old

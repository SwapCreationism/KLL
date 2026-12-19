import unittest

from kll.permissions import Tier, authorize, effective_tier, Denied


class TestTierOrdering(unittest.TestCase):
    def test_tiers_are_ordered(self):
        self.assertTrue(Tier.BASIC < Tier.ADVANCED < Tier.CUSTOM < Tier.ALL)


class TestAuthorize(unittest.TestCase):
    def test_basic_grants_core_verbs(self):
        for action in ("capture", "status", "report"):
            self.assertTrue(authorize(Tier.BASIC, action), action)

    def test_basic_denied_advanced_and_above(self):
        self.assertFalse(authorize(Tier.BASIC, "capture.custom_identity"))
        self.assertFalse(authorize(Tier.BASIC, "capture.custom_harness"))
        self.assertFalse(authorize(Tier.BASIC, "raw_exec"))

    def test_advanced_grants_config_not_code(self):
        self.assertTrue(authorize(Tier.ADVANCED, "capture.custom_identity"))
        self.assertTrue(authorize(Tier.ADVANCED, "capture.select_hooks"))
        # advanced is still below arbitrary-code tiers
        self.assertFalse(authorize(Tier.ADVANCED, "capture.custom_harness"))
        self.assertFalse(authorize(Tier.ADVANCED, "raw_exec"))

    def test_custom_grants_custom_harness_not_raw(self):
        self.assertTrue(authorize(Tier.CUSTOM, "capture.custom_harness"))
        self.assertFalse(authorize(Tier.CUSTOM, "raw_exec"))

    def test_all_grants_everything(self):
        for action in ("capture", "capture.custom_harness", "raw_exec"):
            self.assertTrue(authorize(Tier.ALL, action), action)

    def test_unknown_action_denied_by_default(self):
        with self.assertRaises(Denied):
            authorize(Tier.ALL, "please_do_anything")


class TestNoSelfEscalation(unittest.TestCase):
    """The iron rule: a client/agent can never raise its own tier.
    effective_tier only ever downscopes — requesting a higher tier than
    granted yields the granted tier, never the requested one."""

    def test_request_above_grant_is_clamped_to_grant(self):
        self.assertEqual(effective_tier(Tier.BASIC, Tier.ALL), Tier.BASIC)
        self.assertEqual(effective_tier(Tier.ADVANCED, Tier.CUSTOM), Tier.ADVANCED)

    def test_voluntary_downscope_is_allowed(self):
        self.assertEqual(effective_tier(Tier.ALL, Tier.BASIC), Tier.BASIC)

    def test_equal_is_identity(self):
        self.assertEqual(effective_tier(Tier.CUSTOM, Tier.CUSTOM), Tier.CUSTOM)


if __name__ == "__main__":
    unittest.main()

//! Server-issued capability tiers — the client can never raise its own.
//!
//! Ported from `kll/permissions.py`. `advanced -> custom` is the code-execution
//! boundary; `custom`/`all` are human-gated out-of-band and never reachable from
//! inside a run. `effective` only ever downscopes (clamp requested to granted).

use std::cmp::min;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Tier {
    Basic = 0,
    Advanced = 1,
    Custom = 2,
    All = 3,
}

impl Tier {
    pub fn name(self) -> &'static str {
        match self {
            Tier::Basic => "BASIC",
            Tier::Advanced => "ADVANCED",
            Tier::Custom => "CUSTOM",
            Tier::All => "ALL",
        }
    }
}

/// Minimum tier for an action. Unknown actions are denied by default.
fn min_tier(action: &str) -> Option<Tier> {
    Some(match action {
        "capture" | "status" | "report" => Tier::Basic,
        "capture.custom_identity" | "capture.select_hooks" | "capture.preset" => Tier::Advanced,
        "capture.custom_harness" => Tier::Custom,
        "raw_exec" => Tier::All,
        _ => return None,
    })
}

/// True iff `granted` permits `action`. Unknown action -> false (deny by default).
pub fn authorize(granted: Tier, action: &str) -> bool {
    match min_tier(action) {
        Some(need) => granted >= need,
        None => false,
    }
}

/// Clamp a requested tier to what was granted — the no-self-escalation rule.
pub fn effective(granted: Tier, requested: Tier) -> Tier {
    // Ord on the enum gives the min of the two.
    if min(granted, requested) == granted { granted } else { requested }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_can_capture_not_raw_exec() {
        assert!(authorize(Tier::Basic, "capture"));
        assert!(!authorize(Tier::Basic, "raw_exec"));
    }

    #[test]
    fn all_can_do_everything_known() {
        for a in ["capture", "capture.custom_harness", "raw_exec"] {
            assert!(authorize(Tier::All, a));
        }
    }

    #[test]
    fn unknown_action_denied() {
        assert!(!authorize(Tier::All, "definitely_not_a_verb"));
    }

    #[test]
    fn effective_never_escalates() {
        assert_eq!(effective(Tier::Basic, Tier::All), Tier::Basic); // requested ALL, granted BASIC
        assert_eq!(effective(Tier::All, Tier::Basic), Tier::Basic); // downscope allowed
        assert_eq!(effective(Tier::Advanced, Tier::Advanced), Tier::Advanced);
    }

    #[test]
    fn custom_is_the_code_boundary() {
        assert!(!authorize(Tier::Advanced, "capture.custom_harness"));
        assert!(authorize(Tier::Custom, "capture.custom_harness"));
    }
}

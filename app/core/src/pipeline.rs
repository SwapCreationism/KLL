//! The capture pipeline — the box-independent orchestration, mirroring
//! `kll/pipeline.py`. Flow: prescreen in a sandbox (tiers 1-2, free) -> if a gate
//! defeats it, escalate to a tier-3 capture on the local Potassium -> scrub at the
//! source (0-hits gate) -> upload to luaulifter -> show the server-side lift.
//! Tier is clamped to granted (no self-escalation); every failure is a secret-free
//! outcome, never a raw capture.

use crate::bridge::PotassiumBridge;
use crate::lifter::{LiftResult, Lifter};
use crate::permissions::{authorize, effective, Tier};
use crate::scrub::assert_clean;
use serde::Serialize;

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Outcome {
    /// The sandbox recovered it; no executor touched.
    LiftedInSandbox,
    /// Sandbox inconclusive; neither lifted nor clearly gated.
    Inconclusive,
    /// No local Potassium bridge available to escalate to.
    Blocked(String),
    /// Captured, scrubbed, uploaded, and the server returned this lift.
    Lifted { tier: &'static str, result: LiftResult },
    /// A secret-free error (never a raw capture / never a secret).
    Error(String),
}

pub struct Prescreen {
    pub lifted: bool,
    pub gated: bool,
}

fn decide(p: &Prescreen) -> &'static str {
    if p.lifted {
        "done"
    } else if p.gated {
        "capture"
    } else {
        "inconclusive"
    }
}

/// Run one sample. `prescreen` is the sandbox step (injected); `bridge` drives the
/// local Potassium; `lifter` talks to luaulifter. `secrets` are known literals
/// (the script_key/HWID) to scrub in addition to the pattern rules.
#[allow(clippy::too_many_arguments)]
pub fn run(
    sample_ref: &str,
    place_id: u64,
    granted: Tier,
    requested: Tier,
    prescreen: &dyn Fn(&str) -> Prescreen,
    bridge: Option<&dyn PotassiumBridge>,
    lifter: &dyn Lifter,
    secrets: &[&str],
) -> Result<Outcome, String> {
    let tier = effective(granted, requested); // clamp down; never self-escalate
    if !authorize(tier, "capture") {
        return Err(format!("capture not permitted at tier {}", tier.name()));
    }

    let pre = prescreen(sample_ref);
    match decide(&pre) {
        "done" => return Ok(Outcome::LiftedInSandbox),
        "inconclusive" => return Ok(Outcome::Inconclusive),
        _ => {}
    }

    let bridge = match bridge {
        Some(b) => b,
        None => {
            return Ok(Outcome::Blocked(
                "no local Potassium bridge (extension point: autoexec)".into(),
            ))
        }
    };

    let cap = match bridge.capture(sample_ref, place_id) {
        Ok(c) => c,
        Err(e) => return Ok(Outcome::Error(format!("capture failed: {e}"))),
    };

    // THE GATE: nothing leaves the box with a secret in it.
    if let Err(e) = assert_clean(&cap.body, secrets) {
        return Ok(Outcome::Error(e));
    }

    let lift_id = match lifter.upload(cap.place_id, &cap.body) {
        Ok(id) => id,
        Err(e) => return Ok(Outcome::Error(format!("upload failed: {e}"))),
    };
    match lifter.poll(&lift_id) {
        Ok(result) => Ok(Outcome::Lifted { tier: tier.name(), result }),
        Err(e) => Ok(Outcome::Error(format!("lift poll failed: {e}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge::Capture;
    use crate::lifter::MockLifter;

    struct FakeBridge {
        body: String,
    }
    impl PotassiumBridge for FakeBridge {
        fn capture(&self, _s: &str, place_id: u64) -> Result<Capture, String> {
            Ok(Capture { id: "c1".into(), body: self.body.clone(), place_id })
        }
    }
    struct ErrBridge;
    impl PotassiumBridge for ErrBridge {
        fn capture(&self, _s: &str, _p: u64) -> Result<Capture, String> {
            Err("kicked".into())
        }
    }

    fn lifted(_: &str) -> Prescreen { Prescreen { lifted: true, gated: false } }
    fn gated(_: &str) -> Prescreen { Prescreen { lifted: false, gated: true } }

    #[test]
    fn sandbox_lift_never_touches_bridge() {
        let out = run("s", 1, Tier::All, Tier::All, &lifted, None, &MockLifter, &[]).unwrap();
        assert_eq!(out, Outcome::LiftedInSandbox);
    }

    #[test]
    fn gated_without_bridge_is_blocked() {
        let out = run("s", 1, Tier::All, Tier::All, &gated, None, &MockLifter, &[]).unwrap();
        matches!(out, Outcome::Blocked(_));
        assert!(matches!(out, Outcome::Blocked(ref m) if m.contains("autoexec")));
    }

    #[test]
    fn gated_captures_scrubs_uploads_lifts() {
        let b = FakeBridge { body: "{\"source\":\"clean capture\"}".into() };
        let out = run("s", 7, Tier::All, Tier::All, &gated, Some(&b), &MockLifter, &[]).unwrap();
        match out {
            Outcome::Lifted { tier, result } => {
                assert_eq!(tier, "ALL");
                assert_eq!(result.status, "done");
            }
            other => panic!("expected Lifted, got {other:?}"),
        }
    }

    #[test]
    fn dirty_capture_is_blocked_before_upload() {
        // capture body still carries a secret-shaped token -> assert_clean fails -> Error, no upload
        let b = FakeBridge { body: "{\"k\":\"deadbeefdeadbeefdeadbeefdeadbeef\"}".into() };
        let out = run("s", 1, Tier::All, Tier::All, &gated, Some(&b), &MockLifter, &[]).unwrap();
        assert!(matches!(out, Outcome::Error(_)));
    }

    #[test]
    fn bridge_error_is_secret_free_outcome() {
        let out = run("s", 1, Tier::All, Tier::All, &gated, Some(&ErrBridge), &MockLifter, &[]).unwrap();
        assert!(matches!(out, Outcome::Error(ref m) if m.contains("capture failed")));
    }

    #[test]
    fn requested_tier_clamped_to_granted() {
        // granted BASIC, requested ALL -> capture still allowed (BASIC ok), tier reported BASIC
        let b = FakeBridge { body: "{\"ok\":1}".into() };
        let out = run("s", 1, Tier::Basic, Tier::All, &gated, Some(&b), &MockLifter, &[]).unwrap();
        assert!(matches!(out, Outcome::Lifted { tier, .. } if tier == "BASIC"));
    }
}

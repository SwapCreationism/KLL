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
    Blocked { message: String },
    /// Captured, scrubbed, uploaded, and the server returned this lift.
    Lifted { tier: &'static str, result: LiftResult },
    /// A secret-free error (never a raw capture / never a secret).
    Error { message: String },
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

/// Scrub a capture for upload and gate the result: a JSON capture stays JSON (`scrub`
/// works inside its strings), and nothing that still holds a secret is returned.
fn scrub_capture(body: &str, secrets: &[&str]) -> Result<String, String> {
    let (clean, _) = crate::scrub::scrub(body, secrets);
    assert_clean(&clean, secrets)?;
    // belt and braces: no caller literal may survive in the final bytes
    if secrets.iter().any(|l| !l.is_empty() && clean.contains(*l)) {
        return Err("refusing to release: a known secret is still present".into());
    }
    Ok(clean)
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
            return Ok(Outcome::Blocked {
                message: "no local Potassium bridge (extension point: autoexec)".into(),
            })
        }
    };

    let cap = match bridge.capture(sample_ref, place_id) {
        Ok(c) => c,
        Err(e) => return Ok(Outcome::Error { message: format!("capture failed: {e}") }),
    };

    // THE GATE: nothing leaves the box with a secret in it. Scrub the known
    // key/HWID literals + secret-shaped values out of the capture and upload the
    // SCRUBBED body — the lift works on the obfuscated stage, which never needs the
    // key value. Defense in depth: assert the result is clean before it leaves.
    let clean_body = match scrub_capture(&cap.body, secrets) {
        Ok(b) => b,
        Err(e) => return Ok(Outcome::Error { message: e }),
    };

    let lift_id = match lifter.upload(cap.place_id, &clean_body) {
        Ok(id) => id,
        Err(e) => return Ok(Outcome::Error { message: format!("upload failed: {e}") }),
    };
    match lifter.lift(&lift_id) {
        Ok(result) if result.status == "error" => {
            Ok(Outcome::Error { message: format!("server lift failed: {}", result.summary) })
        }
        Ok(result) => Ok(Outcome::Lifted { tier: tier.name(), result }),
        Err(e) => Ok(Outcome::Error { message: format!("lift poll failed: {e}") }),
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
        matches!(out, Outcome::Blocked { .. });
        assert!(matches!(out, Outcome::Blocked { ref message } if message.contains("autoexec")));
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

    struct RecordLifter {
        uploaded: std::cell::RefCell<String>,
    }
    impl Lifter for RecordLifter {
        fn upload(&self, _p: u64, body: &str) -> Result<String, String> {
            *self.uploaded.borrow_mut() = body.to_string();
            Ok("id".into())
        }
        fn poll(&self, _id: &str) -> Result<crate::lifter::LiftResult, String> {
            Ok(crate::lifter::LiftResult {
                status: "done".into(),
                summary: "ok".into(),
                source: Some("s".into()),
            })
        }
    }

    #[test]
    fn known_secret_is_scrubbed_from_the_upload() {
        // a capture carrying the user's key is uploaded SCRUBBED (not refused), and
        // obfuscated hex in the stage is NOT a secret — it must survive the scrub.
        let key = "deadbeefdeadbeefdeadbeefdeadbeef";
        let b = FakeBridge {
            body: format!("{{\"script_key\":\"{key}\",\"stage\":\"0a1b2c3d4e5f60718293a4b5c6d7e8f9\"}}"),
        };
        let rec = RecordLifter { uploaded: std::cell::RefCell::new(String::new()) };
        let out = run("s", 1, Tier::All, Tier::All, &gated, Some(&b), &rec, &[key]).unwrap();
        assert!(matches!(out, Outcome::Lifted { .. }), "scrubbed capture should lift, got {out:?}");
        let up = rec.uploaded.borrow();
        assert!(!up.contains(key), "the key must be scrubbed from the upload");
        assert!(up.contains("0a1b2c3d4e5f60718293a4b5c6d7e8f9"), "obfuscated hex must survive");
    }

    #[test]
    fn scrubbed_bundle_is_still_valid_json() {
        // Regression (tester 400 "capture is not JSON"): the labelled-secret rule ran over
        // the JSON-escaped bundle and ate the `\` of an escaped quote (`token = \"…`),
        // leaving a bare `"` inside a JSON string. Scrub must keep the upload parseable.
        let lua = "local token = \"abc123secret\"\nlocal auth: \"x\"\nprint(token)";
        let body = crate::bridge::bundle(5, &[("exec_capture_01.json".into(), lua.as_bytes().to_vec())]);
        let b = FakeBridge { body };
        let rec = RecordLifter { uploaded: std::cell::RefCell::new(String::new()) };
        let out = run("s", 5, Tier::All, Tier::All, &gated, Some(&b), &rec, &[]).unwrap();
        assert!(matches!(out, Outcome::Lifted { .. }), "got {out:?}");
        let up = rec.uploaded.borrow();
        let v: serde_json::Value = serde_json::from_str(&up).expect("upload must stay valid JSON");
        let inner = v["captures"][0]["body"].as_str().unwrap();
        assert!(!inner.contains("abc123secret"), "labelled secret must be scrubbed");
        assert!(inner.contains("print(token)"), "the rest of the script survives");
        assert_eq!(v["captures"][0]["name"], "exec_capture_01.json");
        assert_eq!(v["place_id"], 5);
    }

    #[test]
    fn bridge_error_is_secret_free_outcome() {
        let out = run("s", 1, Tier::All, Tier::All, &gated, Some(&ErrBridge), &MockLifter, &[]).unwrap();
        assert!(matches!(out, Outcome::Error { ref message } if message.contains("capture failed")));
    }

    struct ErrLifter;
    impl Lifter for ErrLifter {
        fn upload(&self, _p: u64, _b: &str) -> Result<String, String> {
            Ok("id".into())
        }
        fn poll(&self, _id: &str) -> Result<crate::lifter::LiftResult, String> {
            Ok(crate::lifter::LiftResult {
                status: "error".into(),
                summary: "this build is not supported yet".into(),
                source: None,
            })
        }
    }

    #[test]
    fn server_side_lift_error_is_error_outcome() {
        let b = FakeBridge { body: "{\"source\":\"clean\"}".into() };
        let out = run("s", 1, Tier::All, Tier::All, &gated, Some(&b), &ErrLifter, &[]).unwrap();
        assert!(matches!(out, Outcome::Error { ref message } if message.contains("server lift failed")));
    }

    #[test]
    fn requested_tier_clamped_to_granted() {
        // granted BASIC, requested ALL -> capture still allowed (BASIC ok), tier reported BASIC
        let b = FakeBridge { body: "{\"ok\":1}".into() };
        let out = run("s", 1, Tier::Basic, Tier::All, &gated, Some(&b), &MockLifter, &[]).unwrap();
        assert!(matches!(out, Outcome::Lifted { tier, .. } if tier == "BASIC"));
    }

    #[test]
    fn a_harness_file_is_uploaded_whole_and_without_its_secret() {
        // the harness writes JSON files, the bridge puts them in a JSON bundle: a script is two
        // levels down, and the server reads both
        let lua = "local token = \"abc123secret\"\nif token == nil then return end\nprint(token)";
        let file = serde_json::json!({ "source": lua, "url": "https://x/v?k=AB%2BCD", "status": 200, "index": 1 }).to_string();
        let b = FakeBridge { body: crate::bridge::bundle(5, &[("exec_capture_01.json".into(), file.into_bytes())]) };
        let rec = RecordLifter { uploaded: std::cell::RefCell::new(String::new()) };
        run("s", 5, Tier::All, Tier::All, &gated, Some(&b), &rec, &["AB+CD"]).unwrap();
        let up = rec.uploaded.borrow();
        assert!(!up.contains("abc123secret") && !up.contains("AB%2BCD"), "{up}");
        let outer: serde_json::Value = serde_json::from_str(&up).unwrap();
        let inner: serde_json::Value = serde_json::from_str(outer["captures"][0]["body"].as_str().unwrap()).expect("the file stays JSON");
        assert_eq!(inner["source"], lua.replace("abc123secret", "<redacted>"));
    }
}

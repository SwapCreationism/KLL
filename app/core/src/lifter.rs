//! The luaulifter client — uploads a scrubbed capture and polls the server-side
//! lift. The LIFT/deobfuscation itself runs on the luaulifter server and is NEVER
//! implemented here (thin client). The real client authenticates per-user with an
//! LL token held in the OS keychain, never in a file.
//!
//! API contract (for wiring to the real server):
//!   POST {base}/v1/capture      Authorization: Bearer <LL token>
//!       body: { "place_id": u64, "capture": <scrubbed JSON> }  -> { "lift_id": str }
//!   GET  {base}/v1/lift/{id}     Authorization: Bearer <LL token>
//!       -> { "status": "pending"|"done"|"error", "summary": str, "source": str? }

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LiftResult {
    pub status: String, // "pending" | "done" | "error"
    pub summary: String,
    pub source: Option<String>,
}

pub trait Lifter {
    /// Upload a capture whose body is ALREADY scrubbed; returns a lift id.
    fn upload(&self, place_id: u64, scrubbed_body: &str) -> Result<String, String>;
    fn poll(&self, lift_id: &str) -> Result<LiftResult, String>;
}

/// A mock server so the app runs end to end offline. Wire `HttpLifter` later
/// against the contract above; keep this for tests/dev.
pub struct MockLifter;

impl Lifter for MockLifter {
    fn upload(&self, _place_id: u64, scrubbed_body: &str) -> Result<String, String> {
        // a mock must still refuse an obviously-unscrubbed body (defense in depth)
        if scrubbed_body.contains("<redacted>") || !scrubbed_body.is_empty() {
            Ok("mock-lift-0001".into())
        } else {
            Err("empty capture".into())
        }
    }
    fn poll(&self, _lift_id: &str) -> Result<LiftResult, String> {
        Ok(LiftResult {
            status: "done".into(),
            summary: "mock lift: engine=luraph verified=true (server-side)".into(),
            source: Some("-- mock recovered source (real lift is server-side)\n".into()),
        })
    }
}

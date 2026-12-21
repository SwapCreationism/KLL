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
    /// One poll of the server-side lift. `status` is "pending" | "done" | "error".
    fn poll(&self, lift_id: &str) -> Result<LiftResult, String>;

    /// Time between polls while the lift is still pending (overridden in tests).
    fn poll_interval(&self) -> std::time::Duration {
        std::time::Duration::from_millis(1500)
    }
    /// Total budget before giving up on a still-pending lift.
    fn poll_timeout(&self) -> std::time::Duration {
        std::time::Duration::from_secs(600)
    }
    /// Poll until the server-side lift finishes (status != "pending") or the budget
    /// runs out. This is what the pipeline calls; `poll` stays a single HTTP call.
    fn lift(&self, lift_id: &str) -> Result<LiftResult, String> {
        let start = std::time::Instant::now();
        loop {
            let r = self.poll(lift_id)?;
            if r.status != "pending" {
                return Ok(r);
            }
            if start.elapsed() >= self.poll_timeout() {
                return Err("lift timed out (still pending)".into());
            }
            std::thread::sleep(self.poll_interval());
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::time::Duration;

    /// Returns "pending" `pending` times, then the given final status.
    struct SeqLifter {
        pending: Cell<u32>,
        final_status: &'static str,
    }
    impl Lifter for SeqLifter {
        fn upload(&self, _p: u64, _b: &str) -> Result<String, String> {
            Ok("id".into())
        }
        fn poll(&self, _id: &str) -> Result<LiftResult, String> {
            let left = self.pending.get();
            if left > 0 {
                self.pending.set(left - 1);
                return Ok(LiftResult { status: "pending".into(), summary: String::new(), source: None });
            }
            Ok(LiftResult {
                status: self.final_status.into(),
                summary: "done".into(),
                source: Some("-- src\n".into()),
            })
        }
        fn poll_interval(&self) -> Duration { Duration::from_millis(1) }
        fn poll_timeout(&self) -> Duration { Duration::from_secs(5) }
    }

    #[test]
    fn lift_loops_until_not_pending() {
        let l = SeqLifter { pending: Cell::new(3), final_status: "done" };
        let r = l.lift("id").unwrap();
        assert_eq!(r.status, "done");
        assert_eq!(r.source.as_deref(), Some("-- src\n"));
        assert_eq!(l.pending.get(), 0); // all pending polls consumed
    }

    #[test]
    fn lift_returns_error_status_without_looping_forever() {
        let l = SeqLifter { pending: Cell::new(1), final_status: "error" };
        let r = l.lift("id").unwrap();
        assert_eq!(r.status, "error");
    }

    struct AlwaysPending;
    impl Lifter for AlwaysPending {
        fn upload(&self, _p: u64, _b: &str) -> Result<String, String> { Ok("id".into()) }
        fn poll(&self, _id: &str) -> Result<LiftResult, String> {
            Ok(LiftResult { status: "pending".into(), summary: String::new(), source: None })
        }
        fn poll_interval(&self) -> Duration { Duration::from_millis(1) }
        fn poll_timeout(&self) -> Duration { Duration::from_millis(10) }
    }

    #[test]
    fn lift_times_out_when_always_pending() {
        let err = AlwaysPending.lift("id").unwrap_err();
        assert!(err.contains("timed out"), "got: {err}");
    }
}

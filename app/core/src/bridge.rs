//! The local-Potassium bridge: drive the user's OWN Potassium on this box to run
//! the server-supplied capture harness over a target and return the (unscrubbed,
//! on-box) capture. The concrete driver writes the harness into Potassium's
//! workspace and runs it through the executor (extension point: the `autoexec`
//! folder, first-attach-only, so the execute path is used). The harness itself is
//! server-supplied and NOT stored here — the client ships no capture engine.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Capture {
    pub id: String,
    /// Raw capture payload as produced on the box (JSON). MUST be scrubbed before
    /// it leaves the box — the pipeline enforces this.
    pub body: String,
    pub place_id: u64,
}

pub trait PotassiumBridge {
    /// Run the server-supplied harness over `script_ref` on the local Potassium.
    /// Errors (no executor, kick, timeout) come back as a message — never a secret.
    fn capture(&self, script_ref: &str, place_id: u64) -> Result<Capture, String>;
}

/// The real local driver — not wired in this crate (the harness is server-supplied
/// and the install path is discovered at runtime). Returns a clear, secret-free
/// error so the pipeline reports "blocked", not a crash.
pub struct LocalPotassium;

impl PotassiumBridge for LocalPotassium {
    fn capture(&self, _script_ref: &str, _place_id: u64) -> Result<Capture, String> {
        Err("local Potassium driver not wired (extension point: autoexec; harness is server-supplied)".into())
    }
}

//! KLL desktop core — shared by the GUI, the `--headless` mode, and the CLI.
//!
//! Guardrails live here, not in the UI:
//! * `scrub` — secrets never leave the box (0-hits gate before any upload).
//! * `permissions` — server-issued tiers; the client can never self-escalate.
//! * `pipeline` — prescreen -> escalate-to-capture-only-if-gated -> report.
//! The deobfuscation/LIFT itself is server-side (`lifter::Lifter`) and is NOT
//! implemented in this crate: KLL is a thin client.
pub mod scrub;
pub mod permissions;
pub mod bridge;
pub mod lifter;
pub mod pipeline;
pub mod prereqs;
pub mod proc;

pub mod net;
pub mod update;

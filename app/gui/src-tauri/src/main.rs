//! KLL GUI (Tauri v2) — a thin window over kll-core. It exposes ONE command,
//! `capture`, which runs the core pipeline and returns its serialized Outcome.
//! No lift/deob logic here (server-side); no capture engine here (server-supplied
//! harness). Dev build uses the LocalPotassium bridge (reports "blocked" until the
//! real driver is wired) and the MockLifter; production reads the LL token from the
//! OS keychain and swaps in the real HttpLifter.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use kll_core::bridge::LocalPotassium;
use kll_core::lifter::MockLifter;
use kll_core::permissions::Tier;
use kll_core::pipeline::{run, Prescreen};

#[tauri::command]
fn capture(target: String, place: Option<u64>) -> Result<serde_json::Value, String> {
    // A real run gets tier from the LL session and the prescreen from a local
    // sandbox; here we stub a gated prescreen so the flow is exercised end to end.
    let prescreen = |_s: &str| Prescreen { lifted: false, gated: true };
    let bridge = LocalPotassium;
    let lifter = MockLifter;
    let outcome = run(
        &target,
        place.unwrap_or(0),
        Tier::Basic,
        Tier::Basic,
        &prescreen,
        Some(&bridge),
        &lifter,
        &[],
    )
    .map_err(|e| e.to_string())?;
    serde_json::to_value(outcome).map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![capture])
        .run(tauri::generate_context!())
        .expect("error while running KLL");
}

//! KLL GUI (Tauri v2) — a thin window over kll-core. It exposes ONE command,
//! `capture`, which runs the core pipeline and returns its serialized Outcome.
//! No lift/deob logic here (server-side); no capture engine here (server-supplied
//! harness). Dev build uses the LocalPotassium bridge (reports "blocked" until the
//! real driver is wired) and the MockLifter; production reads the LL token from the
//! OS keychain and swaps in the real HttpLifter.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use kll_core::bridge::{discover, default_data_dirs, LocalPotassium, PotassiumBridge};
use kll_core::lifter::MockLifter;
use kll_core::permissions::Tier;
use kll_core::pipeline::{run, Prescreen};

#[tauri::command]
fn capture(target: String, place: Option<u64>) -> Result<serde_json::Value, String> {
    // A real run gets tier from the LL session and the prescreen from a local
    // sandbox; here we stub a gated prescreen so the flow is exercised end to end.
    let prescreen = |_s: &str| Prescreen { lifted: false, gated: true };
    let lifter = MockLifter;
    let harness = std::env::var("KLL_HARNESS").unwrap_or_default();
    let bridge: Option<LocalPotassium> = match discover(&default_data_dirs()) {
        Some(inst) if !harness.trim().is_empty() => Some(LocalPotassium::new(inst, harness)),
        _ => None,
    };
    let bridge_ref = bridge.as_ref().map(|b| b as &dyn PotassiumBridge);
    let outcome = run(
        &target,
        place.unwrap_or(0),
        Tier::Basic,
        Tier::Basic,
        &prescreen,
        bridge_ref,
        &lifter,
        &[],
    )
    .map_err(|e| e.to_string())?;
    serde_json::to_value(outcome).map_err(|e| e.to_string())
}

#[tauri::command]
fn check_prereqs() -> serde_json::Value {
    let r = kll_core::prereqs::check();
    let fishstrap = matches!(r.fishstrap, kll_core::prereqs::Presence::Found(_));
    let potassium = match &r.potassium {
        Some(p) if p.confident() => serde_json::json!({ "found": true, "score": p.score }),
        Some(p) => serde_json::json!({ "found": false, "weak": true, "score": p.score }),
        None => serde_json::json!({ "found": false }),
    };
    let actions: Vec<String> = r.actions.iter().map(|a| format!("{a:?}")).collect();
    serde_json::json!({ "fishstrap": fishstrap, "potassium": potassium, "actions": actions })
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![capture, check_prereqs])
        .run(tauri::generate_context!())
        .expect("error while running KLL");
}

//! KLL GUI (Tauri v2) — a thin window over kll-core. Commands: `check_prereqs`,
//! `capture`, `install_fishstrap`. No lift/deob logic here (server-side); no capture
//! engine (server-supplied harness). Real luaulifter client when KLL_LL_BASE is set
//! (token from the OS keychain), else the dev mock.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use kll_core::bridge::{default_data_dirs, discover, LocalPotassium, PotassiumBridge};
use kll_core::lifter::{Lifter, MockLifter};
use kll_core::net::{load_ll_token, GithubFishstrapInstaller, LuaulifterClient};
use kll_core::permissions::Tier;
use kll_core::pipeline::{run, Prescreen};
use kll_core::prereqs::{check, FishstrapInstaller, Presence};

#[tauri::command]
fn capture(target: String, place: Option<u64>) -> Result<serde_json::Value, String> {
    let prescreen = |_s: &str| Prescreen { lifted: false, gated: true };
    let (lifter, harness): (Box<dyn Lifter>, String) = match std::env::var("KLL_LL_BASE").ok() {
        Some(base) if !base.is_empty() => {
            let token = load_ll_token("ll_token").unwrap_or_default();
            let client = LuaulifterClient { base, token };
            let harness = client.fetch_harness("potassium").unwrap_or_default();
            (Box::new(client), harness)
        }
        _ => (Box::new(MockLifter), std::env::var("KLL_HARNESS").unwrap_or_default()),
    };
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
        lifter.as_ref(),
        &[],
    )
    .map_err(|e| e.to_string())?;
    serde_json::to_value(outcome).map_err(|e| e.to_string())
}

/// A bundled, proven example lift — lets the user see the full flow offline
/// (no live target, no Potassium capture, no server). Clearly labeled as a demo.
#[tauri::command]
fn run_example() -> serde_json::Value {
    serde_json::json!({
        "status": "lifted",
        "tier": "Basic",
        "result": {
            "summary": "Bundled example — a proven lift (demo, offline; not a live capture or server call)",
            "source": include_str!("example_lift.luau"),
        }
    })
}

#[tauri::command]
fn check_prereqs() -> serde_json::Value {
    let r = check();
    let fishstrap = matches!(r.fishstrap, Presence::Found(_));
    let potassium = match &r.potassium {
        Some(p) if p.confident() => serde_json::json!({ "found": true, "score": p.score }),
        Some(p) => serde_json::json!({ "found": false, "weak": true, "score": p.score }),
        None => serde_json::json!({ "found": false }),
    };
    let actions: Vec<String> = r.actions.iter().map(|a| format!("{a:?}")).collect();
    serde_json::json!({ "fishstrap": fishstrap, "potassium": potassium, "actions": actions })
}

/// Download + run the official Fishstrap installer (the UI button is the user's
/// consent). Repo via KLL_FISHSTRAP_REPO. Potassium has no equivalent — never
/// downloaded or distributed by this app.
#[tauri::command]
fn install_fishstrap() -> Result<String, String> {
    let repo = std::env::var("KLL_FISHSTRAP_REPO")
        .map_err(|_| "set KLL_FISHSTRAP_REPO=owner/repo (official Fishstrap releases)".to_string())?;
    GithubFishstrapInstaller::new(repo)
        .install()
        .map(|p| p.display().to_string())
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![capture, check_prereqs, install_fishstrap, run_example])
        .run(tauri::generate_context!())
        .expect("error while running KLL");
}

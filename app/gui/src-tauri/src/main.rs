//! KLL GUI (Tauri v2) — a thin window over kll-core. Commands: `check_prereqs`,
//! `capture`, `install_fishstrap`. No lift/deob logic here (server-side); no capture
//! engine (server-supplied harness). Real luaulifter client when KLL_LL_BASE is set
//! (token from the OS keychain), else the dev mock.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use kll_core::bridge::{default_data_dirs, discover, discover_lenient, LocalPotassium, PotassiumBridge, Runs};
use kll_core::lifter::{Lifter, MockLifter};
use kll_core::net::{load_ll_token, GithubFishstrapInstaller, LuaulifterClient};
use kll_core::permissions::Tier;
use kll_core::pipeline::{run, Outcome, Prescreen};
use kll_core::proc;
use kll_core::prereqs::{check, FishstrapInstaller, Presence};

mod store;

static RUNS: std::sync::Mutex<Option<Runs>> = std::sync::Mutex::new(None);

#[tauri::command]
async fn capture(
    target: String,
    place: Option<u64>,
    key: Option<String>,
    hwid: Option<String>,
    retry: Option<bool>,
) -> Result<serde_json::Value, String> {
    // The pipeline blocks (fetch harness, poll Potassium up to 90 s, upload, poll
    // the lift). Run it OFF the UI thread, or Tauri runs a sync command on the main
    // thread and the window goes "not responding" for the whole wait.
    tauri::async_runtime::spawn_blocking(move || capture_blocking(target, place, key, hwid, retry.unwrap_or(false)))
        .await
        .map_err(|e| format!("capture task failed: {e}"))?
}

/// The luaulifter API token from a local config file (%LOCALAPPDATA%\kll\ll_token.txt
/// on Windows, ~/.config/kll/ll_token.txt elsewhere). Fallback when the keychain
/// and env var aren't reachable.
fn read_token_file() -> Option<String> {
    // Same file Settings writes (%LOCALAPPDATA%\kll\ll_token.txt) — one source of truth.
    store::load_token()
}

fn capture_blocking(
    target: String,
    place: Option<u64>,
    key: Option<String>,
    hwid: Option<String>,
    retry: bool,
) -> Result<serde_json::Value, String> {
    let prescreen = |_s: &str| Prescreen { lifted: false, gated: true };
    // Real luaulifter client by default (base = luaulifter.com unless KLL_LL_BASE
    // overrides; token from the OS keychain; harness fetched from the server).
    // KLL_USE_MOCK=1 forces the offline dev mock.
    let use_mock = std::env::var("KLL_USE_MOCK").ok().as_deref() == Some("1");
    let (lifter, harness_raw): (Box<dyn Lifter>, String) = if use_mock {
        (Box::new(MockLifter), std::env::var("KLL_HARNESS").unwrap_or_default())
    } else {
        let base = std::env::var("KLL_LL_BASE")
            .ok()
            .filter(|s| !s.is_empty())
            .or_else(store::effective_endpoint) // Settings override, else the default
            .unwrap_or_else(|| "https://luaulifter.com".to_string());
        // token (KLL's own luaulifter API credential, NOT the Roblox key): OS
        // keychain first, then KLL_LL_TOKEN env, then a local config file — the
        // keychain can't be written over SSH and env vars don't always propagate to
        // a GUI launched from Explorer, so the file is the reliable fallback.
        let token = load_ll_token("ll_token")
            .ok()
            .or_else(|| std::env::var("KLL_LL_TOKEN").ok().filter(|s| !s.is_empty()))
            .or_else(read_token_file)
            .unwrap_or_default();
        let client = LuaulifterClient { base, token };
        let harness = client.fetch_harness("potassium").unwrap_or_default();
        (Box::new(client), harness)
    };
    // bake the loader URL into the harness so it runs the loader itself (not a secret)
    let harness = harness_raw.replace("__KLL_LOADER_URL__", &target);
    let key = key.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let hwid = hwid.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());

    // The harness runs the loader itself (URL baked above). KLL writes it to
    // Potassium's workspace; the user pastes ONE line (shown in the UI, already on
    // the clipboard) into Potassium's execute box to run it. Potassium autoexec is
    // unreliable on this build, so a single paste is the trigger. The key rides in
    // that paste (sets getgenv().script_key in memory), never a file.
    // Split the two "no bridge" causes into actionable messages (beta saw one
    // opaque "no local Potassium bridge" and couldn't tell which it was):
    //   (1) no harness  -> token missing/invalid or server unreachable
    //   (2) no Potassium -> install not found (now LENIENT: a fresh Potassium whose
    //       `workspace` folder doesn't exist yet is accepted; arm() creates it).
    if harness.trim().is_empty() {
        let o = Outcome::Blocked {
            message: "Couldn't get the capture harness from luaulifter — your account token is missing or invalid (set it in Settings), or the server is unreachable. Fix that, then Retry.".into(),
        };
        return serde_json::to_value(o).map_err(|e| e.to_string());
    }
    let mut bridge = match discover_lenient(&default_data_dirs()) {
        Some(inst) => LocalPotassium::new(inst, harness.clone()),
        None => {
            let o = Outcome::Blocked {
                message: "Potassium not found. Open Potassium at least once (so %LOCALAPPDATA%\\Potassium exists), then press Retry.".into(),
            };
            return serde_json::to_value(o).map_err(|e| e.to_string());
        }
    };
    // Arm up front: drop kll_capture.luau into Potassium's workspace NOW (creating
    // the workspace folder if a fresh install lacks it), before the gate below, so
    // the paste line the UI already shows always has a file to read. A new run also clears
    // the workspace here, so a capture pasted from now on is still there for Retry.
    bridge.run = RUNS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(Runs::default)
        .start(&target, retry);
    if let Err(e) = bridge.prepare() {
        let o = Outcome::Error { message: format!("could not arm capture: {e}") };
        return serde_json::to_value(o).map_err(|e| e.to_string());
    }
    // Advisory gate, AFTER arming: nothing to capture until the game is open, but the
    // harness is already in place, so the user can paste the instant they attach.
    if !proc::roblox_running() {
        let o = Outcome::Blocked {
            message: "The capture line is ready and copied. Open the game (via Fishstrap), attach Potassium, paste the line into its execute box, then press Retry.".into(),
        };
        return serde_json::to_value(o).map_err(|e| e.to_string());
    }
    let bridge_ref: Option<&dyn PotassiumBridge> = Some(&bridge);
    // key/HWID scrubbed from the capture before upload — held in memory only.
    let secrets_owned: Vec<String> = [key, hwid].into_iter().flatten().collect();
    let secrets: Vec<&str> = secrets_owned.iter().map(String::as_str).collect();
    let outcome = run(
        &target,
        place.unwrap_or(0),
        Tier::Basic,
        Tier::Basic,
        &prescreen,
        bridge_ref,
        lifter.as_ref(),
        &secrets,
    )
    .map_err(|e| e.to_string())?;
    let value = serde_json::to_value(outcome).map_err(|e| e.to_string())?;
    // History row — the loader URL only (the key/HWID were scrubbed and are never
    // stored). The example demo and the early "Roblox not running" gate aren't runs.
    store::record(&format!("Loader · {target}"), &value);
    Ok(value)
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
    let pot_running = proc::potassium_running();
    let potassium = match &r.potassium {
        Some(p) if p.confident() => serde_json::json!({ "found": true, "score": p.score, "running": pot_running }),
        Some(p) => serde_json::json!({ "found": false, "weak": true, "score": p.score, "running": pot_running }),
        None => serde_json::json!({ "found": false, "running": pot_running }),
    };
    let actions: Vec<String> = r.actions.iter().map(|a| format!("{a:?}")).collect();
    serde_json::json!({
        "fishstrap": fishstrap,
        "fishstrap_running": proc::fishstrap_running(),
        "roblox_running": proc::roblox_running(),
        "potassium": potassium,
        "actions": actions
    })
}

/// Download + run the official Fishstrap installer (the UI button is the user's
/// consent). Repo via KLL_FISHSTRAP_REPO. Potassium has no equivalent — never
/// downloaded or distributed by this app.
#[tauri::command]
async fn install_fishstrap() -> Result<String, String> {
    // downloads + runs an installer — off the UI thread too
    tauri::async_runtime::spawn_blocking(install_fishstrap_blocking)
        .await
        .map_err(|e| format!("install task failed: {e}"))?
}

fn install_fishstrap_blocking() -> Result<String, String> {
    let repo = std::env::var("KLL_FISHSTRAP_REPO")
        .map_err(|_| "set KLL_FISHSTRAP_REPO=owner/repo (official Fishstrap releases)".to_string())?;
    GithubFishstrapInstaller::new(repo)
        .install()
        .map(|p| p.display().to_string())
}

/// Launch Roblox into a game. With a place id it joins that game directly
/// (Fishstrap handles the roblox:// link); otherwise it opens Fishstrap to pick one.
#[tauri::command]
fn launch_roblox(place: Option<u64>) -> Result<String, String> {
    if let Some(p) = place.filter(|&p| p > 0) {
        let url = format!("roblox://experiences/start?placeId={p}");
        // explorer opens the protocol via its handler (Fishstrap), no console window
        std::process::Command::new("explorer")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("could not open Roblox: {e}"))?;
        Ok(format!("joining place {p} — Roblox is launching"))
    } else if let Presence::Found(exe) = check().fishstrap {
        std::process::Command::new(&exe)
            .spawn()
            .map_err(|e| format!("could not launch Fishstrap: {e}"))?;
        Ok("Fishstrap launched — join your game".into())
    } else {
        Err("Fishstrap not found. Install it, or open Roblox yourself.".into())
    }
}

/// Launch the user's own Potassium executor (the discovered exe).
#[tauri::command]
fn launch_potassium() -> Result<String, String> {
    match discover(&default_data_dirs()).and_then(|i| i.exe) {
        Some(exe) => {
            std::process::Command::new(&exe)
                .spawn()
                .map_err(|e| format!("could not launch Potassium: {e}"))?;
            Ok("Potassium launched — let it attach to Roblox".into())
        }
        None => Err("Potassium.exe not found. Open it yourself, then Retry.".into()),
    }
}

// =============================================================================
// Release features: settings, connection test, first-run flag, history, export,
// version/update. Window controls (win_*) are handled in the frontend via the
// Tauri JS window API, so there are no Rust commands for them.
// =============================================================================

/// Public settings for the UI — the token is never returned in full, only whether
/// one is set and its last four characters.
fn public_settings() -> serde_json::Value {
    let c = store::load_config();
    let tok = store::load_token();
    let masked = tok.as_ref().map(|t| {
        let tail: String = t.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
        format!("••••{tail}")
    });
    serde_json::json!({
        "endpoint": c.endpoint,
        "endpoint_default": "https://luaulifter.com",
        "token_set": tok.is_some(),
        "token_masked": masked,
        "keep_on_top": c.keep_on_top,
        "reduce_motion": c.reduce_motion,
    })
}

#[tauri::command]
fn get_settings() -> serde_json::Value {
    public_settings()
}

#[derive(serde::Deserialize)]
struct SettingsIn {
    #[serde(default)]
    endpoint: String,
    #[serde(default)]
    keep_on_top: bool,
    #[serde(default)]
    reduce_motion: bool,
    /// Omitted = keep the saved token; "" = clear it (reset); non-empty = replace.
    #[serde(default)]
    token: Option<String>,
}

#[tauri::command]
fn save_settings(settings: SettingsIn) -> Result<serde_json::Value, String> {
    store::save_config(&store::Config {
        endpoint: settings.endpoint.trim().to_string(),
        keep_on_top: settings.keep_on_top,
        reduce_motion: settings.reduce_motion,
    })?;
    if let Some(t) = settings.token {
        store::save_token(Some(&t))?; // "" clears, non-empty saves
    }
    Ok(public_settings())
}

#[tauri::command]
async fn test_connection(endpoint: Option<String>, token: Option<String>) -> serde_json::Value {
    tauri::async_runtime::spawn_blocking(move || test_connection_blocking(endpoint, token))
        .await
        .unwrap_or_else(|e| serde_json::json!({ "ok": false, "message": format!("test failed: {e}") }))
}

fn test_connection_blocking(endpoint: Option<String>, token: Option<String>) -> serde_json::Value {
    let base = endpoint
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(store::effective_endpoint)
        .unwrap_or_else(|| "https://luaulifter.com".to_string());
    let token = token
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(store::load_token)
        .unwrap_or_default();
    let client = LuaulifterClient { base, token };
    let t0 = std::time::Instant::now();
    match client.fetch_harness("potassium") {
        Ok(h) if !h.trim().is_empty() => serde_json::json!({
            "ok": true, "message": "Connected", "latency_ms": t0.elapsed().as_millis() as u64
        }),
        Ok(_) => serde_json::json!({ "ok": false, "message": "Reached the server but it returned no harness" }),
        Err(e) => serde_json::json!({ "ok": false, "message": e }),
    }
}

fn onboarded_path() -> Option<std::path::PathBuf> {
    store::kll_dir().map(|d| d.join("onboarded"))
}

#[tauri::command]
fn get_onboarded() -> bool {
    onboarded_path().map(|p| p.exists()).unwrap_or(false)
}

#[tauri::command]
fn set_onboarded(value: bool) -> Result<(), String> {
    let p = onboarded_path().ok_or("no config dir")?;
    if value {
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        std::fs::write(p, "1").map_err(|e| e.to_string())?;
    } else {
        let _ = std::fs::remove_file(p);
    }
    Ok(())
}

#[tauri::command]
fn list_history() -> Vec<serde_json::Value> {
    store::list()
}

#[tauri::command]
fn get_history_item(id: String) -> Option<serde_json::Value> {
    store::get(&id)
}

#[tauri::command]
fn clear_history() -> Result<(), String> {
    store::clear()
}

/// Write the current output to the user's Downloads folder and return the path.
#[tauri::command]
fn save_output(text: String, suggested_name: Option<String>) -> Result<String, String> {
    if text.is_empty() {
        return Err("nothing to save".into());
    }
    let raw = suggested_name.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "kll-result.txt".into());
    let name = std::path::Path::new(&raw)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("kll-result.txt")
        .to_string();
    let home = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    let dir = std::env::var(home)
        .ok()
        .map(|h| std::path::PathBuf::from(h).join("Downloads"))
        .ok_or("no Downloads directory")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(name);
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

#[tauri::command]
fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// The repo whose GitHub releases are the source of truth for updates. The check
/// is VERSION-based, so every shipped build must bump the version + cut a tag.
const KLL_REPO: &str = "SwapCreationism/KLL";

#[tauri::command]
fn check_update() -> serde_json::Value {
    let current = env!("CARGO_PKG_VERSION");
    match kll_core::update::fetch_latest(KLL_REPO) {
        Ok(rel) => serde_json::json!({
            "available": kll_core::update::is_newer(current, &rel.version),
            "current": current,
            "version": rel.version,
            "url": rel.download_url,
            "sha256": rel.sha256,
            "notes": rel.notes.map(|n| vec![n]).unwrap_or_default(),
        }),
        // Never block startup on a failed check — just report "up to date".
        Err(e) => serde_json::json!({ "available": false, "current": current, "error": e }),
    }
}

/// Download the newest build, verify its SHA-256, replace THIS exe, and relaunch.
/// On success the process exits (relaunched), so the promise never resolves — the
/// UI shows "updating…" and the app restarts. Errors (download/verify/swap) return
/// so the UI can show them and keep running the current build.
#[tauri::command]
async fn install_update(url: String, sha256: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || install_update_blocking(url, sha256))
        .await
        .map_err(|e| format!("update task failed: {e}"))?
}

fn install_update_blocking(url: String, sha256: String) -> Result<(), String> {
    let cur = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    let dir = cur
        .parent()
        .ok_or_else(|| "cannot find the app directory".to_string())?;
    // Verify BEFORE we touch anything on disk — bytes that fail the hash are dropped.
    let bytes = kll_core::update::download_verified(&url, &sha256)?;
    let tmp = dir.join("KLL.new.exe");
    std::fs::write(&tmp, &bytes).map_err(|e| format!("could not write the new build: {e}"))?;
    // Windows allows renaming a RUNNING exe (not overwriting it): move self aside,
    // move the verified build into place. Rollback if the second step fails.
    let old = dir.join(format!("KLL.old-{}.exe", env!("CARGO_PKG_VERSION")));
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&cur, &old).map_err(|e| format!("could not set the old build aside: {e}"))?;
    if let Err(e) = std::fs::rename(&tmp, &cur) {
        let _ = std::fs::rename(&old, &cur); // put the running exe back
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("could not install the new build: {e}"));
    }
    // relaunch the freshly-installed exe, then exit this (old) process
    let _ = std::process::Command::new(&cur).spawn();
    std::process::exit(0);
}

/// On startup, delete any `KLL.old-*.exe` a previous self-update left behind.
fn cleanup_old_builds() {
    let Ok(cur) = std::env::current_exe() else { return };
    let Some(dir) = cur.parent() else { return };
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.starts_with("KLL.old-") && n.ends_with(".exe") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

fn main() {
    cleanup_old_builds();
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            capture,
            check_prereqs,
            install_fishstrap,
            run_example,
            launch_roblox,
            launch_potassium,
            get_settings,
            save_settings,
            test_connection,
            get_onboarded,
            set_onboarded,
            list_history,
            get_history_item,
            clear_history,
            save_output,
            app_version,
            check_update,
            install_update
        ])
        .run(tauri::generate_context!())
        .expect("error while running KLL");
}

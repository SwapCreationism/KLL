//! Local KLL state: settings (luaulifter endpoint + API token + UI flags) and run
//! history. Lives in %LOCALAPPDATA%\kll (Windows) / ~/.config/kll (else).
//!
//! SECURITY: the luaulifter API token MAY live here — it is KLL's OWN credential,
//! not the target's. The Roblox `script_key` / HWID are NEVER written here: they
//! are held in memory for one capture and scrubbed out before the result is stored.
//! The token is kept in `ll_token.txt` (the same file the capture path reads), so
//! Settings and capture share one source of truth.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub fn kll_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var("LOCALAPPDATA").ok().map(PathBuf::from)
    } else {
        std::env::var("HOME").ok().map(|h| PathBuf::from(h).join(".config"))
    }?;
    Some(base.join("kll"))
}

fn ensure_dir() -> Result<PathBuf, String> {
    let d = kll_dir().ok_or("no local config directory")?;
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    Ok(d)
}

// ---- settings ----------------------------------------------------------------

/// Endpoint + UI flags only — the token lives in its own file (see module docs).
#[derive(Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub endpoint: String,
    #[serde(default)]
    pub keep_on_top: bool,
    #[serde(default)]
    pub reduce_motion: bool,
}

fn config_path() -> Option<PathBuf> {
    kll_dir().map(|d| d.join("config.json"))
}
fn token_path() -> Option<PathBuf> {
    kll_dir().map(|d| d.join("ll_token.txt"))
}

pub fn load_config() -> Config {
    config_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_config(c: &Config) -> Result<(), String> {
    ensure_dir()?;
    let p = config_path().ok_or("no config dir")?;
    let body = serde_json::to_string_pretty(c).map_err(|e| e.to_string())?;
    std::fs::write(p, body).map_err(|e| e.to_string())
}

pub fn load_token() -> Option<String> {
    token_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// `Some(t)` saves/replaces the token; `Some("")` or `None` with `clear` removes it.
pub fn save_token(tok: Option<&str>) -> Result<(), String> {
    ensure_dir()?;
    let p = token_path().ok_or("no config dir")?;
    match tok.map(str::trim) {
        Some(t) if !t.is_empty() => std::fs::write(p, t).map_err(|e| e.to_string()),
        _ => {
            let _ = std::fs::remove_file(p); // absent is fine
            Ok(())
        }
    }
}

/// The endpoint a capture should use (config override, else the public default).
pub fn effective_endpoint() -> Option<String> {
    let e = load_config().endpoint;
    (!e.trim().is_empty()).then(|| e.trim().to_string())
}

// ---- history -----------------------------------------------------------------

pub const HISTORY_CAP: usize = 50;

#[derive(Serialize, Deserialize)]
pub struct Row {
    pub id: String,
    pub status: String,
    pub input: String,
    pub at: u128,
    pub size: u64,
    pub tier: String,
    pub outcome: serde_json::Value,
}

/// A trimmed row for the list (no heavy `outcome`/source payload).
fn summary(r: &Row) -> serde_json::Value {
    serde_json::json!({
        "id": r.id, "status": r.status, "input": r.input,
        "at": r.at, "size": r.size, "tier": r.tier,
    })
}

fn history_path() -> Option<PathBuf> {
    kll_dir().map(|d| d.join("history.json"))
}

fn read_all() -> Vec<Row> {
    history_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn write_all(rows: &[Row]) -> Result<(), String> {
    ensure_dir()?;
    let p = history_path().ok_or("no config dir")?;
    let body = serde_json::to_string(rows).map_err(|e| e.to_string())?;
    std::fs::write(p, body).map_err(|e| e.to_string())
}

fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Append a finished run. `input` must already be secret-free (e.g. "Loader · <url>");
/// `outcome` is the serialized pipeline Outcome (already scrubbed of key/HWID).
pub fn record(input: &str, outcome: &serde_json::Value) {
    let status = outcome.get("status").and_then(|v| v.as_str()).unwrap_or("error").to_string();
    let tier = outcome.get("tier").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let size = outcome
        .get("result")
        .and_then(|r| r.get("source"))
        .and_then(|v| v.as_str())
        .map(|s| s.len() as u64)
        .unwrap_or(0);
    let id = format!("h{:x}{:04x}", now_ms(), (size.wrapping_mul(2654435761)) & 0xffff);
    let mut rows = read_all();
    rows.insert(
        0,
        Row { id, status, input: input.to_string(), at: now_ms(), size, tier, outcome: outcome.clone() },
    );
    rows.truncate(HISTORY_CAP);
    let _ = write_all(&rows);
}

pub fn list() -> Vec<serde_json::Value> {
    read_all().iter().map(summary).collect()
}

pub fn get(id: &str) -> Option<serde_json::Value> {
    read_all().into_iter().find(|r| r.id == id).map(|r| {
        serde_json::json!({
            "id": r.id, "status": r.status, "input": r.input, "at": r.at,
            "size": r.size, "tier": r.tier, "outcome": r.outcome,
        })
    })
}

pub fn clear() -> Result<(), String> {
    if let Some(p) = history_path() {
        let _ = std::fs::remove_file(p);
    }
    Ok(())
}

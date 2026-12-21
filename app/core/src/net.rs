//! Network/keychain side: the real luaulifter client, the Fishstrap installer, and
//! the LL-token load from the OS keychain. The pure request/response parsing is
//! unit-tested with fixtures; the live HTTP (ureq) and the installer exec are thin
//! wrappers around that. Secrets (the LL token) come from the keychain, never a file.
//! The lift itself runs server-side — this only uploads and polls.

use crate::lifter::{LiftResult, Lifter};
use crate::prereqs::FishstrapInstaller;
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

const UA: &str = "kll-client";

/// Load the per-user luaulifter token from the OS keychain (service "kll").
pub fn load_ll_token(account: &str) -> Result<String, String> {
    keyring::Entry::new("kll", account)
        .and_then(|e| e.get_password())
        .map_err(|e| format!("no LL token in keychain for '{account}': {e}"))
}

// ---------------- luaulifter client ----------------

pub struct LuaulifterClient {
    pub base: String, // e.g. https://luaulifter.com
    pub token: String,
}

impl LuaulifterClient {
    fn auth(&self, req: ureq::Request) -> ureq::Request {
        req.set("Authorization", &format!("Bearer {}", self.token))
            .set("User-Agent", UA)
    }

    /// Fetch the server-supplied capture harness (authed). The harness is never
    /// stored in the client repo — it comes from the server per request.
    pub fn fetch_harness(&self, kind: &str) -> Result<String, String> {
        let url = format!("{}/v1/harness?kind={}", self.base, kind);
        let resp = self
            .auth(ureq::get(&url).timeout(Duration::from_secs(30)))
            .call()
            .map_err(|e| http_err("harness fetch failed", e))?;
        resp.into_string().map_err(|e| format!("harness read failed: {e}"))
    }
}

impl Lifter for LuaulifterClient {
    fn upload(&self, place_id: u64, scrubbed_body: &str) -> Result<String, String> {
        let url = format!("{}/v1/capture", self.base);
        let payload = serde_json::json!({ "place_id": place_id, "capture": scrubbed_body });
        let resp = self
            .auth(ureq::post(&url).timeout(Duration::from_secs(60)))
            .send_json(payload)
            .map_err(|e| http_err("rejected by luaulifter", e))?;
        let body = resp.into_string().map_err(|e| e.to_string())?;
        parse_lift_id(&body)
    }

    fn poll(&self, lift_id: &str) -> Result<LiftResult, String> {
        let url = format!("{}/v1/lift/{}", self.base, lift_id);
        let resp = self
            .auth(ureq::get(&url).timeout(Duration::from_secs(30)))
            .call()
            .map_err(|e| http_err("poll failed", e))?;
        let body = resp.into_string().map_err(|e| e.to_string())?;
        parse_lift_response(&body)
    }
}

/// An HTTP failure with the server's own reason: luaulifter answers errors as
/// `{"error": "..."}`, and a bare "status code 400" tells the user nothing.
fn http_err(what: &str, e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(code, resp) => describe_status(what, code, &resp.into_string().unwrap_or_default()),
        other => format!("{what}: {other}"),
    }
}

/// Pure: "<what> (HTTP <code>): <server reason>".
pub fn describe_status(what: &str, code: u16, body: &str) -> String {
    let reason = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| v.get("error").and_then(|x| x.as_str()).map(str::to_string))
        .unwrap_or_else(|| body.trim().chars().take(200).collect());
    let hint = match code {
        401 => " (the luaulifter token in Settings is missing or wrong)",
        _ => "",
    };
    if reason.is_empty() {
        format!("{what} (HTTP {code}){hint}")
    } else {
        format!("{what} (HTTP {code}): {reason}{hint}")
    }
}

/// Pure: extract the lift id from an upload response `{ "lift_id": "..." }`.
pub fn parse_lift_id(json: &str) -> Result<String, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    v.get("lift_id")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "response had no lift_id".into())
}

/// Pure: map a `/v1/lift/{id}` response to a LiftResult.
pub fn parse_lift_response(json: &str) -> Result<LiftResult, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let status = v.get("status").and_then(|x| x.as_str()).unwrap_or("error").to_string();
    let summary = v.get("summary").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let source = v.get("source").and_then(|x| x.as_str()).map(|s| s.to_string());
    Ok(LiftResult { status, summary, source })
}

// ---------------- Fishstrap installer ----------------

/// Installs Fishstrap from its official GitHub releases. Only an official release
/// asset, and `install()` runs an installer the user consented to. Potassium has
/// NO equivalent here — it is never downloaded or distributed.
pub struct GithubFishstrapInstaller {
    /// "owner/repo" of the official Fishstrap releases (configurable; verify before use).
    pub repo: String,
}

impl GithubFishstrapInstaller {
    pub fn new(repo: impl Into<String>) -> Self {
        Self { repo: repo.into() }
    }
    fn expected_install_path() -> PathBuf {
        let base = std::env::var("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default();
        base.join("Fishstrap").join("Fishstrap.exe")
    }
}

impl FishstrapInstaller for GithubFishstrapInstaller {
    fn latest_release_url(&self) -> Result<String, String> {
        let url = format!("https://api.github.com/repos/{}/releases/latest", self.repo);
        let body = ureq::get(&url)
            .set("User-Agent", UA)
            .set("Accept", "application/vnd.github+json")
            .timeout(Duration::from_secs(30))
            .call()
            .map_err(|e| format!("GitHub releases query failed: {e}"))?
            .into_string()
            .map_err(|e| e.to_string())?;
        parse_release_asset(&body, ".exe")
            .ok_or_else(|| "no .exe asset in the latest release".into())
    }

    fn install(&self) -> Result<PathBuf, String> {
        let url = self.latest_release_url()?;
        // download to a temp file
        let resp = ureq::get(&url)
            .set("User-Agent", UA)
            .timeout(Duration::from_secs(300))
            .call()
            .map_err(|e| format!("installer download failed: {e}"))?;
        let mut bytes = Vec::new();
        resp.into_reader()
            .read_to_end(&mut bytes)
            .map_err(|e| format!("installer read failed: {e}"))?;
        let tmp = std::env::temp_dir().join("FishstrapSetup.exe");
        std::fs::write(&tmp, &bytes).map_err(|e| format!("installer write failed: {e}"))?;
        // run it (user-consented upstream). Windows only; elsewhere this errors cleanly.
        let status = std::process::Command::new(&tmp)
            .status()
            .map_err(|e| format!("could not run installer: {e}"))?;
        if !status.success() {
            return Err(format!("installer exited with {status}"));
        }
        Ok(Self::expected_install_path())
    }
}

/// Pure: find the first release asset whose download URL ends with `suffix`.
pub fn parse_release_asset(releases_json: &str, suffix: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(releases_json).ok()?;
    let assets = v.get("assets")?.as_array()?;
    for a in assets {
        if let Some(url) = a.get("browser_download_url").and_then(|x| x.as_str()) {
            if url.ends_with(suffix) {
                return Some(url.to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {

    #[test]
    fn status_error_carries_the_server_reason() {
        let m = describe_status("rejected by luaulifter", 400, r#"{"error": "capture is not JSON"}"#);
        assert_eq!(m, "rejected by luaulifter (HTTP 400): capture is not JSON");
        let m = describe_status("harness fetch failed", 401, r#"{"error": "unauthorized"}"#);
        assert!(m.contains("unauthorized") && m.contains("token in Settings"));
        assert_eq!(describe_status("x", 502, ""), "x (HTTP 502)");
    }
    use super::*;

    #[test]
    fn lift_id_parsed() {
        assert_eq!(parse_lift_id(r#"{"lift_id":"abc123"}"#).unwrap(), "abc123");
        assert!(parse_lift_id(r#"{"nope":1}"#).is_err());
    }

    #[test]
    fn lift_response_variants() {
        let done = parse_lift_response(r#"{"status":"done","summary":"ok","source":"-- src"}"#).unwrap();
        assert_eq!(done.status, "done");
        assert_eq!(done.source.as_deref(), Some("-- src"));
        let pending = parse_lift_response(r#"{"status":"pending"}"#).unwrap();
        assert_eq!(pending.status, "pending");
        assert!(pending.source.is_none());
    }

    #[test]
    fn release_asset_picks_exe() {
        let json = r#"{"tag_name":"v1.2","assets":[
            {"browser_download_url":"https://x/notes.txt"},
            {"browser_download_url":"https://x/Fishstrap-1.2.exe"}
        ]}"#;
        assert_eq!(parse_release_asset(json, ".exe").unwrap(), "https://x/Fishstrap-1.2.exe");
        assert!(parse_release_asset(json, ".msi").is_none());
    }
}

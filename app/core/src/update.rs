//! Self-update: check the GitHub latest release, compare versions, and (in the
//! GUI) download + verify + swap the running exe. The LIFT stays server-side —
//! this only replaces the thin client with the newest published build.
//!
//! Trust anchor: HTTPS to GitHub + the release asset's published SHA-256 `digest`
//! (`sha256:…`), verified against the downloaded bytes BEFORE the running exe is
//! replaced. The download URL and the digest both come from the same signed-TLS
//! GitHub response, and the bytes are never executed unless the hash matches.
//!
//! IMPORTANT for releasers: the check is VERSION-based (tag vs CARGO_PKG_VERSION),
//! so every shipped build must bump the version and cut its own tag — replacing a
//! release asset in place is invisible to the updater.

use std::io::Read;
use std::time::Duration;

const UA: &str = "kll-updater";

/// The newest published release and the asset to install.
#[derive(Clone, Debug, PartialEq)]
pub struct LatestRelease {
    /// tag_name with any leading `v` stripped, e.g. "0.1.1".
    pub version: String,
    pub download_url: String,
    /// lowercase hex SHA-256 (no `sha256:` prefix); empty if the API omitted it.
    pub sha256: String,
    pub notes: Option<String>,
}

/// Pure: parse a GitHub `releases/latest` body into the installable asset whose
/// URL ends with `suffix` (e.g. ".exe"). None if the JSON or the asset is absent.
pub fn parse_latest_release(json: &str, suffix: &str) -> Option<LatestRelease> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let version = v.get("tag_name")?.as_str()?.trim_start_matches('v').to_string();
    let notes = v
        .get("body")
        .and_then(|b| b.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    for a in v.get("assets")?.as_array()? {
        if let Some(url) = a.get("browser_download_url").and_then(|x| x.as_str()) {
            if url.ends_with(suffix) {
                let digest = a.get("digest").and_then(|x| x.as_str()).unwrap_or("");
                let sha256 = digest.strip_prefix("sha256:").unwrap_or(digest).to_lowercase();
                return Some(LatestRelease {
                    version,
                    download_url: url.to_string(),
                    sha256,
                    notes,
                });
            }
        }
    }
    None
}

/// Pure: is `latest` a strictly newer version than `current`? Numeric, dot-wise,
/// tolerant of a leading `v` and of pre-release/build suffixes (compared on the
/// numeric lead of each component). Missing trailing components count as 0.
pub fn is_newer(current: &str, latest: &str) -> bool {
    fn parts(s: &str) -> Vec<u64> {
        s.trim()
            .trim_start_matches('v')
            .split(['.', '-', '+'])
            .map(|p| {
                p.chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse::<u64>()
                    .unwrap_or(0)
            })
            .collect()
    }
    let (c, l) = (parts(current), parts(latest));
    for i in 0..c.len().max(l.len()) {
        let cv = c.get(i).copied().unwrap_or(0);
        let lv = l.get(i).copied().unwrap_or(0);
        if lv != cv {
            return lv > cv;
        }
    }
    false
}

/// Pure: lowercase hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Live: fetch the latest release for `repo` ("owner/name"). Thin over ureq.
pub fn fetch_latest(repo: &str) -> Result<LatestRelease, String> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let body = ureq::get(&url)
        .set("User-Agent", UA)
        .set("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(30))
        .call()
        .map_err(|e| format!("update check failed: {e}"))?
        .into_string()
        .map_err(|e| e.to_string())?;
    parse_latest_release(&body, ".exe").ok_or_else(|| "no .exe asset in the latest release".into())
}

/// Live: download `url` into memory. Thin over ureq.
pub fn download(url: &str) -> Result<Vec<u8>, String> {
    let resp = ureq::get(url)
        .set("User-Agent", UA)
        .timeout(Duration::from_secs(300))
        .call()
        .map_err(|e| format!("download failed: {e}"))?;
    let mut bytes = Vec::new();
    resp.into_reader()
        .read_to_end(&mut bytes)
        .map_err(|e| format!("download read failed: {e}"))?;
    Ok(bytes)
}

/// Download the asset and verify it against `expected_sha256` (lowercase hex).
/// Returns the verified bytes or an error — the caller must NOT write/run bytes
/// this did not return.
pub fn download_verified(url: &str, expected_sha256: &str) -> Result<Vec<u8>, String> {
    let bytes = download(url)?;
    let got = sha256_hex(&bytes);
    if expected_sha256.is_empty() {
        return Err("release has no SHA-256 digest to verify against; refusing".into());
    }
    if got != expected_sha256.to_lowercase() {
        return Err(format!(
            "checksum mismatch (expected {expected_sha256}, got {got}); refusing to install"
        ));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
        "tag_name": "v0.1.1",
        "body": "Fixes capture bugs.",
        "assets": [
            {"browser_download_url": "https://x/notes.txt"},
            {"browser_download_url": "https://github.com/o/r/releases/download/v0.1.1/KLL.exe",
             "digest": "sha256:ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef0123456789"}
        ]
    }"#;

    #[test]
    fn parses_tag_url_and_digest() {
        let r = parse_latest_release(SAMPLE, ".exe").unwrap();
        assert_eq!(r.version, "0.1.1");
        assert!(r.download_url.ends_with("/KLL.exe"));
        // digest stripped of prefix and lowercased
        assert_eq!(r.sha256, "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789");
        assert_eq!(r.notes.as_deref(), Some("Fixes capture bugs."));
    }

    #[test]
    fn missing_asset_is_none() {
        let j = r#"{"tag_name":"v9","assets":[{"browser_download_url":"https://x/readme.md"}]}"#;
        assert!(parse_latest_release(j, ".exe").is_none());
    }

    #[test]
    fn version_comparison() {
        assert!(is_newer("0.1.0", "0.1.1"));
        assert!(is_newer("0.1.0", "0.2.0"));
        assert!(is_newer("0.1.0", "1.0.0"));
        assert!(is_newer("v0.1.0", "v0.1.10")); // numeric, not lexical
        assert!(!is_newer("0.1.1", "0.1.1")); // equal is not newer
        assert!(!is_newer("0.2.0", "0.1.9")); // older is not newer
        assert!(!is_newer("0.1.1", "0.1.0"));
        assert!(is_newer("0.1.0", "0.1.1-beta")); // suffix tolerated
    }

    #[test]
    fn sha256_known_vector() {
        // SHA-256("abc")
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn verify_rejects_mismatch_and_empty() {
        // can't hit the network here; exercise the hash-compare contract directly
        let bytes = b"hello";
        let good = sha256_hex(bytes);
        assert_eq!(good, sha256_hex(b"hello"));
        // empty expected -> refuse
        assert!(super::download_verified_check(bytes, "").is_err());
        // mismatch -> refuse
        assert!(super::download_verified_check(bytes, "deadbeef").is_err());
        // match -> ok
        assert!(super::download_verified_check(bytes, &good).is_ok());
    }
}

/// Test seam: the verify half of `download_verified` without the network.
#[cfg(test)]
pub(crate) fn download_verified_check(bytes: &[u8], expected_sha256: &str) -> Result<(), String> {
    if expected_sha256.is_empty() {
        return Err("no digest".into());
    }
    if sha256_hex(bytes) != expected_sha256.to_lowercase() {
        return Err("mismatch".into());
    }
    Ok(())
}

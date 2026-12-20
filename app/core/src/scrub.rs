//! Secret scrubbing — the guardrail that keeps keys/HWIDs/tokens on the box.
//!
//! Ported from the Python `kll/telemetry.py` redactor. `scrub` returns the
//! redacted copy plus a hit count; `assert_clean` is the 0-before-anything-leaves
//! gate the pipeline calls before any upload. Patterns: `.ROBLOSECURITY` cookies,
//! `LSB-HWID-…`, labelled secrets (`script_key`/`api_key`/`hwid`/`token`/`secret`/
//! `cookie`/`auth` = value), long hex runs (32+), plus any caller-supplied literals.

use regex::Regex;
use std::sync::OnceLock;

struct Rules {
    roblosecurity: Regex,
    lsb_hwid: Regex,
    labelled: Regex,
    long_hex: Regex,
    jwt: Regex,
}

fn rules() -> &'static Rules {
    static R: OnceLock<Rules> = OnceLock::new();
    R.get_or_init(|| Rules {
        roblosecurity: Regex::new(r"(?i)\.ROBLOSECURITY\s*=\s*[^\s;,}]+").unwrap(),
        lsb_hwid: Regex::new(r"LSB-HWID-[A-Fa-f0-9]+").unwrap(),
        labelled: Regex::new(
            r#"(?i)\b(script_?key|api_?key|hwid|token|secret|cookie|auth)\b\s*[=:]\s*["']?[^\s"',}]+"#,
        )
        .unwrap(),
        long_hex: Regex::new(r"\b[A-Fa-f0-9]{32,}\b").unwrap(),
        // a real JWT (three dot-separated b64url segments); avoids flagging a bare `eyJ…`
        jwt: Regex::new(r"eyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+").unwrap(),
    })
}

/// Redact every secret pattern and any caller literal. Returns (redacted, hits).
pub fn scrub(input: &str, literals: &[&str]) -> (String, usize) {
    let r = rules();
    let mut hits = 0usize;
    let mut out = input.to_string();

    // caller-supplied exact literals first (e.g. the known script_key/HWID)
    for lit in literals {
        if lit.is_empty() {
            continue;
        }
        let n = out.matches(*lit).count();
        if n > 0 {
            hits += n;
            out = out.replace(*lit, "<redacted>");
        }
    }
    for re in [&r.roblosecurity, &r.jwt, &r.lsb_hwid, &r.labelled, &r.long_hex] {
        let found = re.find_iter(&out).count();
        if found > 0 {
            hits += found;
            out = re.replace_all(&out, "<redacted>").into_owned();
        }
    }
    (out, hits)
}

/// The gate: error if any secret survives. Call before anything leaves the box.
pub fn assert_clean(input: &str, literals: &[&str]) -> Result<(), String> {
    let (_, hits) = scrub(input, literals);
    if hits == 0 {
        Ok(())
    } else {
        // never echo the secret in the error
        Err(format!("refusing to release: {hits} secret match(es) still present"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_caller_literal() {
        let (out, hits) = scrub("key is deadbeefdeadbeefdeadbeefdeadbeef here", &["deadbeefdeadbeefdeadbeefdeadbeef"]);
        assert!(!out.contains("deadbeef"));
        assert!(hits >= 1);
    }

    #[test]
    fn redacts_hwid_and_long_hex() {
        let (out, hits) = scrub("boom LSB-HWID-DEADBEEF script_key=abcdef0123456789abcdef0123456789", &[]);
        assert!(!out.contains("DEADBEEF"));
        assert!(!out.contains("abcdef0123456789abcdef0123456789"));
        assert!(hits >= 2);
    }

    #[test]
    fn clean_passthrough_counts_zero() {
        let (out, hits) = scrub("just ordinary payload text, nothing secret", &[]);
        assert_eq!(out, "just ordinary payload text, nothing secret");
        assert_eq!(hits, 0);
    }

    #[test]
    fn assert_clean_blocks_dirty_and_never_echoes_secret() {
        let secret = "cafebabecafebabecafebabecafebabe";
        let err = assert_clean(&format!("leak {secret}"), &[secret]).unwrap_err();
        assert!(!err.contains(secret));
    }

    #[test]
    fn assert_clean_passes_clean() {
        assert!(assert_clean("nothing here", &[]).is_ok());
    }

    #[test]
    fn real_jwt_scrubbed_but_short_eyj_left() {
        let (out, _) = scrub("tok eyJhbGci.eyJzdWIi.sigpart and eyJ.notajwt", &[]);
        assert!(!out.contains("eyJhbGci.eyJzdWIi.sigpart"));
        assert!(out.contains("eyJ.notajwt")); // not a 3-part JWT -> left
    }
}

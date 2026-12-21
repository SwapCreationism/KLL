//! Secret scrubbing — the guardrail that keeps keys/HWIDs/tokens on the box.
//!
//! `scrub` returns the redacted copy plus a hit count; `assert_clean` is the
//! 0-before-anything-leaves gate the pipeline calls before any upload. Patterns:
//! `.ROBLOSECURITY` cookies, JWTs, `LSB-HWID-…`, labelled secrets (`script_key`/
//! `api_key`/`hwid`/`token`/`secret`/`cookie`/`auth`/`authorization` = value), plus any
//! caller-supplied literals, as they are or percent-encoded.
//!
//! Two rules keep the capture liftable. Only the VALUE of a secret is replaced, so a
//! script stays valid code. And JSON is scrubbed inside its strings, at every depth: on
//! the escaped text a rule can stop at a `\"`, which leaks the value and breaks the JSON.

use regex::{Captures, Regex};
use std::sync::OnceLock;

const REDACTED: &str = "<redacted>";
/// For a value with no quotes around it: `<redacted>` there would not be valid code.
const REDACTED_BARE: &str = "redacted";
/// A longer string is a payload, not a credential (cookies and JWTs have rules of their own).
const MAX_LABELLED: usize = 4096;
const LABEL: &str = r"(?:\w+[_-])?(?:script_?key|api_?key|hwid|token|secret|cookie|auth|authorization)";

/// In each regex the capture groups are the secret value, and nothing else is one.
struct Rules {
    /// Secrets by their own shape.
    shaped: Vec<Regex>,
    /// What stands before the opening quote of a labelled string.
    label: Regex,
    /// `label = \"value\"`: code in a string, its quotes escaped.
    escaped: Regex,
    /// `?label=value` in a URL.
    param: Regex,
    /// `label = value` with no quotes: code as often as not.
    bare: Regex,
    /// The name of a JSON member that holds a secret.
    member: Regex,
}

fn rules() -> &'static Rules {
    static R: OnceLock<Rules> = OnceLock::new();
    R.get_or_init(|| {
        let re = |s: &str| Regex::new(&s.replace("LABEL", LABEL)).unwrap();
        Rules {
            shaped: vec![
                re(r#"(?i)(\.ROBLOSECURITY\s*=\s*[^\s;,}"'\\]+)"#),
                re(r#"(_\|WARNING:-DO-NOT-SHARE[^\s;,}"'\\]*)"#),
                // a real JWT (three dot-separated b64url segments); avoids flagging a bare `eyJ…`
                re(r"(eyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+)"),
                re(r"(LSB-HWID-[A-Fa-f0-9]+)"),
            ],
            label: re(r#"(?i)\bLABEL["']?\s*\]?\s*(?::\s*[\w.?]+\s*)?[=:]\s*$"#),
            escaped: re(r#"(?i)\bLABEL\\*["']?\s*\]?\s*[=:]\s*\\+["']([^\s"'\\]*)\\+["']"#),
            param: re(r#"(?i)[?&](?:LABEL|key)=([^&\s"'\\<>#]+)"#),
            bare: re(r"(?i)\bLABEL\s*[=:]\s*(?:Bearer\s+)?([A-Za-z0-9_\-+/%]{16,}=*)"),
            member: re(r"(?i)^LABEL$"),
        }
    })
}

/// Matches `lit` with any of its characters percent-encoded: a loader puts the key in a URL,
/// and encoders differ on which characters they encode.
fn literal(lit: &str) -> Regex {
    let mut p = String::new();
    for c in lit.chars() {
        let plain = regex::escape(&c.to_string());
        if c.is_ascii_alphanumeric() {
            p += &plain;
            continue;
        }
        let hex: String = c.to_string().bytes().map(|b| format!("%{b:02x}")).collect();
        let plus = if c == ' ' { r"|\+" } else { "" };
        p += &format!("(?:{plain}|(?i:{hex}){plus})");
    }
    Regex::new(&p).unwrap_or_else(|_| Regex::new(&regex::escape(lit)).expect("an escaped literal is a regex"))
}

/// Replace the captured value of each match with what `f(value, text after it)` gives.
fn swap(re: &Regex, s: &mut String, hits: &mut usize, f: impl Fn(&str, &str) -> Option<&'static str>) {
    let mut out = String::new();
    let mut at = 0;
    for c in re.captures_iter(s) {
        let Some(v) = value(&c) else { continue };
        if let Some(new) = f(v.as_str(), &s[v.end()..]) {
            out += &s[at..v.start()];
            out += new;
            at = v.end();
            *hits += 1;
        }
    }
    if at > 0 {
        out += &s[at..];
        *s = out;
    }
}

fn value<'t>(c: &Captures<'t>) -> Option<regex::Match<'t>> {
    c.iter().skip(1).flatten().next()
}

/// A place in a template (`%s`, `{key}`, `$key`), not a value.
fn is_template(v: &str) -> bool {
    matches!(v, "%s" | "%d") || v.starts_with(['{', '$'])
}

/// One word, or two (`Bearer x`): a sentence is a message, not a credential.
fn is_secret_string(v: &str) -> bool {
    let words = v.split_whitespace().take(3).count();
    (1..=2).contains(&words) && v != REDACTED && v.len() <= MAX_LABELLED && !is_template(v)
}

/// Each Lua string in `s`: (its opening quote or bracket, start of its contents, end of them). A `label="` can also be the END of a
/// string (`"&hwid=" .. h`), so where strings open has to be read from the start. A quote
/// with no partner on its line is a plain character: the text need not be Lua.
fn lua_strings(s: &str) -> Vec<(usize, usize, usize)> {
    let b = s.as_bytes();
    // searches that found no partner, so that the next one like them does not run again
    let mut no_close = std::collections::HashSet::new();
    let mut no_quote = [0; 2];
    // `[[`, `[=[`, … at i: (contents, end of them, end of the closing bracket)
    let mut long = |i: usize| -> Option<(usize, usize, usize)> {
        let eq = b.get(i + 1..)?.iter().take_while(|&&c| c == b'=').count();
        (b[i] == b'[' && b.get(i + 1 + eq) == Some(&b'[')).then_some(())?;
        let from = i + eq + 2;
        let close = format!("]{}]", "=".repeat(eq));
        if no_close.contains(&eq) {
            return None;
        }
        let Some(n) = s[from..].find(&close) else {
            no_close.insert(eq);
            return None;
        };
        let to = from + n;
        Some((from, to, to + close.len()))
    };
    let mut spans = Vec::new();
    let (mut i, mut comment_end) = (0, 0);
    while i < b.len() {
        match b[i] {
            b'-' if i >= comment_end && b.get(i + 1) == Some(&b'-') => {
                i += 2;
                comment_end = match (i < b.len()).then(|| long(i)).flatten() {
                    Some((from, _, end)) => {
                        i = from;
                        end
                    }
                    None => b[i..].iter().position(|&c| c == b'\n').map_or(b.len(), |n| i + n),
                };
                continue;
            }
            // in a comment, the quote of "don't" opens nothing
            b'\'' if i < comment_end && i > 0 && b[i - 1].is_ascii_alphanumeric() => {}
            q @ (b'"' | b'\'') if i >= no_quote[usize::from(q == b'"')] => {
                let mut j = i + 1;
                while j < b.len() && b[j] != q && b[j] != b'\n' {
                    j += if b[j] == b'\\' { 2 } else { 1 };
                }
                if b.get(j) == Some(&q) {
                    spans.push((i, i + 1, j));
                    i = j;
                } else {
                    no_quote[usize::from(q == b'"')] = j;
                }
            }
            b'[' => {
                if let Some((from, to, end)) = long(i) {
                    spans.push((i, from, to));
                    i = end - 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    spans
}

/// Redact the strings a label is set to; a string with no label may hold code that has one.
fn scrub_strings(s: &str, depth: u8, hits: &mut usize) -> String {
    let mut out = String::with_capacity(s.len());
    let mut at = 0;
    for (open, from, to) in lua_strings(s) {
        let mut start = open.saturating_sub(200);
        while !s.is_char_boundary(start) {
            start += 1;
        }
        let v = &s[from..to];
        out += &s[at..from];
        if rules().label.is_match(&s[start..open]) && is_secret_string(v) {
            *hits += 1;
            out += REDACTED;
        } else if depth > 0 {
            out += &scrub_strings(v, depth - 1, hits);
        } else {
            out += v;
        }
        at = to;
    }
    out += &s[at..];
    out
}

/// A run of token characters that is no name in the code: letters and digits, and nothing
/// after it that calls or indexes it.
fn is_bare_token(v: &str, rest: &str) -> bool {
    let mut next = rest.chars();
    let used = match next.next() {
        Some('(' | '[' | '{' | ':' | '"' | '\'') => true,
        Some('.') => next.next().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_'),
        _ => false,
    };
    !used && v.contains(|c: char| c.is_ascii_digit()) && v.contains(|c: char| c.is_ascii_alphabetic())
}

fn scrub_plain(input: &str, literals: &[Regex], hits: &mut usize) -> String {
    let r = rules();
    let mut out = input.to_string();
    // caller-supplied literals first (e.g. the known script_key/HWID)
    for re in literals {
        let n = re.find_iter(&out).count();
        if n > 0 {
            *hits += n;
            out = re.replace_all(&out, REDACTED).into_owned();
        }
    }
    for re in &r.shaped {
        swap(re, &mut out, hits, |_, _| Some(REDACTED));
    }
    out = scrub_strings(&out, 4, hits);
    swap(&r.escaped, &mut out, hits, |v, _| is_secret_string(v).then_some(REDACTED));
    swap(&r.param, &mut out, hits, |v, _| (v != REDACTED_BARE && !is_template(v)).then_some(REDACTED_BARE));
    swap(&r.bare, &mut out, hits, |v, rest| is_bare_token(v, rest).then_some(REDACTED_BARE));
    out
}

/// Scrub the strings of a valid JSON text. Every other byte stays, so numbers, order and
/// the strings without a secret are exactly the capture's.
fn scrub_json(json: &str, literals: &[Regex], hits: &mut usize) -> String {
    let b = json.as_bytes();
    let mut out = String::with_capacity(json.len());
    let (mut at, mut i) = (0, 0);
    let mut secret_member = false; // the string before this one names a secret, and a `:` followed
    let mut last_name = false;
    while i < b.len() {
        match b[i] {
            b'"' => {
                let start = i;
                i += 1;
                while b[i] != b'"' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
                i += 1;
                let raw = &json[start..i];
                let before = *hits;
                let new = match serde_json::from_str::<String>(raw) {
                    Ok(s) => {
                        last_name = rules().member.is_match(&s);
                        if secret_member && is_secret_string(&s) {
                            *hits += 1;
                            REDACTED.to_string()
                        } else {
                            scrub_text(&s, literals, hits)
                        }
                    }
                    // half a surrogate pair: no text to check, so it does not leave the box
                    Err(_) => {
                        *hits += 1;
                        REDACTED.to_string()
                    }
                };
                secret_member = false;
                if *hits > before {
                    out += &json[at..start];
                    out += &serde_json::to_string(&new).expect("a string is JSON");
                    at = i;
                }
                continue;
            }
            b':' => secret_member = last_name,
            b if b.is_ascii_whitespace() => {}
            _ => (secret_member, last_name) = (false, false),
        }
        i += 1;
    }
    out += &json[at..];
    out
}

fn is_json(s: &str) -> bool {
    s.trim_start().starts_with(['{', '[']) && serde_json::from_str::<serde::de::IgnoredAny>(s).is_ok()
}

fn scrub_text(s: &str, literals: &[Regex], hits: &mut usize) -> String {
    if is_json(s) {
        scrub_json(s, literals, hits)
    } else {
        scrub_plain(s, literals, hits)
    }
}

/// Redact every secret pattern and any caller literal. Returns (redacted, hits).
pub fn scrub(input: &str, literals: &[&str]) -> (String, usize) {
    let literals: Vec<Regex> = literals.iter().filter(|l| !l.is_empty()).map(|l| literal(l)).collect();
    let mut hits = 0;
    let out = scrub_text(input, &literals, &mut hits);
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

    #[test]
    fn a_labelled_string_loses_its_value_and_keeps_its_quotes() {
        for (src, want) in [
            (r#"local token = "abc123secret""#, r#"local token = "<redacted>""#),
            (r#"getgenv()["script_key"] = 'k-1'"#, r#"getgenv()["script_key"] = '<redacted>'"#),
            (r#"local secret: string = "s3""#, r#"local secret: string = "<redacted>""#),
            (r#"cookie = "a\"b" .. x"#, r#"cookie = "<redacted>" .. x"#),
            ("token = [[raw]]", "token = [[<redacted>]]"),
            ("token=[=[raw]=]", "token=[=[<redacted>]=]"),
            ("-- it's: script_key = \"k1\"", "-- it's: script_key = \"<redacted>\""),
            (r#"run([[script_key="k1"; go()]])"#, r#"run([[script_key="<redacted>"; go()]])"#),
            (r#"run("script_key=\"k1\"; go()")"#, r#"run("script_key=\"<redacted>\"; go()")"#),
        ] {
            assert_eq!(scrub(src, &[]).0, want);
        }
    }

    #[test]
    fn code_around_a_label_is_left_alone() {
        for src in [
            "if token == nil then return end",
            "auth = getAuth(a, b)",
            "local secret = {1,2}",
            "local token = game.Players.LocalPlayer1.UserId",
            "token = getSessionTokenForPlayer1(plr)",
            r#"game:HttpGet("https://x/v?token=" .. t)"#,
            r#"("https://x/v?token=%s"):format(t)"#,
            r#"token = """#,
            // the quote after the label closes a string: what follows it is code
            r#"q = "?key=" .. k .. "&hwid=" .. tostring(h) .. "&x=1""#,
            r#"q=q.."&hwid="..h.."&t="..t"#,
            r#"if s:find("token=") or s:find("auth=") then go("x") end"#,
            r#"-- don't touch
q="&hwid="..h.."&t=""#,
            r#"s = "script_key = \"%s\"""#,
            r#"no_hwid = "This key is not linked to a HWID yet.""#,
        ] {
            assert_eq!(scrub(src, &[]), (src.to_string(), 0));
        }
    }

    #[test]
    fn a_hostile_text_is_scrubbed_in_linear_time() {
        // open quotes and brackets with no partner: a search to the end for each would take hours
        for piece in ["[[", "'\\", "\"\\", "--[=[", "[=[[==["] {
            let t = std::time::Instant::now();
            scrub(&piece.repeat(500_000), &[]);
            assert!(t.elapsed().as_secs() < 20, "{piece:?} took {:?}", t.elapsed());
        }
    }

    #[test]
    fn an_unquoted_token_value_is_redacted() {
        assert_eq!(scrub("GET https://x/v?a=1&token=ab12&b=2", &[]).0, "GET https://x/v?a=1&token=redacted&b=2");
        assert_eq!(scrub("hwid: 0123456789abcdef0123", &[]).0, "hwid: redacted");
    }

    #[test]
    fn a_cookie_in_a_lua_string_keeps_the_string_closed() {
        assert_eq!(scrub(r#"c = ".ROBLOSECURITY=_|abc"; go()"#, &[]).0, r#"c = "<redacted>"; go()"#);
    }

    #[test]
    fn a_known_secret_is_found_percent_encoded() {
        for s in ["k=AB%2BCD%3D%3Dx", "k=AB%2bCD==x", "k=AB+CD%3d=x"] {
            assert_eq!(scrub(s, &["AB+CD==x"]).0, "k=<redacted>");
        }
    }

    #[test]
    fn json_is_scrubbed_inside_its_strings_at_every_depth() {
        // numbers, order and spacing are the capture's own: only a secret may change
        let deep = serde_json::json!({ "source": "local token = \"abc123secret\"\nprint(token)" }).to_string();
        let doc = format!("{{\"z\": 1.10, \"body\": {}, \"a\": 1e400}}", serde_json::to_string(&deep).unwrap());
        let (out, hits) = scrub(&doc, &[]);
        assert_eq!(hits, 1);
        assert!(out.starts_with("{\"z\": 1.10, ") && out.ends_with(", \"a\": 1e400}"), "{out}");
        assert!(!out.contains("abc123secret"));
        let body = out.split_once("\"body\": ").unwrap().1.strip_suffix(", \"a\": 1e400}").unwrap();
        let inner: serde_json::Value = serde_json::from_str(&serde_json::from_str::<String>(body).unwrap()).unwrap();
        assert_eq!(inner["source"], "local token = \"<redacted>\"\nprint(token)");
    }

    #[test]
    fn a_json_member_named_like_a_secret_loses_its_value() {
        let (out, _) = scrub(r#"{"ok":true,"token":"zz9","Authorization":"Bearer q","access_token":"q2","n":"keep"}"#, &[]);
        assert_eq!(out, r#"{"ok":true,"token":"<redacted>","Authorization":"<redacted>","access_token":"<redacted>","n":"keep"}"#);
    }
}

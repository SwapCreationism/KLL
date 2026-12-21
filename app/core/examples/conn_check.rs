// Exercise the real connection path on this machine: get the luaulifter token
// (from the OS keychain, or KLL_LL_TOKEN if the keychain isn't reachable — e.g.
// over SSH, where the Credential Manager vault needs an interactive logon), build
// the real client against live /v1 (base = luaulifter.com unless KLL_LL_BASE), and
// run the full round-trip: fetch harness -> upload a capture -> poll the lift.
//   cargo run -p kll-core --example conn_check
use kll_core::lifter::Lifter;
use kll_core::net::{load_ll_token, LuaulifterClient};

fn main() {
    let base = std::env::var("KLL_LL_BASE")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "https://luaulifter.com".to_string());

    let (token, src) = match load_ll_token("ll_token") {
        Ok(t) => (t, "keychain"),
        Err(e) => match std::env::var("KLL_LL_TOKEN") {
            Ok(t) if !t.is_empty() => (t, "env KLL_LL_TOKEN"),
            _ => {
                eprintln!("NO TOKEN (keychain: {e}; and KLL_LL_TOKEN unset)");
                std::process::exit(2);
            }
        },
    };
    println!("base={base}  token={} chars (from {src})", token.len());

    let c = LuaulifterClient { base, token };

    // 1) harness fetch (authed GET /v1/harness)
    let h = c.fetch_harness("potassium").expect("fetch_harness FAILED");
    println!("harness: {} bytes, first line {:?}", h.len(), h.lines().next().unwrap_or(""));

    // 2) upload a capture (POST /v1/capture)
    let capture = r#"{"source":"local a=1 print(a+1)"}"#;
    let id = c.upload(0, capture).expect("upload FAILED");
    println!("lift_id: {id}");

    // 3) poll the lift to completion (GET /v1/lift/{id})
    let r = c.lift(&id).expect("lift FAILED");
    println!("lift status: {}  summary: {}", r.status, r.summary);
    println!("source: {} bytes", r.source.as_deref().unwrap_or("").len());
    assert_eq!(r.status, "done", "expected a completed lift");
    assert!(!r.source.as_deref().unwrap_or("").is_empty(), "expected non-empty source");
    println!("CONN_OK (full round-trip against live /v1 on this machine)");
}

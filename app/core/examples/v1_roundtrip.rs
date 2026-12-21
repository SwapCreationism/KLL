// Cross-stack check: the real Rust LuaulifterClient against a running luaulifter
// server's /v1 endpoints. Run the server first; set KLL_LL_BASE and KLL_LL_TOKEN.
use kll_core::lifter::Lifter;
use kll_core::net::LuaulifterClient;

fn main() {
    let base = std::env::var("KLL_LL_BASE").expect("KLL_LL_BASE");
    let token = std::env::var("KLL_LL_TOKEN").unwrap_or_default();
    let c = LuaulifterClient { base, token };

    let h = c.fetch_harness("potassium").expect("fetch_harness failed");
    println!("HARNESS_LEN={}", h.len());

    let capture = r#"{"source":"-- stage\nprint(1)\n"}"#;
    let id = c.upload(0, capture).expect("upload failed");
    println!("LIFT_ID={}", id);

    let r = c.lift(&id).expect("lift failed");
    println!(
        "STATUS={} SUMMARY={} SRC_LEN={}",
        r.status,
        r.summary,
        r.source.as_deref().unwrap_or("").len()
    );
    assert_eq!(r.status, "done");
    assert!(r.source.as_deref().unwrap_or("").contains("-- lifted by fake"));
    println!("ROUNDTRIP_OK");
}

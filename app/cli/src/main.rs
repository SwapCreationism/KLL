//! `kll` — command-line / headless front-end. Lift stays server-side; this drives
//! the local Potassium bridge and the luaulifter client (real when configured via
//! KLL_LL_BASE + a keychain token, else a mock for dev).
use kll_core::bridge::{default_data_dirs, discover, LocalPotassium, PotassiumBridge};
use kll_core::lifter::{Lifter, MockLifter};
use kll_core::net::{load_ll_token, GithubFishstrapInstaller, LuaulifterClient};
use kll_core::permissions::Tier;
use kll_core::pipeline::{run, Prescreen};
use kll_core::prereqs::{check, FishstrapInstaller};

fn usage() -> ! {
    eprintln!("usage: kll check");
    eprintln!("       kll capture <loader-url-or-script_key> [--place <id>]");
    eprintln!("       kll install-fishstrap            (repo via KLL_FISHSTRAP_REPO)");
    std::process::exit(2);
}

fn cmd_check() {
    let r = check();
    println!("fishstrap: {:?}", r.fishstrap);
    println!(
        "potassium: {}",
        match &r.potassium {
            Some(p) if p.confident() => format!("found (score {}/4) at {}", p.score, p.data_dir.display()),
            Some(p) => format!("weak match (score {}/4) — not confident", p.score),
            None => "not found".into(),
        }
    );
    println!("actions: {:?}", r.actions);
}

fn cmd_install_fishstrap() {
    let repo = std::env::var("KLL_FISHSTRAP_REPO").unwrap_or_default();
    if repo.is_empty() {
        eprintln!("set KLL_FISHSTRAP_REPO=owner/repo (the official Fishstrap releases repo)");
        std::process::exit(2);
    }
    match GithubFishstrapInstaller::new(repo).install() {
        Ok(p) => println!("installed: {}", p.display()),
        Err(e) => {
            eprintln!("install failed: {e}");
            std::process::exit(1);
        }
    }
}

fn cmd_capture(target: &str, place: u64) {
    let prescreen = |_s: &str| Prescreen { lifted: false, gated: true };

    // Real luaulifter client when KLL_LL_BASE is set (token from the keychain);
    // otherwise the dev mock + KLL_HARNESS env for the harness.
    let (lifter, harness): (Box<dyn Lifter>, String) = match std::env::var("KLL_LL_BASE").ok() {
        Some(base) if !base.is_empty() => {
            let token = load_ll_token("ll_token").unwrap_or_else(|e| {
                eprintln!("warning: {e}");
                String::new()
            });
            let client = LuaulifterClient { base, token };
            let harness = client.fetch_harness("potassium").unwrap_or_else(|e| {
                eprintln!("warning: harness fetch: {e}");
                String::new()
            });
            (Box::new(client), harness)
        }
        _ => (Box::new(MockLifter), std::env::var("KLL_HARNESS").unwrap_or_default()),
    };

    let bridge: Option<LocalPotassium> = match discover(&default_data_dirs()) {
        Some(inst) if !harness.trim().is_empty() => Some(LocalPotassium::new(inst, harness)),
        _ => None,
    };
    let bridge_ref = bridge.as_ref().map(|b| b as &dyn PotassiumBridge);

    match run(target, place, Tier::Basic, Tier::Basic, &prescreen, bridge_ref, lifter.as_ref(), &[]) {
        Ok(outcome) => println!("{outcome:?}"),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("check") => cmd_check(),
        Some("install-fishstrap") => cmd_install_fishstrap(),
        Some("capture") if args.len() >= 3 => {
            let mut place = 0u64;
            let mut i = 3;
            while i < args.len() {
                if args[i] == "--place" && i + 1 < args.len() {
                    place = args[i + 1].parse().unwrap_or(0);
                    i += 2;
                } else {
                    i += 1;
                }
            }
            cmd_capture(&args[2], place);
        }
        _ => usage(),
    }
}

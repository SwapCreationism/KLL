//! `kll` — command-line front-end to the capture pipeline (also the headless path).
//! Lift stays server-side; this just drives the local bridge + the luaulifter client.
use kll_core::bridge::{discover, default_data_dirs, LocalPotassium, PotassiumBridge};
use kll_core::lifter::MockLifter;
use kll_core::permissions::Tier;
use kll_core::pipeline::{run, Prescreen};

fn usage() -> ! {
    eprintln!("usage: kll check");
    eprintln!("       kll capture <loader-url-or-script_key> [--place <id>]");
    std::process::exit(2);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 2 && args[1] == "check" {
        let r = kll_core::prereqs::check();
        println!("fishstrap: {:?}", r.fishstrap);
        println!("potassium: {}", match &r.potassium {
            Some(p) if p.confident() => format!("found (score {}/4) at {}", p.score, p.data_dir.display()),
            Some(p) => format!("weak match (score {}/4) — fingerprint not confident", p.score),
            None => "not found".into(),
        });
        println!("actions: {:?}", r.actions);
        return;
    }
    if args.len() < 3 || args[1] != "capture" {
        usage();
    }
    let target = &args[2];
    let mut place: u64 = 0;
    let mut i = 3;
    while i < args.len() {
        if args[i] == "--place" && i + 1 < args.len() {
            place = args[i + 1].parse().unwrap_or(0);
            i += 2;
        } else {
            i += 1;
        }
    }

    // A real run gets its tier + a live sandbox prescreen + the LL client from config.
    // Here: discover the local Potassium; the harness is server-supplied (dev: via
    // KLL_HARNESS). With an install + harness we drive it; otherwise no bridge -> Blocked.
    let prescreen = |_s: &str| Prescreen { lifted: false, gated: true };
    let lifter = MockLifter;
    let harness = std::env::var("KLL_HARNESS").unwrap_or_default();
    let bridge: Option<LocalPotassium> = match discover(&default_data_dirs()) {
        Some(inst) if !harness.trim().is_empty() => Some(LocalPotassium::new(inst, harness)),
        _ => None,
    };
    let bridge_ref = bridge.as_ref().map(|b| b as &dyn PotassiumBridge);

    match run(target, place, Tier::Basic, Tier::Basic, &prescreen, bridge_ref, &lifter, &[]) {
        Ok(outcome) => println!("{outcome:?}"),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

//! `kll` — command-line front-end to the capture pipeline (also the headless path).
//! Lift stays server-side; this just drives the local bridge + the luaulifter client.
use kll_core::bridge::LocalPotassium;
use kll_core::lifter::MockLifter;
use kll_core::permissions::Tier;
use kll_core::pipeline::{run, Prescreen};

fn usage() -> ! {
    eprintln!("usage: kll capture <loader-url-or-script_key> [--place <id>]");
    std::process::exit(2);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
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
    // Here: the local bridge (not wired -> Blocked), BASIC tier, a stub gated prescreen.
    let prescreen = |_s: &str| Prescreen { lifted: false, gated: true };
    let bridge = LocalPotassium;
    let lifter = MockLifter;

    match run(target, place, Tier::Basic, Tier::Basic, &prescreen, Some(&bridge), &lifter, &[]) {
        Ok(outcome) => println!("{outcome:?}"),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

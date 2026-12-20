//! Launch-time prerequisite checks.
//!
//! On start the app must know whether the two pieces are present:
//! * **Fishstrap** — an open-source Roblox bootstrapper with public releases. If
//!   missing we can offer to install it from the official release (see
//!   `FishstrapInstaller`).
//! * **Potassium** — a user-supplied executor with NO public downloader. We only
//!   **fingerprint** it (detect presence); we never download, distribute, or
//!   install it. The user brings their own licensed copy (the KLL model).
//!
//! The exe lands in a randomized folder, but the data dir is stable at
//! `%LOCALAPPDATA%\Potassium` with a characteristic layout — that's the fingerprint.

use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq)]
pub enum Presence {
    Found(PathBuf),
    Missing,
}

/// What a Potassium fingerprint matched. `score` is how many stable markers were
/// present (data dir + settings.json + autoexec + workspace); 4 = high confidence.
#[derive(Debug, PartialEq)]
pub struct PotassiumPrint {
    pub data_dir: PathBuf,
    pub has_settings: bool,
    pub has_autoexec: bool,
    pub has_workspace: bool,
    pub exe: Option<PathBuf>,
    pub score: u8,
}

impl PotassiumPrint {
    pub fn confident(&self) -> bool {
        // data dir + at least two of the three structural markers
        self.score >= 3
    }
}

/// Detect Fishstrap given the LOCALAPPDATA base (testable).
pub fn detect_fishstrap_in(local_appdata: &Path) -> Presence {
    let exe = local_appdata.join("Fishstrap").join("Fishstrap.exe");
    if exe.is_file() {
        Presence::Found(exe)
    } else {
        Presence::Missing
    }
}

/// Fingerprint Potassium given the LOCALAPPDATA base (testable). `None` if the
/// data dir is absent; otherwise a print with its score. `exe_hint` lets the
/// caller supply a path found by a process/Downloads scan.
pub fn fingerprint_potassium_in(local_appdata: &Path, exe_hint: Option<PathBuf>) -> Option<PotassiumPrint> {
    let data_dir = local_appdata.join("Potassium");
    if !data_dir.is_dir() {
        return None;
    }
    let has_settings = data_dir.join("settings.json").is_file();
    let has_autoexec = data_dir.join("autoexec").is_dir();
    let has_workspace = data_dir.join("workspace").is_dir();
    let score = 1 // data dir itself
        + has_settings as u8
        + has_autoexec as u8
        + has_workspace as u8;
    Some(PotassiumPrint {
        data_dir,
        has_settings,
        has_autoexec,
        has_workspace,
        exe: exe_hint,
        score,
    })
}

/// Confirm a settings.json really looks like Potassium's (has the `menu_keybind`
/// key we observed). Strengthens the fingerprint beyond folder names.
pub fn settings_looks_like_potassium(settings_json: &Path) -> bool {
    match fs::read_to_string(settings_json) {
        Ok(s) => s.contains("menu_keybind"),
        Err(_) => false,
    }
}

/// What the app should do after a check.
#[derive(Debug, PartialEq)]
pub enum Action {
    Ready,
    InstallFishstrap,       // public release — we can do this (with consent)
    AskUserToInstallPotassium, // no public downloader — cannot/should not auto-install
}

#[derive(Debug)]
pub struct Report {
    pub fishstrap: Presence,
    pub potassium: Option<PotassiumPrint>,
    pub actions: Vec<Action>,
}

/// Full launch check over a LOCALAPPDATA base.
pub fn check_in(local_appdata: &Path, exe_hint: Option<PathBuf>) -> Report {
    let fishstrap = detect_fishstrap_in(local_appdata);
    let potassium = fingerprint_potassium_in(local_appdata, exe_hint);
    let mut actions = Vec::new();
    if matches!(fishstrap, Presence::Missing) {
        actions.push(Action::InstallFishstrap);
    }
    match &potassium {
        Some(p) if p.confident() => {}
        _ => actions.push(Action::AskUserToInstallPotassium),
    }
    if actions.is_empty() {
        actions.push(Action::Ready);
    }
    Report { fishstrap, potassium, actions }
}

/// OS wrapper: use %LOCALAPPDATA%.
pub fn check() -> Report {
    let base = std::env::var("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default();
    check_in(&base, None)
}

/// Installing Fishstrap (public, open-source). The network download + run live
/// behind this trait so the policy stays explicit and the flow is testable: only
/// an official release URL, only with the user's consent. We do NOT define an
/// equivalent for Potassium — it has no public downloader and we never distribute it.
pub trait FishstrapInstaller {
    /// Resolve the latest official release installer URL (e.g. the GitHub releases API).
    fn latest_release_url(&self) -> Result<String, String>;
    /// Download + run the installer (user-consented). Returns the installed exe path.
    fn install(&self) -> Result<PathBuf, String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        let p = std::env::temp_dir()
            .join(format!("kll_pre_{}_{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn fishstrap_found_and_missing() {
        let base = tmp();
        assert_eq!(detect_fishstrap_in(&base), Presence::Missing);
        let fs_dir = base.join("Fishstrap");
        fs::create_dir_all(&fs_dir).unwrap();
        fs::write(fs_dir.join("Fishstrap.exe"), b"stub").unwrap();
        assert!(matches!(detect_fishstrap_in(&base), Presence::Found(_)));
    }

    #[test]
    fn potassium_absent_is_none() {
        let base = tmp();
        assert!(fingerprint_potassium_in(&base, None).is_none());
    }

    #[test]
    fn potassium_full_fingerprint_is_confident() {
        let base = tmp();
        let d = base.join("Potassium");
        fs::create_dir_all(d.join("autoexec")).unwrap();
        fs::create_dir_all(d.join("workspace")).unwrap();
        fs::write(d.join("settings.json"), b"{\"menu_keybind\":45}").unwrap();
        let p = fingerprint_potassium_in(&base, None).unwrap();
        assert_eq!(p.score, 4);
        assert!(p.confident());
        assert!(settings_looks_like_potassium(&d.join("settings.json")));
    }

    #[test]
    fn potassium_bare_dir_not_confident() {
        let base = tmp();
        fs::create_dir_all(base.join("Potassium")).unwrap(); // data dir only, score 1
        let p = fingerprint_potassium_in(&base, None).unwrap();
        assert_eq!(p.score, 1);
        assert!(!p.confident());
    }

    #[test]
    fn check_missing_both_asks_right_actions() {
        let base = tmp();
        let r = check_in(&base, None);
        assert!(r.actions.contains(&Action::InstallFishstrap));
        assert!(r.actions.contains(&Action::AskUserToInstallPotassium));
        assert!(!r.actions.contains(&Action::Ready));
    }

    #[test]
    fn check_all_present_is_ready() {
        let base = tmp();
        let fsd = base.join("Fishstrap");
        fs::create_dir_all(&fsd).unwrap();
        fs::write(fsd.join("Fishstrap.exe"), b"x").unwrap();
        let d = base.join("Potassium");
        fs::create_dir_all(d.join("autoexec")).unwrap();
        fs::create_dir_all(d.join("workspace")).unwrap();
        fs::write(d.join("settings.json"), b"{\"menu_keybind\":45}").unwrap();
        let r = check_in(&base, None);
        assert_eq!(r.actions, vec![Action::Ready]);
    }
}

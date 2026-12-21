//! The local-Potassium bridge: drive the user's OWN Potassium on this box to run
//! the server-supplied capture harness and return the (unscrubbed, on-box) capture.
//!
//! The driver discovers the install, drops the harness into Potassium's `workspace`,
//! and reads back the capture files the harness writes (`exec_capture_*.json`, with
//! an `exec_capture_done.json` marker). Triggering the run is the one step the app
//! cannot force headlessly (Potassium's only extension point is the first-attach
//! `autoexec`), so `capture` drops the harness and polls; the UI tells the user to
//! attach + run. The harness is SERVER-SUPPLIED (injected here), never shipped in
//! this crate — the client carries no capture engine. Scrubbing happens in the
//! pipeline after this returns.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Capture {
    pub id: String,
    /// Raw capture payload as produced on the box (JSON). MUST be scrubbed before
    /// it leaves the box — the pipeline enforces this.
    pub body: String,
    pub place_id: u64,
}

pub trait PotassiumBridge {
    fn capture(&self, script_ref: &str, place_id: u64) -> Result<Capture, String>;
}

/// A discovered Potassium install: the data dir (holds `workspace` and `autoexec`)
/// and, when found, the randomized exe path (presence check only).
#[derive(Clone, Debug)]
pub struct Install {
    pub data_dir: PathBuf,
    pub workspace: PathBuf,
    pub autoexec: PathBuf,
    pub exe: Option<PathBuf>,
}

impl Install {
    /// Build from a Potassium data dir (e.g. `%LOCALAPPDATA%\Potassium`) if it has
    /// a `workspace` subfolder.
    pub fn from_data_dir(data_dir: &Path) -> Option<Install> {
        let workspace = data_dir.join("workspace");
        if !workspace.is_dir() {
            return None;
        }
        Some(Install {
            workspace,
            autoexec: data_dir.join("autoexec"),
            data_dir: data_dir.to_path_buf(),
            exe: find_exe(data_dir),
        })
    }
}

/// Look for a `Potassium.exe` at or under `base` (shallow), best-effort.
fn find_exe(base: &Path) -> Option<PathBuf> {
    let direct = base.join("Potassium.exe");
    if direct.is_file() {
        return Some(direct);
    }
    let entries = fs::read_dir(base).ok()?;
    for e in entries.flatten() {
        let p = e.path();
        if p.is_file() && p.file_name().map(|n| n == "Potassium.exe").unwrap_or(false) {
            return Some(p);
        }
        if p.is_dir() {
            let nested = p.join("Potassium.exe");
            if nested.is_file() {
                return Some(nested);
            }
        }
    }
    None
}

/// Conventional Windows locations for the Potassium DATA dir (never hardcode the
/// randomized exe folder — the data dir is stable at %LOCALAPPDATA%\Potassium).
pub fn default_data_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        v.push(PathBuf::from(local).join("Potassium"));
    }
    v
}

/// First existing install among the given data dirs.
pub fn discover(data_dirs: &[PathBuf]) -> Option<Install> {
    data_dirs.iter().find_map(|d| Install::from_data_dir(d))
}

/// Like `from_data_dir`, but accepts a Potassium data dir whose `workspace`
/// folder does not exist YET (a fresh install that hasn't written a file — the
/// second beta "no local Potassium bridge" report). The dir must still look like
/// Potassium (settings.json / autoexec / workspace) so we don't adopt an
/// unrelated folder. `arm()` / `capture()` create the workspace on first use.
pub fn from_data_dir_lenient(data_dir: &Path) -> Option<Install> {
    if !data_dir.is_dir() {
        return None;
    }
    let looks_potassium = data_dir.join("settings.json").is_file()
        || data_dir.join("autoexec").is_dir()
        || data_dir.join("workspace").is_dir();
    if !looks_potassium {
        return None;
    }
    Some(Install {
        workspace: data_dir.join("workspace"),
        autoexec: data_dir.join("autoexec"),
        data_dir: data_dir.to_path_buf(),
        exe: find_exe(data_dir),
    })
}

/// First install among the data dirs, accepting a not-yet-created workspace.
pub fn discover_lenient(data_dirs: &[PathBuf]) -> Option<Install> {
    data_dirs.iter().find_map(|d| from_data_dir_lenient(d))
}

/// Read the capture files the harness wrote, once the done marker is present.
/// Returns (done?, [(name, bytes)]). Pure over the filesystem — unit-testable.
pub fn collect_captures(workspace: &Path) -> (bool, Vec<(String, Vec<u8>)>) {
    let done = workspace.join("exec_capture_done.json").is_file();
    let mut caps = Vec::new();
    if let Ok(entries) = fs::read_dir(workspace) {
        let mut names: Vec<_> = entries
            .flatten()
            .filter_map(|e| {
                let n = e.file_name().to_string_lossy().into_owned();
                (n.starts_with("exec_capture_") && n.ends_with(".json") && !n.contains("done"))
                    .then_some((n, e.path()))
            })
            .collect();
        names.sort();
        for (n, p) in names {
            if let Ok(bytes) = fs::read(&p) {
                caps.push((n, bytes));
            }
        }
    }
    (done, caps)
}

/// Remove any capture output a previous run left in the workspace, so a stale
/// `exec_capture_done.json` can't be returned as an instant (false) success.
pub fn clear_stale_captures(workspace: &Path) {
    if let Ok(entries) = fs::read_dir(workspace) {
        for e in entries.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.starts_with("exec_capture_") && n.ends_with(".json") {
                let _ = fs::remove_file(e.path());
            }
        }
    }
}

/// Bundle the capture files into one JSON body: {"captures":[{"name","body"}...]}.
pub fn bundle(place_id: u64, caps: &[(String, Vec<u8>)]) -> String {
    let items: Vec<serde_json::Value> = caps
        .iter()
        .map(|(n, b)| {
            serde_json::json!({ "name": n, "body": String::from_utf8_lossy(b) })
        })
        .collect();
    serde_json::json!({ "place_id": place_id, "captures": items }).to_string()
}

/// One press of Capture or Retry.
#[derive(Clone, Debug, Default)]
pub struct Run {
    /// Collect what is in the workspace already: the user pasted, then pressed Retry.
    pub resume: bool,
    id: u64,
    latest: Arc<AtomicU64>,
}

impl Run {
    fn is_latest(&self) -> bool {
        self.latest.load(Ordering::Relaxed) == self.id
    }
}

/// The runs of this app session. The workspace is one shared folder, so its capture files
/// belong to the newest run only.
#[derive(Debug, Default)]
pub struct Runs {
    latest: Arc<AtomicU64>,
    armed: Option<String>,
}

impl Runs {
    /// Start a run for `target`. A retry resumes only when the run before it was for the same
    /// loader: that run cleared the workspace, so any files there now are its own.
    pub fn start(&mut self, target: &str, retry: bool) -> Run {
        let resume = retry && self.armed.as_deref() == Some(target);
        self.armed = Some(target.to_string());
        let id = self.latest.fetch_add(1, Ordering::Relaxed) + 1;
        Run { resume, id, latest: self.latest.clone() }
    }
}

/// The real local driver. Holds a discovered install, the SERVER-SUPPLIED harness,
/// a harness file name, and a poll budget. `capture` drops the harness and waits
/// for the run's output (the attach/run itself is user-driven).
pub struct LocalPotassium {
    pub install: Install,
    pub harness: String,
    pub harness_name: String,
    pub poll_timeout: Duration,
    pub poll_interval: Duration,
    pub run: Run,
}

impl LocalPotassium {
    pub fn new(install: Install, harness: String) -> Self {
        Self {
            install,
            harness,
            harness_name: "kll_capture.luau".into(),
            poll_timeout: Duration::from_secs(90),
            poll_interval: Duration::from_millis(500),
            run: Run::default(),
        }
    }

    /// Arm the harness and, for a new run, clear what an earlier run left in the workspace.
    /// Call it before the user is told to paste: from then on the files are theirs.
    pub fn prepare(&self) -> Result<(), String> {
        if !self.run.is_latest() {
            return Err("a newer capture took over".into());
        }
        self.arm()?;
        if !self.run.resume {
            clear_stale_captures(&self.install.workspace);
        }
        Ok(())
    }

    /// Put the harness in Potassium's workspace (creating the folder if missing) so
    /// the pasted `loadstring(readfile("kll_capture.luau"))()` ALWAYS resolves.
    ///
    /// This is the fix for the beta "file does not exist" report: the file's
    /// presence used to be tied to the 90 s poll window (written when polling began,
    /// `remove_file`d on timeout), while the UI handed the user the paste line up
    /// front — so a paste before the window, or after a timeout, read a file that
    /// wasn't there. Arming is now idempotent, done before any gate, and the file is
    /// LEFT in place (a late paste + Retry still works).
    pub fn arm(&self) -> Result<(), String> {
        if self.harness.trim().is_empty() {
            return Err("no capture harness (server-supplied) available".into());
        }
        let ws = &self.install.workspace;
        fs::create_dir_all(ws).map_err(|e| format!("could not create workspace: {e}"))?;
        let hp = ws.join(&self.harness_name);
        fs::write(&hp, &self.harness).map_err(|e| format!("could not write harness: {e}"))?;
        Ok(())
    }
}

impl PotassiumBridge for LocalPotassium {
    fn capture(&self, _script_ref: &str, place_id: u64) -> Result<Capture, String> {
        // a previous run's output must NOT count as this run's, or a stale
        // exec_capture_done.json returns an instant (false) success
        self.prepare()?;

        let deadline = Instant::now() + self.poll_timeout;
        loop {
            if !self.run.is_latest() {
                return Err("a newer capture took over".into());
            }
            let (done, caps) = collect_captures(&self.install.workspace);
            if done && !caps.is_empty() {
                let body = bundle(place_id, &caps);
                // tidy the capture output; LEAVE the harness so a re-run still works
                clear_stale_captures(&self.install.workspace);
                return Ok(Capture { id: format!("cap-{place_id}"), body, place_id });
            }
            if Instant::now() >= deadline && done {
                return Err("the line ran in the game, but it recorded nothing: the loader made no request KLL could read. Look for a [kll] line in Potassium's console, then paste the line again and Retry".into());
            }
            if Instant::now() >= deadline {
                // Do NOT delete the harness — a late paste must still resolve and
                // Retry must be able to collect. (Deleting it caused the beta
                // "file does not exist".)
                return Err("no capture yet — paste the line into Potassium's execute box and run it, then Retry".into());
            }
            std::thread::sleep(self.poll_interval);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        let p = std::env::temp_dir().join(format!(
            "kll_br_{}_{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(p.join("workspace")).unwrap();
        p
    }

    #[test]
    fn discover_finds_install_with_workspace() {
        let base = tmp();
        let inst = Install::from_data_dir(&base).unwrap();
        assert!(inst.workspace.ends_with("workspace"));
        assert_eq!(inst.autoexec.file_name().unwrap(), "autoexec");
    }

    #[test]
    fn discover_none_without_workspace() {
        let base = std::env::temp_dir().join("kll_no_ws_xyz");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        assert!(Install::from_data_dir(&base).is_none());
    }

    #[test]
    fn collect_requires_done_marker() {
        let base = tmp();
        let ws = base.join("workspace");
        fs::write(ws.join("exec_capture_01.json"), b"{\"source\":\"x\"}").unwrap();
        let (done, caps) = collect_captures(&ws);
        assert!(!done); // no done marker yet
        assert_eq!(caps.len(), 1); // but the file is seen
    }

    #[test]
    fn capture_bundles_after_done() {
        let base = tmp();
        let ws = base.join("workspace");
        // a FRESH capture arrives during the poll (as the harness would write it),
        // not before capture() starts — pre-existing files are stale and cleared.
        let ws2 = ws.clone();
        let writer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            fs::write(ws2.join("exec_capture_01.json"), b"{\"source\":\"aa\"}").unwrap();
            fs::write(ws2.join("exec_capture_02.json"), b"{\"source\":\"bb\"}").unwrap();
            fs::write(ws2.join("exec_capture_done.json"), b"{\"count\":2}").unwrap();
        });
        let inst = Install::from_data_dir(&base).unwrap();
        let mut drv = LocalPotassium::new(inst, "-- harness".into());
        drv.poll_timeout = Duration::from_secs(3);
        drv.poll_interval = Duration::from_millis(5);
        let cap = drv.capture("target", 42).unwrap();
        writer.join().unwrap();
        assert_eq!(cap.place_id, 42);
        // the two capture-file bodies are bundled (inner quotes are JSON-escaped)
        assert!(cap.body.contains("aa") && cap.body.contains("bb"));
        assert!(cap.body.contains("exec_capture_01.json") && cap.body.contains("exec_capture_02.json"));
        assert!(cap.body.contains("\"place_id\":42"));
    }

    #[test]
    fn capture_times_out_without_done() {
        let base = tmp();
        let inst = Install::from_data_dir(&base).unwrap();
        let ws = inst.workspace.clone();
        let mut drv = LocalPotassium::new(inst, "-- harness".into());
        drv.poll_timeout = Duration::from_millis(10);
        drv.poll_interval = Duration::from_millis(5);
        let err = drv.capture("target", 1).unwrap_err();
        assert!(err.contains("Retry"), "got: {err}");
        // the harness must SURVIVE the timeout so a late paste still resolves and
        // Retry can collect — this is the beta "file does not exist" fix.
        assert!(ws.join("kll_capture.luau").is_file(), "harness was deleted on timeout");
    }

    #[test]
    fn lenient_discovery_accepts_fresh_potassium_without_workspace() {
        // a Potassium data dir with autoexec but NO workspace folder yet
        let base = std::env::temp_dir()
            .join(format!("kll_fresh_{}_{}", std::process::id(), line!()));
        let _ = fs::remove_dir_all(&base);
        let d = base.join("Potassium");
        fs::create_dir_all(d.join("autoexec")).unwrap();
        assert!(Install::from_data_dir(&d).is_none(), "strict must reject (no workspace)");
        let inst = from_data_dir_lenient(&d).expect("lenient must accept a fresh install");
        assert!(inst.workspace.ends_with("workspace"));
        assert!(!inst.workspace.exists(), "workspace not created at discovery time");
        // arm() then creates the workspace and writes the harness
        let drv = LocalPotassium::new(inst, "-- h".into());
        drv.arm().unwrap();
        assert!(drv.install.workspace.join("kll_capture.luau").is_file());
    }

    #[test]
    fn lenient_discovery_rejects_unrelated_dir() {
        let base = std::env::temp_dir()
            .join(format!("kll_unrel_{}_{}", std::process::id(), line!()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap(); // bare dir, no Potassium markers
        assert!(from_data_dir_lenient(&base).is_none());
    }

    #[test]
    fn arm_creates_workspace_and_writes_harness() {
        // a Potassium whose `workspace` folder does not exist yet (fresh install)
        let base = tmp();
        let ws = base.join("fresh_ws");
        assert!(!ws.exists());
        let inst = Install {
            data_dir: base.clone(),
            workspace: ws.clone(),
            autoexec: base.join("autoexec"),
            exe: None,
        };
        let drv = LocalPotassium::new(inst, "-- the harness body".into());
        drv.arm().unwrap();
        let hp = ws.join("kll_capture.luau");
        assert!(hp.is_file(), "arm must create the workspace and write the harness");
        assert_eq!(fs::read_to_string(&hp).unwrap(), "-- the harness body");
        // arming again is idempotent (overwrites, no error)
        drv.arm().unwrap();
    }

    #[test]
    fn capture_refuses_empty_harness() {
        let base = tmp();
        let inst = Install::from_data_dir(&base).unwrap();
        let drv = LocalPotassium::new(inst, "   ".into());
        assert!(drv.capture("t", 1).is_err());
    }

    #[test]
    fn stale_captures_do_not_count_as_a_fresh_run() {
        // a previous run left a done marker + a capture file in the workspace
        let base = tmp();
        let ws = base.join("workspace");
        fs::write(ws.join("exec_capture_done.json"), b"{\"count\":1}").unwrap();
        fs::write(ws.join("exec_capture_01.json"), b"{\"source\":\"stale\"}").unwrap();
        // the driver must clear them and then time out (no FRESH capture), never
        // return the stale one as a success
        let inst = Install::from_data_dir(&base).unwrap();
        let mut drv = LocalPotassium::new(inst, "-- harness".into());
        drv.poll_timeout = Duration::from_millis(15);
        drv.poll_interval = Duration::from_millis(5);
        let err = drv.capture("t", 1).unwrap_err();
        assert!(err.contains("Retry"), "got: {err}");
        // stale files are gone
        let (done, caps) = collect_captures(&ws);
        assert!(!done && caps.is_empty());
    }

    fn quick(base: &Path) -> LocalPotassium {
        let mut d = LocalPotassium::new(Install::from_data_dir(base).unwrap(), "-- harness".into());
        d.poll_timeout = Duration::from_millis(40);
        d.poll_interval = Duration::from_millis(5);
        d
    }

    #[test]
    fn retry_collects_a_capture_pasted_before_it() {
        let base = tmp();
        let ws = base.join("workspace");
        // "paste the line, then press Retry": the harness has finished by then
        fs::write(ws.join("exec_capture_01.json"), b"{\"source\":\"mine\"}").unwrap();
        fs::write(ws.join("exec_capture_done.json"), b"{\"count\":1}").unwrap();
        let mut d = quick(&base);
        d.run.resume = true;
        assert!(d.capture("t", 1).unwrap().body.contains("mine"));
    }

    #[test]
    fn only_a_retry_of_the_armed_loader_resumes() {
        let mut runs = Runs::default();
        assert!(!runs.start("a", true).resume, "nothing armed yet: the files are another run's");
        assert!(runs.start("a", true).resume);
        assert!(!runs.start("a", false).resume, "Capture starts over");
        assert!(!runs.start("b", true).resume, "another loader's files");
    }

    #[test]
    fn an_older_run_leaves_the_files_to_the_newer_one() {
        let base = tmp();
        let ws = base.join("workspace");
        let mut runs = Runs::default();
        let mut old = quick(&base);
        old.poll_timeout = Duration::from_secs(5);
        old.run = runs.start("a", false);
        runs.start("a", false); // Stop, then Capture again: the first is still polling
        fs::write(ws.join("exec_capture_01.json"), b"{\"source\":\"new\"}").unwrap();
        fs::write(ws.join("exec_capture_done.json"), b"{\"count\":1}").unwrap();
        assert!(old.capture("t", 1).unwrap_err().contains("newer"));
        assert_eq!(collect_captures(&ws).1.len(), 1);
    }

    #[test]
    fn a_harness_that_recorded_nothing_is_named_as_the_reason() {
        let base = tmp();
        fs::write(base.join("workspace/exec_capture_done.json"), b"{\"count\":0}").unwrap();
        let mut d = quick(&base);
        d.run.resume = true;
        let err = d.capture("t", 1).unwrap_err();
        assert!(err.contains("ran") && err.contains("recorded nothing"), "got: {err}");
    }
}

//! Best-effort "is this app running?" check, so the GUI can tell the user to
//! open Roblox / Potassium before a capture instead of silently waiting or
//! returning a stale result. Dep-free: one `tasklist` call on Windows (with no
//! console window), `pgrep` elsewhere. Errs toward "not running" on any failure —
//! a false "closed" only nags the user; a false "open" would waste a 90 s wait.

/// True if any running process's image name contains one of `names`
/// (case-insensitive). `names` are image names like "RobloxPlayerBeta.exe".
#[cfg(windows)]
pub fn any_running(names: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = match Command::new("tasklist")
        .args(["/NH", "/FO", "CSV"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        Ok(o) => o,
        Err(_) => return false,
    };
    let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
    names.iter().any(|n| text.contains(&n.to_lowercase()))
}

#[cfg(not(windows))]
pub fn any_running(names: &[&str]) -> bool {
    use std::process::Command;
    names.iter().any(|n| {
        let base = n.trim_end_matches(".exe");
        Command::new("pgrep")
            .args(["-x", base])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    })
}

/// Roblox client (launched by Fishstrap or directly).
pub fn roblox_running() -> bool {
    any_running(&["RobloxPlayerBeta.exe", "RobloxPlayerBeta"])
}

/// Potassium executor. Its exe name can vary, so this is best-effort; the
/// capture itself is the real test.
pub fn potassium_running() -> bool {
    any_running(&["Potassium.exe", "Potassium"])
}

/// Fishstrap bootstrapper (often exits after it launches Roblox).
pub fn fishstrap_running() -> bool {
    any_running(&["Fishstrap.exe", "Fishstrap"])
}

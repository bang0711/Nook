//! Updates from GitHub Releases. Once a day the toolbar page fetches the latest release's details (Nook has
//! no HTTP client of its own, as with the ad blocking lists). When it's newer, Settings › About and the menu
//! offer it: the platform's bare binary is downloaded from there with the system's curl and
//! swapped in for the running one (renaming a running program is allowed everywhere), and Nook relaunches.
use crate::*;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const REPO: &str = "bang0711/Nook";
pub const LATEST: &str = "https://api.github.com/repos/bang0711/Nook/releases/latest";
/// Passed to the new Nook by `relaunch`: it waits for this one to finish closing first.
pub const RELAUNCHED: &str = "--relaunched";
const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// What a check by hand (Settings › About) waits since the last one: GitHub allows 60 an hour.
const RECHECK: Duration = Duration::from_secs(60);

/// The release asset with this platform's binary (the release workflow names them so).
const ASSET: &str = if cfg!(target_os = "windows") {
    "nook-windows-x86_64.exe"
} else if cfg!(target_os = "macos") {
    if cfg!(target_arch = "aarch64") { "nook-macos-arm64" } else { "nook-macos-x86_64" }
} else {
    "nook-linux-x86_64"
};

#[derive(Clone, Default, PartialEq, Debug)]
pub enum State {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available { version: String, url: String, page: String },
    Downloading { version: String },
    /// Swapped in: the next start (or a relaunch) runs it.
    Ready { version: String },
    Failed { error: String, page: Option<String> },
}

static STATE: Mutex<State> = Mutex::new(State::Idle);
static LAST_CHECK: Mutex<Option<Instant>> = Mutex::new(None);

pub fn state() -> State {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn set(state: State) {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = state;
}

/// For Settings › About.
pub fn to_json() -> Value {
    match state() {
        State::Idle => json!({ "state": "idle" }),
        State::Checking => json!({ "state": "checking" }),
        State::UpToDate => json!({ "state": "current" }),
        State::Available { version, .. } => json!({ "state": "available", "version": version }),
        State::Downloading { version } => json!({ "state": "downloading", "version": version }),
        State::Ready { version } => json!({ "state": "ready", "version": version }),
        State::Failed { error, page } => json!({ "state": "failed", "error": error, "page": page }),
    }
}

/// Whether to check now: daily, or `by_hand` a minute after the last check. Not while an update is under way.
pub fn should_check(by_hand: bool) -> bool {
    if matches!(state(), State::Checking | State::Downloading { .. } | State::Ready { .. }) {
        return false;
    }
    let mut last = LAST_CHECK.lock().unwrap_or_else(|e| e.into_inner());
    let wait = if by_hand { RECHECK } else { CHECK_EVERY };
    if last.is_some_and(|t| t.elapsed() < wait) {
        return false;
    }
    *last = Some(Instant::now());
    set(State::Checking);
    true
}

/// The toolbar's answer: `{tag, page, assets: [[name, url]]}`, `{}` when there's no release yet, or "" when
/// GitHub couldn't be reached. It comes from the web, so the links must point into this repo's releases.
pub fn checked(arg: &str) {
    set(read_release(arg, env!("CARGO_PKG_VERSION")));
}

fn read_release(arg: &str, current: &str) -> State {
    let Ok(release) = serde_json::from_str::<Value>(arg) else {
        return State::Failed { error: "Couldn't check for updates. Are you online?".into(), page: None };
    };
    let Some(tag) = release["tag"].as_str() else { return State::UpToDate };
    if !newer(tag, current) {
        return State::UpToDate;
    }
    let version = tag.trim_start_matches('v').to_string();
    let page = release["page"].as_str().filter(|p| p.starts_with(&format!("https://github.com/{REPO}/releases/"))).map(String::from);
    let prefix = format!("https://github.com/{REPO}/releases/download/");
    let url = release["assets"].as_array().into_iter().flatten().find(|a| a[0] == ASSET).and_then(|a| a[1].as_str()).filter(|u| u.starts_with(&prefix));
    match (url, page) {
        (Some(url), Some(page)) => State::Available { version, url: url.into(), page },
        (_, page) => State::Failed { error: format!("Version {version} is out, but not for this system yet."), page },
    }
}

/// `tag` (like "v0.2.0") is a later version than `current` ("0.1.0"). Pre-releases never count.
pub(crate) fn newer(tag: &str, current: &str) -> bool {
    let parse = |v: &str| v.trim_start_matches('v').split('.').map(|n| n.parse::<u64>().ok()).collect::<Option<Vec<_>>>();
    matches!((parse(tag), parse(current)), (Some(t), Some(c)) if t > c)
}

/// Downloads the update and swaps it in, off the event loop; `done` runs when the state has changed.
pub fn install(done: Box<dyn FnOnce() + Send>) {
    let State::Available { version, url, page } = state() else { return };
    set(State::Downloading { version: version.clone() });
    crate::spawn(move || {
        let result = std::env::current_exe().map_err(|e| e.to_string()).and_then(|exe| replace(&exe, &url));
        set(match result {
            Ok(()) => State::Ready { version },
            Err(error) => State::Failed { error, page: Some(page) },
        });
        done();
    });
}

fn replace(exe: &Path, url: &str) -> Result<(), String> {
    let new = sibling(exe, "new");
    let mut curl = translate::hidden_curl();
    curl.args(["-fsSL", "--proto", "=https", "--max-time", "900", "-o"]).arg(&new).arg(url);
    let downloaded = curl.status().map_err(|e| format!("Couldn't run curl: {e}"))?;
    let bytes = std::fs::read(&new).unwrap_or_default();
    if !downloaded.success() || !is_program(&bytes) {
        let _ = std::fs::remove_file(&new);
        return Err("The download failed. Try again later.".into());
    }
    #[cfg(unix)]
    std::fs::set_permissions(&new, std::os::unix::fs::PermissionsExt::from_mode(0o755)).map_err(|e| e.to_string())?;
    swap(exe, &new)
}

/// Puts `new` in `exe`'s place, which may be running: that one goes on as `exe`.old.
pub(crate) fn swap(exe: &Path, new: &Path) -> Result<(), String> {
    let old = sibling(exe, "old");
    let _ = std::fs::remove_file(&old);
    let cant = |e: std::io::Error| {
        let _ = std::fs::remove_file(new);
        format!("Nook can't replace itself in {} ({e}).", exe.parent().unwrap_or(exe).display())
    };
    // An .old that's still there is the one running, since the last swap: then nothing runs from `exe`.
    let moved = exe.exists() && !old.exists();
    if moved {
        std::fs::rename(exe, &old).map_err(cant)?;
    }
    std::fs::rename(new, exe).map_err(|e| {
        if moved {
            let _ = std::fs::rename(&old, exe);
        }
        cant(e)
    })
}

/// `nook.exe` → `nook.exe.new`.
pub(crate) fn sibling(exe: &Path, ext: &str) -> PathBuf {
    let mut name = exe.as_os_str().to_owned();
    name.push(format!(".{ext}"));
    name.into()
}

/// A program for this system, not an error page: checks the file's magic number.
fn is_program(bytes: &[u8]) -> bool {
    let magic: &[&[u8]] = if cfg!(target_os = "windows") {
        &[b"MZ"]
    } else if cfg!(target_os = "macos") {
        &[&[0xcf, 0xfa, 0xed, 0xfe], &[0xca, 0xfe, 0xba, 0xbe]] // 64-bit Mach-O, universal
    } else {
        &[b"\x7fELF"]
    };
    bytes.len() > 100_000 && magic.iter().any(|m| bytes.starts_with(m))
}

/// Starts the updated Nook. The caller closes this one right after.
pub fn relaunch() -> bool {
    std::env::current_exe().and_then(|exe| std::process::Command::new(exe).arg(RELAUNCHED).spawn()).is_ok()
}

/// At startup: removes the program an update replaced, and tells Windows which version is installed now.
pub fn cleanup() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(sibling(&exe, "old"));
        #[cfg(target_os = "windows")]
        setup::refresh("", &exe, env!("CARGO_PKG_VERSION"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare() {
        assert!(newer("v0.2.0", "0.1.0"));
        assert!(newer("0.1.1", "0.1.0"));
        assert!(newer("v0.10.0", "0.9.9"));
        assert!(newer("v1.0", "0.9.9"));
        assert!(!newer("v0.1.0", "0.1.0"));
        assert!(!newer("v0.0.9", "0.1.0"));
        assert!(!newer("v0.2.0-beta", "0.1.0"));
        assert!(!newer("latest", "0.1.0"));
    }

    #[test]
    fn swaps_and_keeps_the_old_one_running() {
        let dir = std::env::temp_dir().join(format!("nook-swap-{}", std::process::id()));
        let (exe, new, old) = (dir.join("nook.exe"), dir.join("nook.exe.new"), dir.join("nook.exe.old"));
        std::fs::create_dir_all(&dir).unwrap();
        let text = |p: &Path| std::fs::read_to_string(p).unwrap_or_default();
        for (now, was) in [("1", ""), ("2", "1"), ("3", "2")] {
            std::fs::write(&new, now).unwrap();
            assert_eq!(swap(&exe, &new), Ok(()));
            assert_eq!((text(&exe).as_str(), text(&old).as_str(), new.exists()), (now, was, false));
        }
        // Nothing to put there: what was there stays.
        assert!(swap(&exe, &new).is_err());
        assert_eq!(text(&exe), "3");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn releases_are_checked() {
        let page = format!("https://github.com/{REPO}/releases/tag/v0.2.0");
        let url = format!("https://github.com/{REPO}/releases/download/v0.2.0/{ASSET}");
        let release = |url: &str| json!({ "tag": "v0.2.0", "page": page, "assets": [["other", "https://x"], [ASSET, url]] }).to_string();
        assert_eq!(read_release(&release(&url), "0.1.0"), State::Available { version: "0.2.0".into(), url: url.clone(), page: page.clone() });
        assert_eq!(read_release(&release(&url), "0.2.0"), State::UpToDate);
        assert_eq!(read_release("{}", "0.1.0"), State::UpToDate);
        assert!(matches!(read_release("", "0.1.0"), State::Failed { page: None, .. }));
        // A download from anywhere but this repo's releases isn't offered.
        for bad in ["https://evil.example/nook", "http://github.com/bang0711/Nook/releases/download/v0.2.0/x", "https://github.com/someone/Nook/releases/download/v0.2.0/x"] {
            assert!(matches!(read_release(&release(bad), "0.1.0"), State::Failed { page: Some(_), .. }), "{bad}");
        }
        let magic: &[u8] = if cfg!(target_os = "windows") { b"MZ" } else if cfg!(target_os = "macos") { &[0xcf, 0xfa, 0xed, 0xfe] } else { b"\x7fELF" };
        let mut program = magic.to_vec();
        program.resize(200_000, 0);
        assert!(is_program(&program));
        assert!(!is_program(&program[..1000]));
        assert!(!is_program(&[b"<!DOCTYPE html>".as_slice(), &program].concat()));
    }
}

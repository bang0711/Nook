//! Updates from GitHub Releases. Once a day the toolbar page fetches the latest release's details (Nook has
//! no HTTP client of its own, as with the ad blocking lists). When it's newer, Settings › About and the menu
//! offer it: the platform's bare binary is downloaded with the system's curl, checked to be signed with Nook's key,
//! swapped in for the running one (renaming a running program is allowed everywhere), and Nook relaunches.
use crate::*;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const REPO: &str = "bang0711/Nook";
pub const LATEST: &str = "https://api.github.com/repos/bang0711/Nook/releases/latest";
/// Every update has to be signed with this one's secret half (scripts/sign.sh): a Nook out there takes no other, so
/// it can't change without an update signed with the old one.
const KEY: &str = "RWTHlCKjjZo52htQq3VsBzV4o+FyX8Ju3eaasPqr8XCKK1j07Obmnv3Z";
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
fn newer(tag: &str, current: &str) -> bool {
    let parse = |v: &str| v.trim_start_matches('v').split('.').map(|n| n.parse::<u64>().ok()).collect::<Option<Vec<_>>>();
    matches!((parse(tag), parse(current)), (Some(t), Some(c)) if t > c)
}

/// Downloads the update and swaps it in, off the event loop; `done` runs when the state has changed.
pub fn install(done: Box<dyn FnOnce() + Send>) {
    let State::Available { version, url, page } = state() else { return };
    set(State::Downloading { version: version.clone() });
    std::thread::spawn(move || {
        let result = std::env::current_exe().map_err(|e| e.to_string()).and_then(|exe| replace(&exe, &url, &version));
        set(match result {
            Ok(()) => State::Ready { version },
            Err(error) => State::Failed { error, page: Some(page) },
        });
        done();
    });
}

/// `sig` is Nook's signature (a .minisig file) for these bytes, made for `what`: an older version, or another
/// system's, can't pass for this one.
fn signed(bytes: &[u8], sig: &str, what: &str) -> bool {
    let (Ok(key), Ok(sig)) = (minisign_verify::PublicKey::from_base64(KEY), minisign_verify::Signature::decode(sig)) else { return false };
    key.verify(bytes, &sig, false).is_ok() && sig.trusted_comment() == what
}

fn replace(exe: &Path, url: &str, version: &str) -> Result<(), String> {
    let new = sibling(exe, "new");
    let curl = || {
        let mut curl = std::process::Command::new("curl");
        curl.args(["-fsSL", "--proto", "=https", "--max-time", "900"]);
        #[cfg(target_os = "windows")]
        std::os::windows::process::CommandExt::creation_flags(&mut curl, 0x0800_0000); // CREATE_NO_WINDOW
        curl
    };
    let cant_run = |e: std::io::Error| format!("Couldn't run curl: {e}");
    let sig = curl().arg(format!("{url}.minisig")).output().map_err(cant_run)?;
    let downloaded = curl().arg("-o").arg(&new).arg(url).status().map_err(cant_run)?;
    let bytes = std::fs::read(&new).unwrap_or_default();
    if !downloaded.success() || !is_program(&bytes) {
        let _ = std::fs::remove_file(&new);
        return Err("The download failed. Try again later.".into());
    }
    if !signed(&bytes, &String::from_utf8_lossy(&sig.stdout), &format!("nook {version} {ASSET}")) {
        let _ = std::fs::remove_file(&new);
        return Err("The update's signature couldn't be checked, so it wasn't installed. Try again later.".into());
    }
    #[cfg(unix)]
    std::fs::set_permissions(&new, std::os::unix::fs::PermissionsExt::from_mode(0o755)).map_err(|e| e.to_string())?;
    let old = sibling(exe, "old");
    let _ = std::fs::remove_file(&old);
    let cant = |e: std::io::Error| format!("Nook can't replace itself in {} ({e}).", exe.parent().unwrap_or(exe).display());
    if let Err(e) = std::fs::rename(exe, &old) {
        let _ = std::fs::remove_file(&new);
        return Err(cant(e));
    }
    std::fs::rename(&new, exe).map_err(|e| {
        let _ = std::fs::rename(&old, exe);
        cant(e)
    })
}

/// `nook.exe` → `nook.exe.new`.
fn sibling(exe: &Path, ext: &str) -> PathBuf {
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

/// At startup: removes the program an update replaced, and tells Windows which version is installed now, and its size.
pub fn cleanup() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(sibling(&exe, "old"));
        #[cfg(target_os = "windows")]
        if set_installed(windows::core::w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Nook"), &exe, env!("CARGO_PKG_VERSION")) {
            let _ = crate::default::register(&exe); // each time: installing again starts by uninstalling, which removes it
        }
    }
}

/// Windows' list of installed apps shows the version and size the installer wrote, which updates don't go through. Only for
/// the installed Nook: `key` (the installer's, in HKEY_CURRENT_USER) has to name the folder `exe` runs from.
/// Returns whether it does.
#[cfg(target_os = "windows")]
fn set_installed(key: windows::core::PCWSTR, exe: &Path, version: &str) -> bool {
    use windows::{Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_SZ, RegGetValueW, RegSetKeyValueW}, core::{PCWSTR, w}};
    let read = |name: PCWSTR| {
        let mut text = [0u16; 1024];
        let mut size = size_of_val(&text) as u32;
        // SAFETY: `size` is the buffer's size in bytes; Windows writes at most that, ending in a 0.
        let found = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_SZ, None, Some(text.as_mut_ptr().cast()), Some(&mut size)) };
        found.is_ok().then(|| String::from_utf16_lossy(&text[..(size as usize / 2).saturating_sub(1)]))
    };
    let Some(folder) = read(w!("InstallLocation")) else { return false };
    let here = exe.parent().unwrap_or(exe);
    if !folder.trim_matches('"').trim_end_matches('\\').eq_ignore_ascii_case(&here.to_string_lossy()) {
        return false;
    }
    let text: Vec<u16> = version.encode_utf16().chain([0]).collect();
    // SAFETY: `text` is a 0-terminated string of the given size in bytes. A failure only leaves the old version there.
    let _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, w!("DisplayVersion"), REG_SZ.0, Some(text.as_ptr().cast()), size_of_val(&text[..]) as u32) };
    // Everything in Nook's folder (the program and its uninstaller), in KB.
    let bytes: u64 = std::fs::read_dir(here).into_iter().flatten().flatten().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum();
    if bytes > 0 {
        let kb = bytes.div_ceil(1024) as u32;
        // SAFETY: a DWORD, of its own size. A failure only leaves the old size there.
        let _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, w!("EstimatedSize"), REG_DWORD.0, Some((&raw const kb).cast()), size_of_val(&kb) as u32) };
    }
    true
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

    /// In a key of its own, never the real one.
    #[cfg(target_os = "windows")]
    #[test]
    fn windows_shows_the_installed_version_and_size() {
        use std::process::Command;
        let reg = |args: &[&str]| String::from_utf8_lossy(&Command::new("reg").args(args).output().unwrap().stdout).into_owned();
        let key = r"HKCU\Software\NookUpdateTest";
        let set = |exe: &str| set_installed(windows::core::w!(r"Software\NookUpdateTest"), Path::new(exe), "9.8.7");
        let version = || reg(&["query", key, "/v", "DisplayVersion"]);
        reg(&["delete", key, "/f"]);
        set(r"C:\Apps\Nook\nook.exe");
        assert!(version().is_empty(), "not installed: no entry is made");
        reg(&["add", key, "/v", "InstallLocation", "/d", "\"C:\\Apps\\Nook\"", "/f"]);
        reg(&["add", key, "/v", "DisplayVersion", "/d", "0.1.0", "/f"]);
        set(r"D:\code\nook.exe");
        let other = version();
        set(r"c:\apps\nook\nook.exe");
        let own = version();
        let folder = std::env::temp_dir().join("NookUpdateTest");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("nook.exe"), [0; 3000]).unwrap();
        std::fs::write(folder.join("uninstall.exe"), [0; 2000]).unwrap();
        reg(&["add", key, "/v", "InstallLocation", "/d", &folder.to_string_lossy(), "/f"]);
        reg(&["add", key, "/v", "EstimatedSize", "/t", "REG_DWORD", "/d", "1068", "/f"]);
        set(&folder.join("nook.exe").to_string_lossy());
        let size = reg(&["query", key, "/v", "EstimatedSize"]);
        std::fs::remove_dir_all(&folder).unwrap();
        reg(&["delete", key, "/f"]);
        assert!(other.contains("0.1.0"), "another copy leaves it alone: {other}");
        assert!(own.contains("9.8.7"), "{own}");
        assert!(size.contains("REG_DWORD") && size.trim_end().ends_with("0x5"), "5000 bytes are 5 KB: {size}");
    }

    #[test]
    fn only_signed_updates_pass() {
        // As scripts/sign.sh makes them, for a file with "test program" in it.
        let sig = "untrusted comment: x\nRUTHlCKjjZo52t1tVftjRUpSkuuzXPmM7xen5UUdboDPeLGS3e1ozea6pWLdKi93X0Z+mTBvOACYglsgMNALWJxJVzet7HbpSwk=\ntrusted comment: nook 9.9.9 test\nlaHXbSCD2y3DtlzpaICNEQz/rwGvdTz4T6qpNDTcQdL86B3Ic8cybR3hfcGV3SCPcOYweZU8z+4BtIwMHIFHDQ==";
        assert!(signed(b"test program", sig, "nook 9.9.9 test"));
        assert!(!signed(b"test progrbm", sig, "nook 9.9.9 test"), "changed");
        assert!(!signed(b"test program", sig, "nook 9.9.10 test"), "made for another version");
        assert!(!signed(b"test program", &sig.replace("9.9.9", "9.9.10"), "nook 9.9.10 test"), "a changed version");
        assert!(!signed(b"test program", "", "nook 9.9.9 test"), "none");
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

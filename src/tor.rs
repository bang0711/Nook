//! "Hide my IP": Tor, from the Tor Project, which Nook downloads when you first turn it on and runs beside itself. Everything
//! goes through it as through any proxy (store::PROXIES' "nook"), read when the engine starts, so turning it on or off restarts
//! Nook. While Tor isn't there, nothing opens: nothing goes around it.
// shortcut: no bridges, for networks that block Tor; its own port is fixed, so another program on it keeps Tor from starting.
use crate::*;
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader},
    fs::{File, TryLockError},
    net::TcpListener,
    path::Path,
    process::{Child, Command, Stdio},
    sync::{Mutex, MutexGuard, atomic::{AtomicBool, Ordering::Relaxed}},
};

/// Where Tor listens: fixed, as the engine's switches have to be the same for every Nook on one profile. An AI's Nook (mcp.rs)
/// has its own, so sites can't tell it's the same person's.
pub(crate) const ADDRESS: &str = "socks5://127.0.0.1:9250";
const AI_ADDRESS: &str = "socks5://127.0.0.1:9251";
/// Nothing is here, so nothing opens.
const NOWHERE: &str = "socks5://127.0.0.1:9";

/// The proxy for this Nook.
pub(crate) fn address() -> &'static str {
    if TAKEN.load(Relaxed) { NOWHERE } else if store::WEB.get().is_some() { AI_ADDRESS } else { ADDRESS }
}

/// The Tor Project has one for this computer, and Nook can use it.
pub(crate) const HERE: bool = cfg!(any(target_os = "windows", target_os = "linux")) && cfg!(target_arch = "x86_64");
const PLATFORM: &str = if cfg!(target_os = "windows") { "windows-x86_64" } else { "linux-x86_64" };
const PROGRAM: &str = if cfg!(target_os = "windows") { "tor/tor.exe" } else { "tor/tor" };
const SIZE: u64 = 24 << 20; // about, for the percent
const CHECK_EVERY: Duration = Duration::from_secs(7 * 24 * 60 * 60);

#[derive(Default, Clone)]
struct State {
    /// "" (off), "getting" (downloading), "connecting" or "on".
    now: &'static str,
    percent: u64,
    /// The address sites see, once asked.
    ip: String,
    error: String,
}
static STATE: Mutex<State> = Mutex::new(State { now: "", percent: 0, ip: String::new(), error: String::new() });
static TOR: Mutex<Option<Child>> = Mutex::new(None);
/// Nook is closing. / The download isn't wanted any more.
static QUIT: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);
/// Tor listens. / Another program has its place: what's sent there would show your address, so nothing is.
static OPEN: AtomicBool = AtomicBool::new(false);
static TAKEN: AtomicBool = AtomicBool::new(false);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// For the toolbar's card and Settings.
pub(crate) fn to_json() -> Value {
    let s = lock(&STATE).clone();
    json!({ "state": s.now, "percent": s.percent, "ip": s.ip, "error": s.error, "have": have(), "running": running() })
}

pub(crate) fn now() -> &'static str {
    lock(&STATE).now
}

/// This Nook started with it on.
fn running() -> bool {
    STARTUP.get().is_some_and(|s| s.proxy == "nook")
}

fn folder(name: &str) -> Option<PathBuf> {
    Some(store::file("tor")?.join(name))
}

/// Downloaded whole: its version is written last.
fn have() -> bool {
    folder("app").is_some_and(|d| d.join("version").is_file())
}

/// Nook's own curl, but straight out while it's Tor itself that's missing.
fn curl() -> Command {
    if running() && !have() { translate::plain_curl() } else { translate::hidden_curl() }
}

fn text(url: &str) -> Result<String, String> {
    let out = curl().args(["-fsSL", "--proto", "=https", "--max-time", "60", url]).output().map_err(|e| format!("Couldn’t run curl: {e}"))?;
    if out.status.success() { Ok(String::from_utf8_lossy(&out.stdout).into_owned()) } else { Err("Couldn’t reach the Tor Project. Your network may block it, or you’re offline.".into()) }
}

/// The newest version in the Tor Project's answer: numbers and dots only, as it goes in addresses.
fn version(answer: &str) -> Option<String> {
    let answer: Value = serde_json::from_str(answer).ok()?;
    answer["version"].as_str().filter(|v| !v.is_empty() && v.len() < 20 && v.bytes().all(|b| b.is_ascii_digit() || b == b'.')).map(String::from)
}

/// `name`'s SHA-256 in the list the Tor Project publishes beside it.
fn checksum<'a>(list: &'a str, name: &str) -> Option<&'a str> {
    list.lines().filter_map(|l| l.split_once("  ")).find(|(sum, n)| n.trim() == name && sum.len() == 64).map(|(sum, _)| sum)
}

fn latest() -> Result<String, String> {
    version(&text(&format!("https://aus1.torproject.org/torbrowser/update_3/release/download-{PLATFORM}.json"))?).ok_or_else(|| "The Tor Project’s answer made no sense. Try again later.".into())
}

/// Downloads `version` into the folder `name`, checked against its checksum.
fn fetch(version: &str, name: &str, percent: &dyn Fn(u64)) -> Result<(), String> {
    let dir = folder(name).ok_or("Nook has no folder for its data.")?;
    let packed = dir.with_extension("tar.gz");
    let result = (|| {
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| format!("Couldn’t save it: {e}"))?;
        let (from, file) = (format!("https://dist.torproject.org/torbrowser/{version}/"), format!("tor-expert-bundle-{PLATFORM}-{version}.tar.gz"));
        let sums = text(&format!("{from}sha256sums-signed-build.txt"))?;
        let sum = checksum(&sums, &file).ok_or("The Tor Project has no checksum for it, so Nook didn’t use it.")?;
        let mut child = curl()
            .args(["-fsSL", "--proto", "=https", "--connect-timeout", "30", "--speed-limit", "1000", "--speed-time", "30", "--max-filesize", "157286400", "-o"]).arg(&packed).arg(format!("{from}{file}"))
            .spawn().map_err(|e| format!("Couldn’t run curl: {e}"))?;
        let done = loop {
            if let Ok(Some(status)) = child.try_wait() {
                break status.success();
            }
            if CANCEL.load(Relaxed) || QUIT.load(Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(String::new());
            }
            std::thread::sleep(Duration::from_millis(200));
            percent((std::fs::metadata(&packed).map_or(0, |m| m.len()) * 100 / SIZE).min(99));
        };
        let bytes = std::fs::read(&packed).unwrap_or_default();
        if !done || Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect::<String>() != sum {
            return Err("The download didn’t finish, or wasn’t what the Tor Project published. Try again.".to_string());
        }
        // Without what it has for bridges, which is most of it.
        let unpacked = hidden(system("tar")).arg("-xzf").arg(&packed).arg("-C").arg(&dir).args(["--exclude", "*pluggable_transports*", "--exclude", "*gencert*", "tor"]).status();
        if !unpacked.is_ok_and(|s| s.success()) || !dir.join(PROGRAM).is_file() {
            return Err("Couldn’t unpack Tor.".into());
        }
        std::fs::write(dir.join("version"), version).map_err(|e| format!("Couldn’t save it: {e}"))
    })();
    let _ = std::fs::remove_file(&packed);
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    result
}

/// Without a console window.
fn hidden(mut command: Command) -> Command {
    #[cfg(target_os = "windows")]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // CREATE_NO_WINDOW
    command.stdin(Stdio::null());
    command
}

/// Downloads Tor if it isn't here, then `ready` runs (to restart with it). `changed` runs as it gets on.
pub(crate) fn turn_on(changed: impl Fn() + Send + 'static, ready: impl FnOnce() + Send + 'static) {
    if !HERE || !now().is_empty() {
        return;
    }
    CANCEL.store(false, Relaxed);
    *lock(&STATE) = State { now: "getting", ..State::default() };
    changed();
    crate::spawn(move || {
        let result = if have() { Ok(()) } else { latest().and_then(|v| fetch(&v, "app", &|p| told(p, &changed))) };
        let cancelled = CANCEL.load(Relaxed);
        *lock(&STATE) = State { error: result.clone().err().unwrap_or_default(), ..State::default() };
        changed();
        if result.is_ok() && !cancelled {
            ready();
        }
    });
}

pub(crate) fn cancel() {
    CANCEL.store(true, Relaxed);
}

fn told(percent: u64, changed: &impl Fn()) {
    let was = std::mem::replace(&mut lock(&STATE).percent, percent);
    if was != percent {
        changed();
    }
}

/// How far Tor is, in a line of its log.
fn bootstrapped(line: &str) -> Option<u64> {
    line.split_once("Bootstrapped ")?.1.split_once('%')?.0.parse().ok()
}

fn data() -> Option<PathBuf> {
    folder(if store::WEB.get().is_some() { "data-ai" } else { "data" })
}

/// Holds Tor's place until Tor takes it, so no other program can. None: a Tor of ours has it, the last Nook's or another AI's: it
/// has our data locked.
fn hold(port: u16) -> Result<Option<TcpListener>, ()> {
    for _ in 0..30 {
        if let Ok(held) = TcpListener::bind(("127.0.0.1", port)) {
            return Ok(Some(held));
        }
        if data().and_then(|d| File::open(d.join("lock")).ok()).is_some_and(|f| matches!(f.try_lock(), Err(TryLockError::WouldBlock))) {
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(())
}

/// At the start, before the engine: runs Tor for as long as Nook runs, and starts it again whenever it stops. Waits a moment for
/// it to listen; from then on it holds what pages ask until it's connected.
// shortcut: when Tor stops, another program could still take its place in the moment before the next one starts.
pub(crate) fn start(settings: &Settings, changed: impl Fn() + Clone + Send + 'static) {
    if settings.proxy != "nook" || !HERE {
        return;
    }
    lock(&STATE).now = "connecting";
    let port = address().rsplit_once(':').and_then(|(_, p)| p.parse().ok()).unwrap_or(9);
    let Ok(mut held) = hold(port) else {
        TAKEN.store(true, Relaxed);
        lock(&STATE).error = format!("Another program is in Tor’s place on this computer (port {port}), so Nook opens nothing. Close that program, then restart Nook.");
        return;
    };
    let wait = have() && (held.is_some() || store::WEB.get().is_none());
    crate::spawn(move || {
        while !QUIT.load(Relaxed) {
            let result = run(&changed, held.take());
            held = TcpListener::bind(("127.0.0.1", port)).ok();
            if let Err(e) = result {
                *lock(&STATE) = State { now: "connecting", error: e, ..State::default() };
                changed();
                std::thread::sleep(Duration::from_secs(10));
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    });
    for _ in 0..if wait { 50 } else { 0 } {
        if OPEN.load(Relaxed) {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// One life of Tor.
fn run(changed: &(impl Fn() + Clone + Send + 'static), held: Option<TcpListener>) -> Result<(), String> {
    let ai = store::WEB.get().is_some();
    let (app, new) = folder("app").zip(folder("new")).ok_or("Nook has no folder for its data.")?;
    // The newer one this or the last Nook downloaded. Windows won't move one that's running (an AI's): next time then.
    let old = new.with_file_name("old");
    if new.join("version").is_file() && std::fs::rename(&app, &old).is_ok() {
        let _ = std::fs::rename(&new, &app);
        let _ = std::fs::remove_dir_all(&old);
    }
    if !have() {
        *lock(&STATE) = State { now: "getting", ..State::default() };
        changed();
        latest().and_then(|v| fetch(&v, "app", &|p| told(p, changed)))?;
    }
    *lock(&STATE) = State { now: "connecting", ..State::default() };
    changed();
    let data = data().ok_or("Nook has no folder for its data.")?;
    let program = app.join(PROGRAM);
    drop(held);
    let mut tor = hidden(Command::new(&program))
        .current_dir(&app)
        .env("LD_LIBRARY_PATH", program.parent().unwrap_or(&app)) // its own libraries, on Linux
        // Nobody's torrc, and it ends by itself if Nook does without telling it.
        .arg("-f").arg(app.join("no-torrc")).args(["--ignore-missing-torrc", "--defaults-torrc"]).arg(app.join("no-torrc"))
        .args(["--SocksPort", address().trim_start_matches("socks5://"), "--ClientOnly", "1", "--Log", "notice stdout", "--__OwningControllerProcess", &std::process::id().to_string(), "--DataDirectory"]).arg(&data)
        .stdout(Stdio::piped()).stderr(Stdio::null())
        .spawn().map_err(|e| format!("Couldn’t start Tor: {e}"))?;
    let log = tor.stdout.take();
    *lock(&TOR) = Some(tor);
    if QUIT.load(Relaxed) {
        stop(); // Nook closed in between
    }
    let mut error = String::new();
    // As bytes: on Windows, paths in it aren't always UTF-8.
    for line in log.into_iter().flat_map(|l| BufReader::new(l).split(b'\n')).map_while(Result::ok) {
        let line = String::from_utf8_lossy(&line);
        if line.contains("Address already in use") || line.contains("WSAEADDRINUSE") {
            error = "Another program is in Tor’s place on this computer (port 9250), so Tor can’t start.".into();
        }
        if line.contains("Opened Socks listener") {
            OPEN.store(true, Relaxed);
        }
        match bootstrapped(&line) {
            Some(100) => {
                lock(&STATE).now = "on";
                changed();
                ask_ip(changed.clone());
                if !ai {
                    crate::spawn(|| update(&app_version()));
                }
            }
            Some(n) => told(n, changed),
            None => {}
        }
    }
    let ended = lock(&TOR).take(); // on its own line, so nobody waits for the lock while this waits for Tor
    if let Some(mut tor) = ended {
        let _ = tor.wait();
    }
    if error.is_empty() { Ok(()) } else { Err(error) }
}

fn app_version() -> PathBuf {
    folder("app").unwrap_or_default().join("version")
}

/// Once a week, a newer Tor for the next start, through Tor.
fn update(file: &Path) {
    let old = std::fs::metadata(file).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t > CHECK_EVERY);
    let Some(new) = old.then(latest).and_then(Result::ok) else { return };
    if folder("new").is_some_and(|d| std::fs::read_to_string(d.join("version")).is_ok_and(|v| v == new)) {
        return; // waits for the next start
    }
    if std::fs::read_to_string(file).is_ok_and(|v| v == new) {
        let _ = std::fs::write(file, new); // looked at today
    } else if let Err(e) = fetch(&new, "new", &|_| ()) {
        eprintln!("nook: a newer Tor: {e}");
    }
}

/// Asks the Tor Project which address sites see.
pub(crate) fn ask_ip(changed: impl Fn() + Send + 'static) {
    if now() != "on" {
        return;
    }
    crate::spawn(move || {
        let answer: Value = text("https://check.torproject.org/api/ip").ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let ip = answer["IP"].as_str().filter(|ip| answer["IsTor"] == true && ip.parse::<std::net::IpAddr>().is_ok());
        let mut s = lock(&STATE);
        if let Some(ip) = ip.filter(|_| s.now == "on") {
            s.ip = ip.into();
            drop(s);
            changed();
        }
    });
}

/// Tor's process ends; while Nook runs another one starts, which takes other ways and so has another address.
pub(crate) fn stop_process() {
    if let Some(tor) = lock(&TOR).as_mut() {
        let _ = tor.kill();
    }
}

/// Nook closes.
pub(crate) fn stop() {
    QUIT.store(true, Relaxed);
    stop_process();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_tor_and_its_makers_say() {
        assert_eq!(version(r#"{"version":"16.0.4","binary":"x"}"#).as_deref(), Some("16.0.4"));
        for bad in [r#"{"version":"../../evil"}"#, r#"{"version":""}"#, "{}", "<html>"] {
            assert_eq!(version(bad), None, "{bad}");
        }
        let sum = "a".repeat(64);
        let list = format!("{}  other.tar.gz\n{sum}  tor.tar.gz\n", "b".repeat(64));
        assert_eq!(checksum(&list, "tor.tar.gz"), Some(sum.as_str()));
        assert_eq!(checksum(&list, "r.tar.gz"), None);
        assert_eq!(checksum("abc  tor.tar.gz", "tor.tar.gz"), None, "not a whole one");
        assert_eq!(bootstrapped("Jan 01 12:00:00.000 [notice] Bootstrapped 45% (requesting_descriptors): Asking"), Some(45));
        assert_eq!(bootstrapped("Jan 01 12:00:00.000 [notice] Opening Socks listener"), None);
    }
}

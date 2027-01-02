//! The downloads list: kept in downloads.json and shown on nook://downloads.

use crate::*;
use std::{path::Path, sync::Mutex, time::Instant};

#[derive(Default)]
pub(crate) struct Download {
    pub(crate) url: String,
    pub(crate) path: PathBuf,
    /// None while downloading, then whether it succeeded.
    pub(crate) done: Option<bool>,
    pub(crate) time: u64,
    /// You stopped it yourself.
    pub(crate) cancelled: bool,
    /// While it runs: bytes here, all of them (0: the site didn't say), and bytes a second.
    pub(crate) got: u64,
    pub(crate) size: u64,
    pub(crate) speed: u64,
    /// When `got` was last told.
    pub(crate) at: Option<Instant>,
}

/// Nook can stop a download (not on macOS, where wry keeps it to itself, nor does it tell how far it is).
pub(crate) const CAN_CANCEL: bool = cfg!(not(target_os = "macos"));

pub(crate) const MAX_DOWNLOADS: usize = 200;

impl Download {
    /// Newest first, as nook://downloads shows them; `id` is the index in Shared::downloads.
    pub(crate) fn list(all: &[Download]) -> Value {
        let one = |(i, d): (usize, &Download)| {
            let mut v = json!({ "id": i, "name": d.name(), "url": d.url, "done": d.done, "time": d.time, "cancelled": d.cancelled });
            if d.done.is_none() {
                v["cancel"] = CAN_CANCEL.into();
                v["detail"] = d.detail().into();
                v["part"] = d.part().into();
            }
            v
        };
        all.iter().enumerate().rev().map(one).collect()
    }

    /// The engine says how far it is.
    pub(crate) fn progress(&mut self, got: u64, size: u64) {
        if let Some(secs) = self.at.map(|at| at.elapsed().as_secs_f64()).filter(|s| *s > 0.0) {
            let now = (got.saturating_sub(self.got) as f64 / secs) as u64;
            self.speed = if self.speed == 0 { now } else { (self.speed * 2 + now) / 3 }; // steadier than the last second's
        }
        (self.got, self.size, self.at) = (got, size, Some(Instant::now()));
    }

    /// How much of it is here, from 0 to 1, if its size is known.
    fn part(&self) -> Option<f64> {
        (self.size > 0 && self.got <= self.size).then(|| self.got as f64 / self.size as f64)
    }

    /// "12.4 MB of 80.0 MB · 3.1 MB/s · 22 s left"
    pub(crate) fn detail(&self) -> String {
        if self.got == 0 {
            return format!("Downloading from {}…", store::host(&self.url).unwrap_or("the web"));
        }
        let mut text = bytes(self.got);
        if self.part().is_some() {
            text += &format!(" of {}", bytes(self.size));
        }
        if self.speed > 0 {
            text += &format!(" · {}/s", bytes(self.speed));
            if self.part().is_some() {
                text += &match (self.size - self.got).div_ceil(self.speed) {
                    s @ 0..60 => format!(" · {s} s left"),
                    s @ 60..3600 => format!(" · {} min left", s.div_ceil(60)),
                    s => format!(" · {} h left", s.div_ceil(3600)),
                };
            }
        }
        text
    }

    pub(crate) fn name(&self) -> String {
        self.path.file_name().map_or_else(|| self.url.clone(), |n| n.to_string_lossy().into_owned())
    }

    /// The file of download `arg` (its index in the list), if it finished and the file is still there.
    pub(crate) fn finished<'a>(all: &'a [Download], arg: &str) -> Option<&'a std::path::Path> {
        arg.parse::<usize>().ok().and_then(|i| all.get(i)).filter(|d| d.done == Some(true) && d.path.is_file()).map(|d| d.path.as_path())
    }

    /// Kept in downloads.json between runs; ones still running when Nook last closed count as failed.
    pub(crate) fn load() -> Vec<Download> {
        let Some(path) = store::file("downloads.json") else { return Vec::new() };
        let mut all: Vec<Download> = store::read_list(&path)
            .iter()
            .rev()
            .filter_map(|d| {
                Some(Download { url: d["url"].as_str()?.into(), path: d["path"].as_str()?.into(), done: Some(d["done"] == true), time: d["time"].as_u64().unwrap_or(0), cancelled: d["cancelled"] == true, ..Default::default() })
            })
            .collect();
        all.drain(..all.len().saturating_sub(MAX_DOWNLOADS));
        all
    }

    /// Where the engine puts downloads: the folder of the newest one that still exists. shortcut: before any
    /// download it guesses ~/Downloads, which misses a moved or translated folder; ask the system if that matters.
    pub(crate) fn folder(all: &[Download]) -> PathBuf {
        all.iter().rev().find_map(|d| d.path.parent().filter(|p| p.is_dir())).map_or_else(
            || PathBuf::from(std::env::var_os(if cfg!(target_os = "windows") { "USERPROFILE" } else { "HOME" }).unwrap_or_default()).join("Downloads"),
            PathBuf::from,
        )
    }

    pub(crate) fn save(all: &[Download]) {
        if let Some(path) = store::file("downloads.json") {
            let mut list = Download::list(all);
            for (entry, d) in list.as_array_mut().into_iter().flatten().zip(all.iter().rev()) {
                entry["path"] = d.path.to_string_lossy().into_owned().into();
            }
            store::write(&path, &list);
        }
    }
}

/// Like Explorer's sizes: 1024 at a time.
fn bytes(n: u64) -> String {
    let n = n as f64;
    match n {
        ..1024.0 => format!("{n} bytes"),
        ..1_048_576.0 => format!("{:.0} KB", n / 1024.0),
        ..1_073_741_824.0 => format!("{:.1} MB", n / 1_048_576.0),
        _ => format!("{:.2} GB", n / 1_073_741_824.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_in_words() {
        const MB: u64 = 1 << 20;
        let mut d = Download { url: "https://a.com/x".into(), ..Default::default() };
        assert_eq!((d.detail().as_str(), d.part()), ("Downloading from a.com…", None));
        d.progress(20 * MB, 80 * MB);
        assert_eq!((d.detail().as_str(), d.part()), ("20.0 MB of 80.0 MB", Some(0.25)), "no speed yet");
        d.speed = 3 * MB;
        assert_eq!(d.detail(), "20.0 MB of 80.0 MB · 3.0 MB/s · 20 s left");
        d.speed = MB / 2;
        assert_eq!(d.detail(), "20.0 MB of 80.0 MB · 512 KB/s · 2 min left");
        d.size = 0;
        assert_eq!((d.detail().as_str(), d.part()), ("20.0 MB · 512 KB/s", None), "size unknown");
        d.at = Instant::now().checked_sub(Duration::from_secs(2));
        d.progress(24 * MB, 0);
        assert!((MB / 2..2 * MB).contains(&d.speed), "{}", d.speed);
        assert_eq!((bytes(5), bytes(3 << 29)), ("5 bytes".into(), "1.50 GB".into()));
    }

    #[test]
    fn folder_is_where_the_newest_download_went() {
        let tmp = std::env::temp_dir();
        let d = |path: PathBuf| Download { url: String::new(), path, done: Some(true), ..Default::default() };
        let all = [d(tmp.join("a.zip")), d(PathBuf::from("/no/such/dir/b.zip"))];
        assert_eq!(Download::folder(&all), tmp, "skips folders that are gone");
        assert!(Download::folder(&[]).ends_with("Downloads"));
    }

    #[test]
    fn a_finished_download_gets_its_own_name() {
        let dir = std::env::temp_dir().join(format!("nook-finish-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let start = |name: &str| {
            let path = unique(&dir, name.as_ref());
            std::fs::write(part(&path), "new").unwrap();
            Download { url: "u".into(), path, ..Default::default() }
        };
        let mut all = vec![start("a.exe"), start("a.exe")];
        assert_eq!(all[1].path, dir.join("a (1).exe"), "two at once");
        let first = part(&all[0].path);
        running(&mut all, "u", Some(&first)).unwrap().finish(true, false);
        assert_eq!((all[0].done, all[1].done), (Some(true), None));
        assert!(all[0].path == dir.join("a.exe") && all[0].path.is_file() && (first == all[0].path || !first.exists()));
        if cfg!(target_os = "windows") {
            std::fs::write(dir.join("a (1).exe"), "mine").unwrap();
            all[1].finish(true, false);
            assert_eq!(std::fs::read_to_string(dir.join("a (1).exe")).unwrap(), "mine", "never over a file that came meanwhile");
            assert!(all[1].path != dir.join("a (1).exe") && all[1].path.is_file());
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn unique_numbers_taken_names() {
        let dir = std::env::temp_dir().join(format!("nook-unique-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(unique(&dir, "a.zip".as_ref()), dir.join("a.zip"));
        std::fs::write(dir.join("a.zip"), "").unwrap();
        std::fs::write(dir.join("a (1).zip"), "").unwrap();
        assert_eq!(unique(&dir, "a.zip".as_ref()), dir.join("a (2).zip"));
        std::fs::write(dir.join("README"), "").unwrap();
        assert_eq!(unique(&dir, "README".as_ref()), dir.join("README (1)"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// Settings › Downloads, for the handler below, which runs inside the engine where Shared can't be reached:
/// (download_dir, download_ask). Kept up to date by configure().
static PLACE: Mutex<(String, bool)> = Mutex::new((String::new(), false));

pub(crate) fn configure(s: &Settings) {
    *PLACE.lock().unwrap_or_else(|e| e.into_inner()) = (s.download_dir.clone(), s.download_ask);
}

/// The folder downloads go to: the one chosen in Settings, else the engine's (your Downloads folder).
/// shortcut: the default is guessed as ~/Downloads, which misses a moved or translated folder.
pub(crate) fn place(s: &Settings) -> PathBuf {
    if !s.download_dir.is_empty() {
        return PathBuf::from(&s.download_dir);
    }
    PathBuf::from(std::env::var_os(if cfg!(target_os = "windows") { "USERPROFILE" } else { "HOME" }).unwrap_or_default()).join("Downloads")
}

/// What a file is called while it downloads. When a page sends a program (.exe, .msi), WebView2 waits for a "keep this
/// file?" that nothing can answer: the download never ends (watch_end), and what has this name is deleted when Nook closes.
pub(crate) fn part(path: &Path) -> PathBuf {
    if !cfg!(target_os = "windows") {
        return path.into();
    }
    let mut name = path.as_os_str().to_owned();
    name.push(".nookpart");
    name.into()
}

/// Marks a file as from the internet, unless the engine did, so Windows checks a program before it first runs.
#[cfg(target_os = "windows")]
fn mark(path: &Path, url: &str) {
    let mut stream = path.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    if !Path::new(&stream).exists() && is_web(url) {
        let _ = std::fs::write(&stream, format!("[ZoneTransfer]\r\nZoneId=3\r\nHostUrl={}\r\n", url.split(['?', '#', '\r', '\n']).next().unwrap_or("")));
    }
}

#[cfg(target_os = "windows")]
type Running = webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2DownloadOperation;
#[cfg(target_os = "linux")]
type Running = webkit2gtk::Download;

// The engine's side of the downloads that are running, by the file they write to.
#[cfg(not(target_os = "macos"))]
thread_local!(static RUNNING: std::cell::RefCell<Vec<(PathBuf, Running)>> = const { std::cell::RefCell::new(Vec::new()) });

#[cfg(not(target_os = "macos"))]
fn ended(path: &Path) {
    // Dropped only once the list is free again: the engine may call back.
    let _gone = RUNNING.with_borrow_mut(|all| all.iter().position(|r| r.0 == path).map(|i| all.remove(i)));
}

/// Stops the running download of the file `path`; the engine then says it failed. False if it isn't running.
pub(crate) fn cancel(path: &Path) -> bool {
    #[cfg(not(target_os = "macos"))]
    if let Some(running) = RUNNING.with_borrow(|all| all.iter().rfind(|r| r.0 == part(path)).map(|r| r.1.clone())) {
        #[cfg(target_os = "windows")]
        // SAFETY: a COM call on the download WebView2 gave us, on its thread.
        return unsafe { running.Cancel() }.is_ok();
        #[cfg(target_os = "linux")]
        {
            webkit2gtk::DownloadExt::cancel(&running);
            return true;
        }
    }
    let _ = path;
    false
}

/// Tells how far the downloads of the engine context `view` is in are, and which failed (wry doesn't say of which file).
/// Once per context: it's for all its webviews.
#[cfg(target_os = "linux")]
pub(crate) fn watch_end(view: &WebView, proxy: &EventLoopProxy<Msg>) {
    use gtk::prelude::WidgetExt;
    use webkit2gtk::{DownloadExt, URIRequestExt, URIResponseExt, WebContextExt, WebViewExt};
    use wry::WebViewExtUnix;
    let Some(context) = WebViewExt::context(&view.webview()) else { return };
    let proxy = proxy.clone();
    context.connect_download_started(move |_, download| {
        let place = |d: &webkit2gtk::Download| d.destination().map(|p| PathBuf::from(p.as_str()));
        // The tab it came from (build_view names its webview), which then has nothing more to do (see downloads()).
        let tab = download.web_view().and_then(|v| v.widget_name().parse::<u32>().ok());
        let (proxy2, proxy3) = (proxy.clone(), proxy.clone());
        let fetched = move |proxy: &EventLoopProxy<Msg>| tab.map(|tab| proxy.send_event(Msg::Fetched(tab)));
        let (last, told) = (std::cell::Cell::new(None::<Instant>), proxy.clone());
        download.connect_received_data(move |d, _| {
            if last.get().is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
                return;
            }
            last.set(Some(Instant::now()));
            if let Some(path) = place(d) {
                let size = d.response().map_or(0, |r| r.content_length());
                let _ = told.send_event(Msg::DownloadProgress(path, d.received_data_length(), size));
            }
        });
        download.connect_created_destination(move |d, _| {
            // A private tab's context, and its downloads, end with it.
            if d.web_view().and_then(|v| WebViewExt::context(&v)).is_some_and(|c| !c.is_ephemeral()) {
                fetched(&proxy2);
            }
            if let Some(path) = place(d) {
                RUNNING.with_borrow_mut(|all| all.push((path, d.clone())));
            }
        });
        let failed = proxy.clone();
        download.connect_failed(move |d, _| {
            if let (Some(path), url) = (place(d), d.request().and_then(|r| r.uri()).unwrap_or_default()) {
                let _ = failed.send_event(Msg::DownloadDone(url.into(), Some(path), false));
            }
        });
        download.connect_finished(move |d| {
            fetched(&proxy3);
            if let Some(path) = place(d) {
                ended(&path);
            }
        });
    });
}

/// Tells how far each download of `view` is and whether it failed, and reports it as done once its file is all there, for
/// those whose end WebView2 never tells (part). When it does tell, that comes first, and this changes nothing.
#[cfg(target_os = "windows")]
pub(crate) fn watch_end(view: &WebView, proxy: &EventLoopProxy<Msg>) {
    use std::sync::{Arc, atomic::{AtomicI64, Ordering::Relaxed}};
    use webview2_com::{BytesReceivedChangedEventHandler, DownloadStartingEventHandler, Microsoft::Web::WebView2::Win32::*, StateChangedEventHandler, take_pwstr};
    use windows::core::{BOOL, Interface, PWSTR};
    use wry::WebViewExtWindows;
    let proxy = proxy.clone();
    let starting = DownloadStartingEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        // Its size (0: the site didn't say), or ENDED. The engine trying again is a new download.
        const ENDED: i64 = -1;
        let size = Arc::new(AtomicI64::new(0));
        // SAFETY: COM calls on the events WebView2 is raising, on its thread; take_pwstr frees the texts.
        let (url, path) = unsafe {
            let mut cancelled = BOOL(0);
            args.Cancel(&mut cancelled)?;
            if cancelled.as_bool() {
                return Ok(());
            }
            let download = args.DownloadOperation()?;
            let (mut url, mut path, mut total) = (PWSTR::null(), PWSTR::null(), 0);
            download.Uri(&mut url)?;
            args.ResultFilePath(&mut path)?;
            download.TotalBytesToReceive(&mut total)?;
            size.store(total.max(0), Relaxed);
            let size2 = size.clone();
            let received = BytesReceivedChangedEventHandler::create(Box::new(move |download, _| {
                let Some(download) = download else { return Ok(()) };
                let (mut total, mut why) = (0, COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NONE);
                download.TotalBytesToReceive(&mut total)?;
                download.InterruptReason(&mut why)?;
                size2.store(if why == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NONE { total.max(0) } else { ENDED }, Relaxed);
                Ok(())
            }));
            download.add_BytesReceivedChanged(&received, &mut Default::default())?;
            let (url, path) = (take_pwstr(url), PathBuf::from(take_pwstr(path)));
            // Kept until it ends, to cancel it; and without anyone holding it, WebView2 doesn't tell that it failed.
            RUNNING.with_borrow_mut(|all| all.push((path.clone(), download.clone())));
            let (size2, proxy, url2, path2) = (size.clone(), proxy.clone(), url.clone(), path.clone());
            let changed = StateChangedEventHandler::create(Box::new(move |download, _| {
                let mut state = COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
                download.map_or(Ok(()), |d| d.State(&mut state))?;
                if state != COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS {
                    size2.store(ENDED, Relaxed);
                    ended(&path2);
                    if state == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED {
                        let _ = proxy.send_event(Msg::DownloadDone(url2.clone(), Some(path2.clone()), false));
                    }
                }
                Ok(())
            }));
            download.add_StateChanged(&changed, &mut Default::default())?;
            (url, path)
        };
        let proxy = proxy.clone();
        crate::spawn(move || {
            let (mut before, mut missing) = (0, 0);
            while missing < 10 {
                std::thread::sleep(Duration::from_secs(1));
                let (size, now) = (size.load(Relaxed), std::fs::metadata(&path).map_or(0, |m| m.len()));
                if size == ENDED {
                    return;
                }
                missing = if path.exists() { 0 } else { missing + 1 };
                // The engine lets no one else write while it does.
                if now > 0 && now == before && (size == 0 || now == size as u64) && std::fs::OpenOptions::new().write(true).open(&path).is_ok() {
                    let _ = proxy.send_event(Msg::DownloadDone(url, Some(path), true));
                    return;
                }
                before = now;
                let _ = proxy.send_event(Msg::DownloadProgress(path.clone(), now, size.max(0) as u64));
            }
        });
        Ok(())
    }));
    // SAFETY: COM calls on a live webview, on the UI thread that owns it.
    let _ = unsafe { view.webview().cast::<ICoreWebView2_4>().and_then(|v| v.add_DownloadStarting(&starting, &mut Default::default())) };
}

/// The running download the engine calls `url`, or `path` once it's there.
pub(crate) fn running<'a>(all: &'a mut [Download], url: &str, path: Option<&Path>) -> Option<&'a mut Download> {
    all.iter_mut().rev().find(|d| d.done.is_none() && path.map_or(d.url == url, |p| p == part(&d.path)))
}

impl Download {
    /// It ended: gives the file its own name. `replace`: you picked that name yourself, so a file that has it goes.
    pub(crate) fn finish(&mut self, ok: bool, replace: bool) {
        let part = part(&self.path);
        if ok && part != self.path {
            if let (true, Some(dir), Some(name)) = (!replace && self.path.exists(), self.path.parent(), self.path.file_name()) {
                self.path = unique(dir, name); // another file may have taken it meanwhile
            }
            if std::fs::rename(&part, &self.path).is_err() {
                self.path = part; // in use or not allowed: where the file is
            }
            #[cfg(target_os = "windows")]
            mark(&self.path, &self.url);
        }
        self.cancelled &= !ok;
        self.done = Some(ok);
    }
}

/// `name` in `dir`, numbered like the engines do ("a (1).zip") when a file already has it, or will.
pub(crate) fn unique(dir: &Path, name: &std::ffi::OsStr) -> PathBuf {
    let name = Path::new(name);
    let (stem, ext) = (name.file_stem().unwrap_or_default().to_string_lossy(), name.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default());
    (0..).map(|n| if n == 0 { dir.join(name) } else { dir.join(format!("{stem} ({n}){ext}")) }).find(|p| !p.exists() && !part(p).exists()).unwrap_or_default()
}

/// Reports downloads to Nook, and sends them where Settings › Downloads says. Every webview gets this, not just
/// pages: wry otherwise gives each one a default handler, and on Linux the first one registered on the shared engine
/// context handles every download.
/// `tab`: the tab it's the page of, which closes if it was only opened for a download (Msg::Fetched).
pub(crate) fn downloads<'a>(builder: WebViewBuilder<'a>, proxy: &EventLoopProxy<Msg>, tab: Option<u32>) -> WebViewBuilder<'a> {
    let (started, done) = (proxy.clone(), proxy.clone());
    let fetched = move |proxy: &EventLoopProxy<Msg>| tab.map(|tab| proxy.send_event(Msg::Fetched(tab)));
    builder
        .with_download_started_handler(move |url, path| {
            let (dir, ask) = PLACE.lock().unwrap_or_else(|e| e.into_inner()).clone();
            // A chosen folder that's gone (an unplugged drive) leaves the engine's.
            if let Some(name) = path.file_name().filter(|_| !dir.is_empty() && Path::new(&dir).is_dir()) {
                *path = unique(Path::new(&dir), name);
            } else if let (true, Some(dir), Some(name)) = (cfg!(target_os = "windows"), path.parent(), path.file_name()) {
                *path = unique(dir, name); // the engine doesn't know the names of those still downloading
            }
            let chosen = if ask { save_dialog(path) } else { Some(path.clone()) };
            // On macOS a download may need its webview to the end; on Linux this is for all tabs, and watch_end knows which.
            if cfg!(target_os = "windows") || (cfg!(target_os = "macos") && chosen.is_none()) {
                fetched(&started);
            }
            match chosen {
                Some(chosen) => *path = chosen,
                None => return false, // cancelled: no download
            }
            let own = std::mem::replace(path, part(path));
            started.send_event(Msg::DownloadStarted(url, own)).is_ok()
        })
        .with_download_completed_handler(move |url, path, ok| {
            if cfg!(target_os = "macos") {
                fetched(&done);
            }
            // One that failed comes without its file, which could be another one from the same address: watch_end says which.
            if ok || cfg!(target_os = "macos") {
                let _ = done.send_event(Msg::DownloadDone(url, path, ok));
            }
        })
}

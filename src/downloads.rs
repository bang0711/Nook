//! The downloads list: kept in downloads.json and shown on nook://downloads.

use crate::*;
use std::{path::Path, sync::Mutex};

pub(crate) struct Download {
    pub(crate) url: String,
    pub(crate) path: PathBuf,
    /// None while downloading, then whether it succeeded.
    pub(crate) done: Option<bool>,
    pub(crate) time: u64,
}

pub(crate) const MAX_DOWNLOADS: usize = 200;

impl Download {
    /// Newest first, as nook://downloads shows them; `id` is the index in Shared::downloads.
    pub(crate) fn list(all: &[Download]) -> Value {
        all.iter().enumerate().rev().map(|(i, d)| json!({ "id": i, "name": d.name(), "url": d.url, "done": d.done, "time": d.time })).collect()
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
                Some(Download { url: d["url"].as_str()?.into(), path: d["path"].as_str()?.into(), done: Some(d["done"] == true), time: d["time"].as_u64().unwrap_or(0) })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_is_where_the_newest_download_went() {
        let tmp = std::env::temp_dir();
        let d = |path: PathBuf| Download { url: String::new(), path, done: Some(true), time: 0 };
        let all = [d(tmp.join("a.zip")), d(PathBuf::from("/no/such/dir/b.zip"))];
        assert_eq!(Download::folder(&all), tmp, "skips folders that are gone");
        assert!(Download::folder(&[]).ends_with("Downloads"));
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

/// `name` in `dir`, numbered like the engines do ("a (1).zip") when a file already has it.
fn unique(dir: &Path, name: &std::ffi::OsStr) -> PathBuf {
    let name = Path::new(name);
    let (stem, ext) = (name.file_stem().unwrap_or_default().to_string_lossy(), name.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default());
    (0..).map(|n| if n == 0 { dir.join(name) } else { dir.join(format!("{stem} ({n}){ext}")) }).find(|p| !p.exists()).unwrap_or_default()
}

/// Reports downloads to Nook, and sends them where Settings › Downloads says. Every webview gets this, not just
/// pages: wry otherwise gives each one a default handler, and on Linux the first one registered on the shared engine
/// context handles every download.
pub(crate) fn downloads<'a>(builder: WebViewBuilder<'a>, proxy: &EventLoopProxy<Msg>) -> WebViewBuilder<'a> {
    let (started, done) = (proxy.clone(), proxy.clone());
    builder
        .with_download_started_handler(move |url, path| {
            let (dir, ask) = PLACE.lock().unwrap_or_else(|e| e.into_inner()).clone();
            // A chosen folder that's gone (an unplugged drive) leaves the engine's.
            if let Some(name) = path.file_name().filter(|_| !dir.is_empty() && Path::new(&dir).is_dir()) {
                *path = unique(Path::new(&dir), name);
            }
            if ask {
                match save_dialog(path) {
                    Some(chosen) => *path = chosen,
                    None => return false, // cancelled: no download
                }
            }
            started.send_event(Msg::DownloadStarted(url, path.clone())).is_ok()
        })
        .with_download_completed_handler(move |url, path, ok| drop(done.send_event(Msg::DownloadDone(url, path, ok))))
}

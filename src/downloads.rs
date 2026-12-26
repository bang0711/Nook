//! The downloads list: kept in downloads.json and shown on nook://downloads.

use crate::*;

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
}

/// Reports downloads to Nook. Every webview gets this, not just pages: wry otherwise gives each one a default
/// handler, and on Linux the first one registered on the shared engine context handles every download.
pub(crate) fn downloads<'a>(builder: WebViewBuilder<'a>, proxy: &EventLoopProxy<Msg>) -> WebViewBuilder<'a> {
    let (started, done) = (proxy.clone(), proxy.clone());
    builder
        .with_download_started_handler(move |url, path| started.send_event(Msg::DownloadStarted(url, path.clone())).is_ok())
        .with_download_completed_handler(move |url, path, ok| drop(done.send_event(Msg::DownloadDone(url, path, ok))))
}

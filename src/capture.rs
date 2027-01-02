//! Screenshots, "Copy image" and screen recordings (Windows). All three happen in nook://capture, in a view of its own that's there
//! only meanwhile: the toolbar's page may neither record nor put pictures on the clipboard.

use crate::*;
use std::{fs::File, io::{Read, Seek, SeekFrom, Write}, path::Path};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;
use wry::WebViewExtWindows;

pub(crate) enum Event {
    /// What nook://capture says: the one recording (true), or the one with a picture.
    Said(bool, String),
    /// The page's picture (base64 PNG), of all of it (true) or what's on screen; empty if there's none.
    Picture(bool, String),
    /// An image of the page to copy: what the page that does it runs, or None if it couldn't be had.
    Image(Option<String>),
}

/// A view with nook://capture (scripts/capture.js), and what it runs once it's ready.
pub(crate) struct Capture {
    view: WebView,
    run: String,
    pub(crate) spot: Spot,
}

/// Which tab's page is on screen, and where: its id, left and width, top, and the window's size.
type Spot = (u32, (u32, u32), u32, (u32, u32));

impl Capture {
    /// As if you had clicked there, which recording and the clipboard want.
    fn start(&self) {
        tell_engine(&self.view.webview(), "", "Runtime.evaluate", &json!({ "expression": self.run, "userGesture": true }));
    }
}

/// The recording going on. However it ends (its window closes, say), what's there by then stays, as its file.
pub(crate) struct Recording {
    page: Capture,
    /// The file it writes, and the name it gets in the end.
    file: Option<(File, PathBuf)>,
    /// How long it is by now, in milliseconds.
    ms: u64,
}

impl Recording {
    fn finish(&mut self) -> Option<PathBuf> {
        let (file, path) = self.file.take()?;
        drop(file);
        finish(&path, self.ms)
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        self.finish();
    }
}

/// Gives a recording its length and its own name; another file may have that by now.
fn finish(path: &Path, ms: u64) -> Option<PathBuf> {
    if let Err(e) = lengthen(&downloads::part(path), ms) {
        eprintln!("nook: a recording doesn't say how long it is: {e}");
    }
    let to = if path.exists() { downloads::unique(path.parent()?, path.file_name()?) } else { path.into() };
    std::fs::rename(downloads::part(path), &to).ok().map(|_| to)
}

/// Says how long an MP4 is, which the engine doesn't know as it starts writing one: without it Windows shows no length.
fn lengthen(file: &Path, ms: u64) -> std::io::Result<()> {
    let mut file = File::options().read(true).write(true).open(file)?;
    let mut head = Vec::new();
    (&mut file).take(4096).read_to_end(&mut head)?;
    // "mvhd", 1 (its version: long numbers), then two times of 8 bytes, units a second in 4 and the length in 8.
    let Some(at) = head.windows(5).position(|b| b == b"mvhd\x01").map(|i| i + 24).filter(|at| at + 12 <= head.len()) else { return Ok(()) };
    let units = u32::from_be_bytes(head[at..at + 4].try_into().expect("4 bytes"));
    file.seek(SeekFrom::Start(at as u64 + 4))?;
    file.write_all(&(ms * u64::from(units) / 1000).to_be_bytes())
}

/// The page's picture, without the round corners Nook draws on it.
fn photograph(page: ICoreWebView2, whole: bool, zoom: f64, done: impl FnOnce(String) + 'static) {
    const CORNERS: &str = "document.querySelector('nook-corners')?.style.setProperty('display', ";
    // shortcut: 16384 pixels down at most, which is as far as the engine draws in one go; take it in pieces if someone needs more.
    let look = format!("{CORNERS}'none', 'important'); [document.scrollingElement?.scrollWidth, Math.min(document.scrollingElement?.scrollHeight, 16384 / devicePixelRatio)]");
    ask_core(&page.clone(), "Runtime.evaluate", &json!({ "expression": look, "returnByValue": true }), move |size| {
        let size = size.map(|v| v["result"]["value"].clone()).unwrap_or_default();
        let mut how = json!({ "format": "png" });
        if let (true, Some(w), Some(h)) = (whole, size[0].as_f64(), size[1].as_f64()) {
            how["captureBeyondViewport"] = true.into();
            how["clip"] = json!({ "x": 0, "y": 0, "width": w, "height": h, "scale": zoom }); // the screen's own scale is in it already
        }
        ask_core(&page.clone(), "Page.captureScreenshot", &how, move |picture| {
            tell_engine(&page, "", "Runtime.evaluate", &json!({ "expression": format!("{CORNERS}'block', 'important')") }));
            done(picture.ok().and_then(|p| p["data"].as_str().map(str::to_string)).unwrap_or_default());
        });
    });
}

/// Gets an image as the page has it, whichever site it's from, as the script that copies it.
fn image(page: ICoreWebView2, url: String, done: impl FnOnce(Option<String>) + 'static) {
    ask_core(&page.clone(), "Page.getResourceTree", &json!({}), move |tree| {
        let frame = tree.map(|t| t["frameTree"]["frame"]["id"].clone()).unwrap_or_default();
        let ask = json!({ "frameId": frame, "url": url, "options": { "disableCache": false, "includeCredentials": true } });
        ask_core(&page.clone(), "Network.loadNetworkResource", &ask, move |got| {
            let got = got.map(|g| g["resource"].clone()).unwrap_or_default();
            let (true, Some(stream)) = (got["success"] == true, got["stream"].as_str()) else { return done(None) };
            let kind = got["headers"].as_object().into_iter().flatten().find(|(k, _)| k.eq_ignore_ascii_case("content-type")).map(|(_, v)| v.clone());
            read(page, stream.to_string(), Vec::new(), move |parts| done(parts.map(|p| format!("copyImage({}, {})", json!(kind), json!(p)))));
        });
    });
}

/// The rest of what the engine loaded, in base64 pieces.
fn read(page: ICoreWebView2, stream: String, mut parts: Vec<String>, done: impl FnOnce(Option<Vec<String>>) + 'static) {
    const PIECE: usize = 4 << 20;
    ask_core(&page.clone(), "IO.read", &json!({ "handle": stream, "size": PIECE }), move |piece| {
        let text = piece.as_ref().ok().and_then(|p| Some((p["data"].as_str()?, p["base64Encoded"] == true, p["eof"] == true)));
        let Some((data, packed, end)) = text.filter(|_| parts.len() < 25) else { // 100 MB
            tell_engine(&page, "", "IO.close", &json!({ "handle": stream }));
            return done(None);
        };
        parts.push(if packed { data.to_string() } else { store::base64(data.as_bytes()) });
        if !end {
            return read(page, stream, parts, done);
        }
        tell_engine(&page, "", "IO.close", &json!({ "handle": stream }));
        done(Some(parts));
    });
}

impl Win {
    pub(crate) fn spot(&self) -> Spot {
        (self.tabs[self.active].id, self.page_span(), self.page_top(), self.host.size())
    }

    /// Starts nook://capture, still out of sight.
    fn capture(&self, s: &mut Shared, recording: bool, run: String) -> wry::Result<Capture> {
        let (id, proxy, (w, h)) = (self.id(), s.proxy.clone(), self.host.size());
        pages::ACCENT.lock().unwrap_or_else(|e| e.into_inner()).replace_range(.., self.accent(s));
        let url = page("capture");
        let view = self.host.build(
            window::apart(WebViewBuilder::new_with_web_context(&mut s.context), self.private)
                .with_bounds(parked(w, h))
                .with_focused(false)
                .with_background_color(self.backdrop(&url))
                // You turned the microphone on for this recording.
                .with_permission_handler(move |kind| if recording && matches!(kind, wry::PermissionKind::Microphone) { wry::PermissionResponse::Allow } else { wry::PermissionResponse::Deny })
                .with_navigation_handler(|url| internal(&url) == Some("capture") || url == "about:blank")
                .with_ipc_handler(move |req| drop(proxy.send_event(Msg::Capture(id, Event::Said(recording, req.into_body()))))),
        )?;
        serve_pages(&view);
        view.load_url(&url)?;
        self.overlay.get().into_iter().for_each(|o| stack_under(&view, o));
        Ok(Capture { view, run, spot: self.spot() })
    }

    fn photograph(&self, s: &Shared, whole: bool) {
        let (Some(view), id, proxy) = (self.active_view(), self.id(), s.proxy.clone()) else { return };
        photograph(view.webview(), whole, self.tabs[self.active].zoom, move |picture| drop(proxy.send_event(Msg::Capture(id, Event::Picture(whole, picture)))));
    }

    /// Says why something here didn't work, where the ⋯ menu opens.
    fn sorry(&mut self, why: &str) -> wry::Result<()> {
        let x = self.host.size().0.saturating_sub(GAP + 340);
        self.menu(Overlay::Menu, json!({ "title": "That didn’t work", "close": true, "items": [], "empty": why, "origin": "top right" }), x, self.rows() - 6, 340)
    }

    /// "Record screen" in the ⋯ menu. What of the screen, and the computer's sound with it, the engine asks.
    fn record_menu(&mut self, update: bool) -> wry::Result<()> {
        let items = json!([
            { "icon": "microphone", "label": "With your microphone", "on": self.record_mic, "cmd": "record-mic" },
            { "sep": true },
            { "icon": "camera", "label": "Choose what to record…", "cmd": "record-start" },
        ]);
        let x = self.host.size().0.saturating_sub(GAP + 260);
        self.menu(Overlay::Menu, json!({ "title": "Record screen", "close": true, "items": items, "origin": "top right", "update": update }), x, self.rows() - 6, 260)
    }
}

impl App {
    pub(crate) fn capture_command(&mut self, w: usize, cmd: &str, arg: &str) -> wry::Result<bool> {
        let win = &mut self.wins[w];
        match cmd {
            "screenshot" => {
                win.close_menu()?;
                if win.shot.is_none() {
                    win.photograph(&self.s, false);
                }
            }
            "copy-image" => {
                win.close_menu()?;
                if let Some((kind, data)) = arg.strip_prefix("data:").and_then(|a| a.split_once(";base64,")) {
                    let id = win.id();
                    self.capture_event(id, Event::Image(Some(format!("copyImage({}, {})", json!(kind), json!([data])))))?;
                    return Ok(true);
                }
                if let Some(view) = win.active_view().filter(|_| is_web(arg)) {
                    let (id, proxy) = (win.id(), self.s.proxy.clone());
                    image(view.webview(), arg.to_string(), move |run| drop(proxy.send_event(Msg::Capture(id, Event::Image(run)))));
                }
            }
            "record" if win.recording.is_some() => {
                win.close_menu()?;
                self.record_tell(w, "end()");
            }
            "record" => win.record_menu(false)?,
            "record-mic" => {
                win.record_mic = !win.record_mic;
                win.record_menu(true)?;
            }
            "record-start" => {
                win.close_menu()?;
                if win.recording.is_none() {
                    let page = win.capture(&mut self.s, true, format!("record({})", win.record_mic))?;
                    win.recording = Some(Recording { page, file: None, ms: 0 });
                }
            }
            "record-pause" => self.record_tell(w, "pause()"),
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn record_tell(&self, w: usize, script: &str) {
        if let Some(r) = &self.wins[w].recording {
            let _ = r.page.view.evaluate_script(script);
        }
    }

    pub(crate) fn capture_event(&mut self, id: WindowId, event: Event) -> wry::Result<()> {
        let Some(w) = self.win_index(id) else { return Ok(()) };
        let win = &mut self.wins[w];
        let (recording, said) = match event {
            Event::Picture(whole, picture) => {
                let run = format!("shot('data:image/png;base64,{picture}', {whole})");
                match &win.shot {
                    _ if picture.is_empty() => win.sorry("This page can’t be captured right now.")?,
                    Some(shot) => shot.view.evaluate_script(&run)?,
                    None if whole => {} // closed meanwhile
                    None => win.shot = Some(win.capture(&mut self.s, false, run)?),
                }
                return Ok(());
            }
            Event::Image(None) => return win.sorry("This image couldn’t be copied."),
            Event::Image(Some(run)) => {
                let shot = win.capture(&mut self.s, false, run)?;
                shot.view.focus()?; // the clipboard takes pictures only from what has the keyboard
                win.shot = Some(shot);
                return Ok(());
            }
            Event::Said(recording, said) => (recording, said),
        };
        let Some(said) = said.strip_prefix(key()) else { return Ok(()) };
        let (cmd, arg) = said.split_once(':').unwrap_or((said, ""));
        if recording {
            return self.recorder_said(w, cmd, arg);
        }
        let Some(shot) = &win.shot else { return Ok(()) };
        match cmd {
            "ready" => shot.start(),
            "shown" => {
                let ((x, wide), top, tall) = (win.page_span(), win.page_top(), win.host.size().1);
                let below = if win.full { 0 } else { GAP } + top - win.top(); // as much as above it, for a peek
                win.set_page_bounds(&shot.view, rect(x, top, wide, tall.saturating_sub(top + below)))?;
                shot.view.focus()?;
            }
            "whole" => win.photograph(&self.s, true),
            "close" | "failed" | "save" => {
                win.shot = None;
                win.to_page()?;
                if cmd == "failed" {
                    win.sorry("This image couldn’t be copied.")?;
                } else if let Some((name, picture)) = arg.split_once(',').filter(|_| cmd == "save") {
                    let path = self.place(name);
                    match store::unbase64(picture).ok_or(std::io::ErrorKind::InvalidData.into()).and_then(|bytes| std::fs::write(&path, bytes)) {
                        Ok(()) => self.keep(w, path)?,
                        Err(e) => self.wins[w].sorry(&format!("It couldn’t be saved: {e}"))?,
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn recorder_said(&mut self, w: usize, cmd: &str, arg: &str) -> wry::Result<()> {
        let path = self.place(if cmd == "part" { arg.split_once(',').map_or("", |a| a.0) } else { "" });
        let win = &mut self.wins[w];
        let ((x, wide), top) = (win.page_span(), win.page_top());
        let Some(r) = &mut win.recording else { return Ok(()) };
        match cmd {
            // The engine's question is drawn in the view that asks, so that's over the page until it's answered.
            "ready" => {
                const ASK: (u32, u32) = (608, 538); // as large as the question
                let (w, h) = (ASK.0.min(wide), ASK.1.min(win.host.size().1.saturating_sub(top)));
                r.page.view.set_bounds(rect(x + (wide - w) / 2, top, w, h))?;
                round_corners(&r.page.view, &[(0, 0, w, h)], win.host.window.scale_factor());
                r.page.view.focus()?;
                r.page.start();
            }
            "chosen" => {
                let (w, h) = win.host.size();
                r.page.view.set_bounds(parked(w, h))?;
                win.to_page()?;
            }
            // Written as it comes, so an hour of it takes no memory and a crash leaves what there was.
            "part" => {
                let Some(bytes) = arg.split_once(',').and_then(|a| store::unbase64(a.1)) else { return Ok(()) };
                if r.file.is_none() {
                    r.file = File::create(downloads::part(&path)).ok().map(|f| (f, path));
                }
                if !r.file.as_mut().is_some_and(|f| f.0.write_all(&bytes).is_ok()) {
                    self.recorded(w)?;
                    return self.wins[w].sorry("The recording can’t be written there. Is the disk full?");
                }
            }
            "at" => {
                let at = serde_json::from_str::<Value>(arg).unwrap_or_default();
                r.ms = at["ms"].as_u64().unwrap_or(r.ms);
                win.bar.evaluate_script(&format!("recording({at})"))?;
            }
            "end" => {
                self.recorded(w)?;
                if !arg.is_empty() {
                    self.wins[w].sorry(arg)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn recorded(&mut self, w: usize) -> wry::Result<()> {
        let made = self.wins[w].recording.take().and_then(|mut r| r.finish());
        self.wins[w].bar.evaluate_script("recording(null)")?;
        made.map_or(Ok(()), |path| self.keep(w, path))
    }

    /// Where a new file called `name` goes: with the downloads.
    fn place(&self, name: &str) -> PathBuf {
        let dir = downloads::place(&self.s.settings);
        let _ = std::fs::create_dir_all(&dir);
        downloads::unique(&dir, Path::new(name).file_name().unwrap_or_default())
    }

    /// A file made here joins the downloads, after asking where it goes if Settings say so.
    fn keep(&mut self, w: usize, mut path: PathBuf) -> wry::Result<()> {
        if self.s.settings.download_ask && let Some(to) = save_dialog(&path).filter(|to| *to != path) {
            if std::fs::rename(&path, &to).is_ok() || std::fs::copy(&path, &to).and_then(|_| std::fs::remove_file(&path)).is_ok() { // copied to another drive
                path = to;
            }
        }
        self.s.downloads.push(Download { path, done: Some(true), time: store::now_secs(), ..Default::default() });
        let extra = self.s.downloads.len().saturating_sub(downloads::MAX_DOWNLOADS);
        self.s.downloads.drain(..extra);
        self.downloads_changed()?;
        if self.s.settings.download_show && self.wins[w].overlay_mode != Overlay::Menu {
            self.wins[w].downloads_menu(&self.s, false)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_gets_its_name_and_never_anothers() {
        let dir = std::env::temp_dir().join(format!("nook-rec-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Recording.mp4");
        std::fs::write(downloads::part(&path), "one").unwrap();
        assert_eq!(finish(&path, 0), Some(path.clone()));
        std::fs::write(downloads::part(&path), "two").unwrap();
        assert_eq!(finish(&path, 0), Some(dir.join("Recording (1).mp4")));
        assert_eq!((std::fs::read_to_string(&path).unwrap(), std::fs::read_to_string(dir.join("Recording (1).mp4")).unwrap()), ("one".into(), "two".into()));
        assert_eq!(finish(&path, 0), None, "nothing was written");
        // ftyp, then moov with its mvhd first: version 1, 600 units a second, no length.
        let mvhd = [&b"\0\0\0\x08ftyp\0\0\x04\0moov\0\0\0\x78mvhd\x01\0\0\0"[..], &[9; 16], &600u32.to_be_bytes(), &[0; 8], b"rest"].concat();
        std::fs::write(&path, &mvhd).unwrap();
        lengthen(&path, 2500).unwrap();
        let mut want = mvhd.clone();
        let at = want.len() - 12;
        want[at..at + 8].copy_from_slice(&1500u64.to_be_bytes());
        assert_eq!(std::fs::read(&path).unwrap(), want);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

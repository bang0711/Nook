//! Sites as apps: "Install as an app" in the menu gives a site its own entry in the Start menu (Linux: the applications
//! menu) and a window of its own, without tabs, with its name and icon on the taskbar. What would open a tab there opens in
//! one of Nook's other windows (Msg::Elsewhere). They're listed in apps.json, their icons are in the folder apps.
//! shortcut: not on macOS, where an app is a folder with a program in it that has to be signed.

use crate::*;
use std::path::Path;

/// What an app's shortcut starts Nook with, followed by the app's id.
pub(crate) const ARG: &str = "--app=";
/// The folder in the Start menu: apps from elsewhere may have the same name.
#[cfg(target_os = "windows")]
const FOLDER: &str = "Nook apps";
const ICON: &str = if cfg!(target_os = "windows") { "ico" } else { "png" };

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WebApp {
    pub(crate) id: String,
    pub(crate) name: String,
    /// Where it starts.
    url: String,
}

/// Up to the last "/" of its path: what's under that is the app's too.
fn scope(url: &str) -> &str {
    let path = &url[..url.find(['?', '#']).unwrap_or(url.len())];
    path.rfind('/').map_or(path, |i| &path[..=i])
}

/// A site's own name, fit for a file's.
fn clean(name: &str) -> String {
    let name: String = name.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { ' ' } else { c }).collect();
    name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect::<String>().trim_matches([' ', '.']).to_string()
}

impl WebApp {
    fn read(v: &Value) -> Option<WebApp> {
        let text = |key: &str| v[key].as_str().filter(|t| !t.is_empty()).map(String::from);
        Some(WebApp { id: text("id").filter(|id| id.bytes().all(|b| b.is_ascii_hexdigit()))?, name: text("name")?, url: text("url").filter(|u| is_web(u))? })
    }

    fn all() -> Vec<WebApp> {
        store::saved_list("apps.json").iter().filter_map(WebApp::read).collect()
    }

    fn save(all: &[WebApp]) {
        if let Some(path) = store::file("apps.json") {
            store::write(&path, &all.iter().map(|a| json!({ "id": a.id, "name": a.name, "url": a.url })).collect());
        }
    }

    /// The one page `url` belongs to.
    pub(crate) fn of(url: &str) -> Option<WebApp> {
        WebApp::all().into_iter().find(|a| url.starts_with(scope(&a.url)))
    }

    /// What js/app.js found out about the site at `page`. Any page can answer that, so: only its own address, and another
    /// name than the apps there are.
    fn found(page: &str, answer: &Value, all: &[WebApp]) -> Option<WebApp> {
        let (origin, host) = (store::origin(page)?, store::host(page)?.trim_start_matches("www."));
        let url = answer["url"].as_str().filter(|u| u.starts_with(&origin) && u.len() < 1000).map_or(origin.clone(), String::from);
        if let Some(known) = all.iter().find(|a| a.url == url) {
            return Some(known.clone());
        }
        let mut name = clean(answer["name"].as_str().unwrap_or(""));
        if name.is_empty() || all.iter().any(|a| a.name.eq_ignore_ascii_case(&name)) {
            name = clean(&if name.is_empty() { host.to_string() } else { format!("{name} ({host})") });
        }
        Some(WebApp { id: format!("{:x}", shields::random()), name, url })
    }

    /// What the address field says in its window: the page's title, or where you are if that's another site (signing in, say).
    pub(crate) fn says(&self, url: &str, title: &str) -> String {
        match store::host(url) {
            Some(host) if !store::same_site(url, &self.url) => host.into(),
            _ if title.is_empty() => self.name.clone(),
            _ => title.into(),
        }
    }

    fn icon(&self) -> Option<PathBuf> {
        store::file("apps").map(|dir| dir.join(format!("{}.{ICON}", self.id)))
    }

    /// Its icon, from the PNGs toolbar.js drew (256 px first), and its place in the menu.
    fn install(&self, pictures: &[(u32, Vec<u8>)]) -> Result<(), String> {
        let icon = self.icon().ok_or("no folder for its icon")?;
        let bytes = if cfg!(target_os = "windows") { ico(pictures) } else { pictures.first().map(|p| p.1.clone()).unwrap_or_default() };
        icon.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&icon, bytes)).map_err(|e| e.to_string())?;
        let exe = std::env::var_os("APPIMAGE").map(PathBuf::from).map_or_else(std::env::current_exe, Ok).map_err(|e| e.to_string())?;
        self.shortcut(&menu().ok_or("no menu to put it in")?, &exe, &icon)
    }

    #[cfg(target_os = "windows")]
    fn shortcut(&self, menu: &Path, exe: &Path, icon: &Path) -> Result<(), String> {
        setup::shortcut(&self.entry(menu), exe, &format!("{ARG}{}", self.id), Some(icon), &self.name, &self.button()).map_err(|e| e.message())
    }

    #[cfg(not(target_os = "windows"))]
    fn shortcut(&self, menu: &Path, exe: &Path, icon: &Path) -> Result<(), String> {
        // As the desktop entry standard has it: quotes around the program, these escaped in them (twice: it's a text too), %% for %.
        let exe: String = exe.to_string_lossy().chars().map(|c| match c {
            '"' | '`' | '$' => format!("\\\\{c}"),
            '\\' => r"\\\\".into(),
            '%' => "%%".into(),
            c => c.to_string(),
        }).collect();
        let text = format!("[Desktop Entry]\nType=Application\nName={}\nExec=\"{exe}\" {ARG}{}\nIcon={}\nCategories=Network;\n", self.name.replace('\\', r"\\"), self.id, icon.display());
        std::fs::create_dir_all(menu).and_then(|_| std::fs::write(self.entry(menu), text)).map_err(|e| e.to_string())
    }

    fn entry(&self, menu: &Path) -> PathBuf {
        menu.join(if cfg!(target_os = "windows") { format!("{}.lnk", self.name) } else { format!("nook-{}.desktop", self.id) })
    }

    fn uninstall(&self) {
        for file in [menu().map(|m| self.entry(&m)), self.icon()].into_iter().flatten() {
            let _ = std::fs::remove_file(file);
        }
        #[cfg(target_os = "windows")]
        let _ = menu().map(std::fs::remove_dir); // stays while there are others in it
        WebApp::save(&WebApp::all().into_iter().filter(|a| a.id != self.id).collect::<Vec<_>>());
    }

    /// What Windows knows its window and shortcut by: another button on the taskbar than Nook's.
    #[cfg(target_os = "windows")]
    fn button(&self) -> String {
        format!("{APP_ID}.{}", self.id)
    }

    /// Gives its window its icon, and on Windows a button of its own, which starts the app again when you pin it.
    fn dress(&self, window: &Window) {
        let Some(icon) = self.icon() else { return };
        #[cfg(target_os = "windows")]
        {
            use tao::platform::windows::{IconExtWindows, WindowExtWindows};
            window.set_window_icon(Icon::from_path(&icon, Some(tao::dpi::PhysicalSize::new(64, 64))).ok());
            if let Err(e) = self.take_button(windows::Win32::Foundation::HWND(window.hwnd() as _), &icon) {
                eprintln!("nook: {e}");
            }
        }
        #[cfg(target_os = "linux")]
        let _ = gtk::prelude::GtkWindowExt::set_icon_from_file(tao::platform::unix::WindowExtUnix::gtk_window(window), icon);
        #[cfg(target_os = "macos")]
        let _ = (window, icon);
    }

    #[cfg(target_os = "windows")]
    fn take_button(&self, window: windows::Win32::Foundation::HWND, icon: &Path) -> windows::core::Result<()> {
        use windows::Win32::{Foundation::PROPERTYKEY, System::Com::StructuredStorage::PROPVARIANT, UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow}};
        let exe = std::env::current_exe()?;
        // System.AppUserModel.…: RelaunchCommand, RelaunchIconResource, RelaunchDisplayNameResource, and last its ID.
        let what = [(2, format!("\"{}\" {ARG}{}", exe.display(), self.id)), (3, icon.display().to_string()), (4, self.name.clone()), (5, self.button())];
        // SAFETY: COM calls on the UI thread, for a window of Nook's own, with texts that outlive them.
        unsafe {
            let store: IPropertyStore = SHGetPropertyStoreForWindow(window)?;
            for (pid, text) in &what {
                store.SetValue(&PROPERTYKEY { pid: *pid, ..setup::ID }, &PROPVARIANT::from(text.as_str()))?;
            }
            store.Commit()
        }
    }
}

/// Where the apps' entries go.
#[cfg(target_os = "windows")]
fn menu() -> Option<PathBuf> {
    Some(setup::known(&windows::Win32::UI::Shell::FOLDERID_Programs)?.join(FOLDER))
}
#[cfg(not(target_os = "windows"))]
fn menu() -> Option<PathBuf> {
    let var = |name| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    Some(var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share")))?.join("applications"))
}

/// Uninstalling: takes the apps' shortcuts out of `programs`, the Start menu's folder.
#[cfg(target_os = "windows")]
pub(crate) fn leave(programs: &Path) {
    let folder = programs.join(FOLDER);
    for file in std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "lnk")) {
        let _ = std::fs::remove_file(file);
    }
    let _ = std::fs::remove_dir(folder);
}

/// An .ico of these PNGs: how wide each is, and its bytes.
fn ico(pictures: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = [0u16, 1, pictures.len() as u16].iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<u8>>();
    let mut at = 6 + 16 * pictures.len() as u32;
    for (size, png) in pictures {
        let side = if *size >= 256 { 0 } else { *size as u8 }; // 0 means 256
        out.extend([side, side, 0, 0, 1, 0, 32, 0]);
        out.extend([png.len() as u32, at].iter().flat_map(|n| n.to_le_bytes()));
        at += png.len() as u32;
    }
    out.extend(pictures.iter().flat_map(|p| &p.1));
    out
}

/// The first of these icons that's there, as a data: URL.
fn fetch_icon(icons: &[String]) -> Option<String> {
    icons.iter().find_map(|icon| {
        if icon.starts_with("data:image/") {
            return Some(icon.clone());
        }
        let got = translate::hidden_curl().args(["-fsSL", "--proto", "=https,http", "--max-time", "8", "--max-filesize", "1000000", "-A", "Mozilla/5.0", "-g", "--url", icon]).output().ok()?;
        Some(format!("data:{};base64,{}", import::mime(&got.stdout)?, store::base64(&got.stdout)))
    })
}

impl Win {
    /// One with your tabs in it: not private, nor an app's.
    pub(crate) fn normal(&self) -> bool {
        !self.private && !self.quitting && self.app.is_none()
    }

    /// For the menus: this page's site as an app.
    pub(crate) fn app_item(&self) -> Option<(String, String)> {
        let url = self.tabs.get(self.active).map(Tab::url).filter(|u| is_web(u) && internal(u).is_none())?;
        if self.private || self.app.is_some() || cfg!(target_os = "macos") {
            return None;
        }
        Some(WebApp::of(&url).map_or_else(|| ("Install as an app".into(), "app-install".into()), |a| (format!("Open the {} app", a.name), format!("app-open:{}", a.id))))
    }
}

impl App {
    /// Commands about apps, and in an app's window those that aren't for it. True: that was one.
    pub(crate) fn app_command(&mut self, w: usize, cmd: &str, arg: &str, target: &EventLoopWindowTarget<Msg>) -> wry::Result<bool> {
        match cmd {
            "app-install" if self.wins[w].app_item().is_some() => {
                let win = &mut self.wins[w];
                win.awaiting_app = win.tabs.get(win.active).map(|t| t.id);
                win.active_view().map_or(Ok(()), |v| v.evaluate_script(&APP_JS.to_string()))?;
            }
            "app-open" => self.open_app(arg, target)?,
            // toolbar.js's appIcon(): it's drawn.
            "app-made" => {
                let made = serde_json::from_str::<Value>(arg).unwrap_or_default();
                let Some(app) = WebApp::read(&made) else { return Ok(true) };
                let pictures: Vec<_> = made["icons"].as_array().into_iter().flatten().filter_map(|p| Some((p[0].as_u64()? as u32, store::unbase64(p[1].as_str()?.split_once(',')?.1)?))).collect();
                if let Err(e) = app.install(&pictures) {
                    eprintln!("nook: {} can't be put in the menu: {e}", app.name);
                }
                let mut all = WebApp::all();
                all.retain(|a| a.id != app.id);
                all.push(app.clone());
                WebApp::save(&all);
                self.open_app(&app.id, target)?;
            }
            "app-remove" => {
                if let Some(app) = self.wins[w].app.clone() {
                    app.uninstall();
                    self.close_window(w);
                }
            }
            // The page it's at, in a tab.
            "app-tab" => {
                let url = self.wins[w].tabs.get(self.wins[w].active).map(Tab::url).unwrap_or_default();
                self.elsewhere(&url, target)?;
            }
            _ if self.wins[w].app.is_none() => return Ok(false),
            "new" | "reopen" => {
                let fresh = !self.wins.iter().any(Win::normal);
                let to = self.normal(target)?;
                self.front(to);
                if !fresh || cmd == "reopen" {
                    self.run(to, cmd, arg, target)?;
                }
            }
            "window" if !self.wins.iter().any(Win::normal) => drop(self.normal(target)?),
            "focus" | "tabsearch" | "next" | "prev" | "tab" | "dup" | "pin" | "split" | "split-link" | "collapse" | "marks-bar" | "tab-layout" | "side-done" | "typed" => {}
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// js/app.js's answer, from the tab that was asked, once: its icon is fetched, then drawn (Msg::AppFound).
    pub(crate) fn app_found(&mut self, w: usize, url: &str, answer: &str) {
        self.wins[w].awaiting_app = None;
        let answer = serde_json::from_str::<Value>(answer).unwrap_or_default();
        let Some(app) = WebApp::found(url, &answer, &WebApp::all()) else { return };
        let icons: Vec<String> = answer["icons"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|i| valid_icon(i)).take(4).map(String::from).collect();
        let (id, proxy) = (self.wins[w].id(), self.s.proxy.clone());
        crate::spawn(move || drop(proxy.send_event(Msg::AppFound(id, json!({ "id": app.id, "name": app.name, "url": app.url, "icon": fetch_icon(&icons) })))));
    }

    /// App `id`, in front: its window, or a new one. One that isn't there any more (its pin on the taskbar may be): Nook.
    pub(crate) fn open_app(&mut self, id: &str, target: &EventLoopWindowTarget<Msg>) -> wry::Result<()> {
        let w = match WebApp::all().into_iter().find(|a| a.id == id) {
            None => self.normal(target)?,
            Some(app) => match self.wins.iter().position(|w| !w.quitting && w.app.as_ref().is_some_and(|a| a.id == id)) {
                Some(w) => {
                    app.dress(&self.wins[w].host.window); // it may have been installed again
                    w
                }
                None => {
                    let mut win = Win::new(target, &mut self.s, false, None)?;
                    app.dress(&win.host.window);
                    // No sidebar: just the gap there is around a page.
                    (win.side, win.collapsed, win.on_top) = (GAP, false, false);
                    let url = app.url.clone();
                    win.app = Some(app);
                    win.open(&mut self.s, &url)?;
                    win.finish(&mut self.s)?;
                    self.wins.push(win);
                    self.wins.len() - 1
                }
            },
        };
        self.front(w);
        self.wins[w].to_page()
    }

    /// A window with your tabs. None open: what Nook would start with, or the tabs you had would be lost.
    pub(crate) fn normal(&mut self, target: &EventLoopWindowTarget<Msg>) -> wry::Result<usize> {
        if let Some(w) = self.wins.iter().rposition(Win::normal) {
            return Ok(w);
        }
        let mut saved = restore(&mut self.s, false);
        if saved.is_empty() {
            saved.push(Saved::default());
        }
        saved.into_iter().try_for_each(|s| self.new_window(target, false, s))?;
        Ok(self.wins.len() - 1)
    }

    /// What an app's window wanted in a tab: a link to another site, Settings…
    pub(crate) fn elsewhere(&mut self, url: &str, target: &EventLoopWindowTarget<Msg>) -> wry::Result<()> {
        let w = self.normal(target)?;
        self.front(w);
        if is_web(url) && internal(url).is_none() { self.wins[w].command(&mut self.s, "arrive", url).map(drop) } else { self.wins[w].open(&mut self.s, url) }
    }

    pub(crate) fn front(&self, w: usize) {
        self.wins[w].host.window.set_minimized(false);
        self.wins[w].host.window.set_focus();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, url: &str) -> WebApp {
        WebApp { id: "a1".into(), name: name.into(), url: url.into() }
    }

    #[test]
    fn a_site_says_what_it_is_but_not_that_it_is_another() {
        let found = |page: &str, answer: Value, all: &[WebApp]| WebApp::found(page, &answer, all).map(|a| (a.name, a.url)).unwrap();
        let ours = |name: &str, url: &str| (name.to_string(), url.to_string());
        assert_eq!(found("https://www.youtube.com/watch?v=1", json!({ "name": "YouTube", "url": "https://www.youtube.com/?feature=ytca" }), &[]), ours("YouTube", "https://www.youtube.com/?feature=ytca"));
        assert_eq!(found("https://www.evil.com/x", json!({ "name": "..\\..\\Start: \n me ", "url": "https://bank.com/" }), &[]), ours("Start me", "https://www.evil.com/"));
        assert_eq!(found("https://www.evil.com/x", json!({ "name": "?", "url": "https://www.evil.com.bank.com/" }), &[]), ours("evil.com", "https://www.evil.com/"));
        // Another site's with the same name, and the same app again.
        let mail = app("Mail", "https://a.com/mail/");
        assert_eq!(found("https://b.com/", json!({ "name": "mail", "url": "https://b.com/" }), std::slice::from_ref(&mail)), ours("mail (b.com)", "https://b.com/"));
        assert_eq!(WebApp::found("https://a.com/mail/1", &json!({ "name": "New", "url": "https://a.com/mail/" }), std::slice::from_ref(&mail)), Some(mail));
        assert_eq!(WebApp::found("nook://settings", &json!({}), &[]), None);
    }

    #[test]
    fn a_page_belongs_to_the_app_above_it() {
        assert_eq!(scope("https://docs.google.com/spreadsheets/?usp=a/b"), "https://docs.google.com/spreadsheets/");
        assert_eq!(scope("https://a.com/#/x"), "https://a.com/");
        let mail = app("Mail", "https://mail.a.com/mail/");
        assert_eq!(mail.says("https://mail.a.com/mail/1", "Inbox"), "Inbox");
        assert_eq!(mail.says("https://accounts.a.com/", ""), "Mail", "the same site");
        assert_eq!(mail.says("https://b.com/login", "Mail: sign in"), "b.com", "another can't pass for it");
    }

    #[test]
    fn an_icon_file_has_each_size() {
        let file = ico(&[(256, b"big".to_vec()), (16, b"small".to_vec())]);
        assert_eq!(file[..6], [0, 0, 1, 0, 2, 0]);
        assert_eq!((file[6], file[22], &file[38..]), (0, 16, &b"bigsmall"[..]));
        assert_eq!((file[14], file[18], file[30], file[34]), (3, 38, 5, 41), "how long each is, and where");
    }

    #[test]
    fn its_shortcut_comes_and_goes() {
        let dir = std::env::temp_dir().join(format!("nook-app-test-{}", std::process::id()));
        let it = app("My App", "https://a.com/");
        #[cfg(target_os = "windows")]
        {
            // SAFETY: for the shortcut, on this test's own thread.
            let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
            it.shortcut(&dir.join(FOLDER), &std::env::current_exe().unwrap(), &dir.join("a.ico")).unwrap();
            let bytes = std::fs::read(dir.join(FOLDER).join("My App.lnk")).unwrap();
            let has = |text: &str| { let wide: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect(); bytes.windows(wide.len()).any(|w| w == wide) };
            assert!(has("--app=a1") && has("app.nook.browser.a1") && has("a.ico"));
            leave(&dir);
            assert!(!dir.join(FOLDER).exists());
        }
        #[cfg(not(target_os = "windows"))]
        {
            it.shortcut(&dir, Path::new("/opt/my $nook/nook"), &dir.join("a.png")).unwrap();
            let text = std::fs::read_to_string(dir.join("nook-a1.desktop")).unwrap();
            assert!(text.contains("\nName=My App\nExec=\"/opt/my \\\\$nook/nook\" --app=a1\n"), "{text}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

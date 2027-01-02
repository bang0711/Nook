//! Windows: Nook is its own installer and uninstaller. What people download is setup/, a small program with nook.exe packed in
//! it: it puts that in a temporary folder and runs it with INSTALL. Windows' list of installed apps runs the installed one
//! with UNINSTALL. Both show setup.html in a glass window, or nothing at all with /S.

use crate::*;
use std::{ffi::OsString, path::Path, process::Command};
use windows::{
    Win32::{
        Foundation::{CloseHandle, HWND, PROPERTYKEY},
        Graphics::Dwm::{DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute},
        System::{
            Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, StructuredStorage::PROPVARIANT},
            ProcessStatus::K32EnumProcesses,
            Registry::{HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_SZ, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW},
            Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject},
        },
        UI::{
            Shell::{FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, IShellLinkW, KF_FLAG_DEFAULT, PropertiesSystem::IPropertyStore, SHGetKnownFolderPath, ShellExecuteW, ShellLink},
            WindowsAndMessaging::{IDYES, MB_ICONINFORMATION, MB_YESNO, MessageBoxW, SW_SHOWNORMAL},
        },
    },
    core::{GUID, HSTRING, Interface, PWSTR, w},
};

/// What setup/ starts Nook with.
const INSTALL: &str = "--setup";
const UNINSTALL: &str = "--uninstall";
const EXE: &str = "nook.exe";
/// Nook in Windows' list of installed apps, where Nook's installer before 2.5.0 had it too.
const ENTRY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Nook";
/// What only that installer wrote.
const BEFORE: &str = r"Software\nook\Nook";
const OLD_UNINSTALLER: &str = "uninstall.exe";
/// The temporary folders it runs from start with this; setup/src/main.rs makes them too.
const TEMP: &str = "nook-setup-";

/// Where everything but the program goes: the real places, or a test's.
struct Place {
    /// Goes before every registry key.
    root: String,
    menu: PathBuf,
    desktop: PathBuf,
}

impl Place {
    fn real() -> Option<Place> {
        Some(Place { root: String::new(), menu: known(&FOLDERID_Programs)?, desktop: known(&FOLDERID_Desktop)? })
    }

    fn shortcuts(&self) -> [PathBuf; 2] {
        [self.menu.join(r"Nook\Nook.lnk"), self.desktop.join("Nook.lnk")]
    }
}

pub(crate) fn known(folder: &GUID) -> Option<PathBuf> {
    // SAFETY: Windows gives a text, which Nook frees.
    unsafe {
        let text = SHGetKnownFolderPath(folder, KF_FLAG_DEFAULT, None).ok()?;
        let path = text.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(text.0.cast_const().cast()));
        path
    }
}

/// A text in the registry, for this user.
fn read(key: &str, name: &str) -> Option<String> {
    let mut text = [0u16; 1024];
    let mut size = size_of_val(&text) as u32;
    // SAFETY: `size` is the buffer's size in bytes; Windows writes at most that, ending in a 0.
    let found = unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(text.as_mut_ptr().cast()), Some(&mut size)) };
    found.is_ok().then(|| String::from_utf16_lossy(&text[..(size as usize / 2).saturating_sub(1)]))
}

pub(crate) fn put(key: &str, name: &str, value: &str) -> windows::core::Result<()> {
    let value = HSTRING::from(value);
    // SAFETY: 0-terminated strings that outlive the call; the size covers the value and its 0, in bytes.
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), REG_SZ.0, Some(value.as_ptr().cast()), (value.len() as u32 + 1) * 2) }.ok()
}

/// A key and everything in it. One that isn't there is fine.
pub(crate) fn forget(key: &str) {
    // SAFETY: a 0-terminated string that outlives the call.
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(key)) };
}

/// The folder Nook is installed in, as Windows has it.
fn installed(root: &str) -> Option<PathBuf> {
    let folder = PathBuf::from(read(&format!("{root}{ENTRY}"), "InstallLocation")?.trim_matches('"'));
    folder.is_absolute().then_some(folder)
}

/// Puts the Nook in `folder` in Windows' list of installed apps, and of browsers.
fn list(root: &str, folder: &Path, version: &str) -> windows::core::Result<()> {
    let (key, exe) = (format!("{root}{ENTRY}"), folder.join(EXE).to_string_lossy().into_owned());
    let remove = format!("\"{exe}\" {UNINSTALL}");
    let texts = [("DisplayName", "Nook"), ("DisplayIcon", &exe), ("DisplayVersion", version), ("Publisher", "Nook"), ("InstallLocation", &folder.to_string_lossy()), ("UninstallString", &remove), ("QuietUninstallString", &format!("{remove} /S"))];
    texts.iter().try_for_each(|(name, value)| put(&key, name, value))?;
    let bytes = std::fs::metadata(&exe).map_or(0, |m| m.len());
    for (name, number) in [("NoModify", 1), ("NoRepair", 1), ("EstimatedSize", bytes.div_ceil(1024) as u32)] {
        // SAFETY: a DWORD, of its own size, and 0-terminated strings that outlive the call.
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(&key), &HSTRING::from(name), REG_DWORD.0, Some((&raw const number).cast()), 4) }.ok()?;
    }
    default::write(root, &exe)
}

/// At startup, as an update swaps only the program: tells Windows which version the installed Nook is now and its size, and
/// takes over from the uninstaller Nook had before 2.5.0. Nothing for a Nook that isn't the installed one.
pub(crate) fn refresh(root: &str, exe: &Path, version: &str) {
    let Some(folder) = installed(root).filter(|f| exe.parent().is_some_and(|here| f.to_string_lossy().trim_end_matches('\\').eq_ignore_ascii_case(&here.to_string_lossy()))) else { return };
    match list(root, &folder, version) {
        Ok(()) => drop(std::fs::remove_file(folder.join(OLD_UNINSTALLER))),
        Err(e) => eprintln!("nook: {e}"),
    }
}

/// System.AppUserModel.ID: the taskbar puts windows that have it on this shortcut's button (one_taskbar_button).
pub(crate) const ID: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };

/// A shortcut that starts `exe` with `args`. No icon: the program's.
pub(crate) fn shortcut(at: &Path, exe: &Path, args: &str, icon: Option<&Path>, about: &str, id: &str) -> windows::core::Result<()> {
    at.parent().map_or(Ok(()), std::fs::create_dir_all)?;
    // SAFETY: COM calls on a thread `work` set up for them, with strings that outlive them.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(exe))?;
        link.SetWorkingDirectory(&HSTRING::from(exe.parent().unwrap_or(exe)))?;
        link.SetArguments(&HSTRING::from(args))?;
        link.SetDescription(&HSTRING::from(about))?;
        icon.map_or(Ok(()), |icon| link.SetIconLocation(&HSTRING::from(icon), 0))?;
        let store: IPropertyStore = link.cast()?;
        store.SetValue(&ID, &PROPVARIANT::from(id))?;
        store.Commit()?;
        link.cast::<IPersistFile>()?.Save(&HSTRING::from(at), true)
    }
}

/// Puts this program in `folder`. A Nook that's open goes on, and true says so: it's the new one the next time.
fn install(place: &Place, folder: &Path, desktop: bool) -> Result<bool, String> {
    let (exe, text) = (folder.join(EXE), |e: windows::core::Error| e.message());
    let new = update::sibling(&exe, "new");
    std::fs::create_dir_all(folder).and_then(|_| std::fs::copy(std::env::current_exe()?, &new)).map_err(|e| format!("Nook can’t be put in {} ({e}). Try another folder.", folder.display()))?;
    update::swap(&exe, &new)?;
    let old = update::sibling(&exe, "old");
    let open = std::fs::remove_file(&old).is_err() && old.exists();
    let [menu, on_desktop] = place.shortcuts();
    for at in [Some(menu), desktop.then_some(on_desktop)].into_iter().flatten() {
        shortcut(&at, &exe, "", None, "A small, quiet web browser", APP_ID).map_err(text)?;
    }
    list(&place.root, folder, env!("CARGO_PKG_VERSION")).map_err(text)?;
    let _ = std::fs::remove_file(folder.join(OLD_UNINSTALLER));
    forget(&format!("{}{BEFORE}", place.root));
    Ok(open)
}

/// Takes out what `install` put in, and a Nook that's open. What you have in it (store::config_dir) stays.
fn uninstall(place: &Place) -> Result<bool, String> {
    let folder = installed(&place.root).ok_or("Nook isn’t installed.")?;
    let exe = folder.join(EXE);
    let files = [exe.clone(), update::sibling(&exe, "old"), update::sibling(&exe, "new"), folder.join(OLD_UNINSTALLER)];
    close(&files);
    // Windows lets go of a program a moment after it ends.
    for _ in 0..25 {
        files.iter().for_each(|f| drop(std::fs::remove_file(f)));
        if !files.iter().any(|f| f.exists()) {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    if exe.exists() {
        return Err(format!("{} can’t be deleted: something is using it. Try again in a moment.", exe.display()));
    }
    let _ = std::fs::remove_dir(&folder); // stays if you keep something else in it
    let shortcuts = place.shortcuts();
    shortcuts.iter().for_each(|s| drop(std::fs::remove_file(s)));
    let _ = shortcuts[0].parent().map(std::fs::remove_dir);
    apps::leave(&place.menu);
    default::unregister(&place.root);
    [ENTRY, BEFORE].iter().for_each(|key| forget(&format!("{}{key}", place.root)));
    Ok(false)
}

/// Ends the programs running from these files: an open Nook, or one an AI app started, which has no window to close.
fn close(files: &[PathBuf]) {
    let (mut ids, mut size) = ([0u32; 4096], 0);
    // SAFETY: Windows writes at most the sizes it's given, and every handle opened is closed.
    unsafe {
        let _ = K32EnumProcesses(ids.as_mut_ptr(), size_of_val(&ids) as u32, &mut size);
        for id in &ids[..size as usize / 4] {
            let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, *id) else { continue };
            let (mut name, mut length) = ([0u16; 1024], 1024);
            if QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut length).is_ok() {
                let path = String::from_utf16_lossy(&name[..length as usize]);
                if files.iter().any(|f| path.eq_ignore_ascii_case(&f.to_string_lossy())) {
                    let _ = TerminateProcess(process, 0);
                    WaitForSingleObject(process, 3000);
                }
            }
            let _ = CloseHandle(process);
        }
    }
}

/// What the window, or /S, asks for. Some: install there, with a shortcut on the desktop or not; None: uninstall.
fn work(place: &Place, to: Option<(PathBuf, bool)>) -> Result<bool, String> {
    // SAFETY: for the shortcuts; once more on a thread that has COM already changes nothing.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    match to {
        Some((folder, desktop)) => install(place, &folder, desktop),
        None => uninstall(place),
    }
}

/// The temporary folder this runs from, if it does.
fn temp() -> Option<PathBuf> {
    let folder = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let ours = folder.file_name()?.to_str()?.starts_with(TEMP) && folder.parent()?.canonicalize().ok()? == std::env::temp_dir().canonicalize().ok()?;
    ours.then_some(folder)
}

/// Runs this again from a temporary folder: a program can't delete itself, and its window's web engine needs a place too.
fn from_temp(args: &[OsString]) -> std::io::Result<()> {
    let folder = std::env::temp_dir().join(format!("{TEMP}{:x}", shields::random()));
    std::fs::create_dir(&folder)?;
    let exe = folder.join(EXE);
    std::fs::copy(std::env::current_exe()?, &exe)?;
    Command::new(exe).args(args).current_dir(std::env::temp_dir()).spawn().map(drop)
}

/// Deletes that folder once this and its web engine have closed.
fn tidy() {
    use std::os::windows::process::CommandExt;
    let Some(folder) = temp() else { return };
    let (Some(name), Some(parent)) = (folder.file_name().and_then(|n| n.to_str()), folder.parent()) else { return };
    // Gone is gone only if it still is two seconds later (the pings): an engine on its way out makes the folder again.
    let script = format!(r#"/d /q /c "for /l %i in (1,1,15) do (rd /s /q {name} 2>nul & %SystemRoot%\System32\ping.exe -n 3 127.0.0.1 >nul & if not exist {name} exit)""#);
    let _ = system("cmd").raw_arg(script).current_dir(parent).creation_flags(0x0800_0000).spawn(); // CREATE_NO_WINDOW
}

/// Installs or uninstalls if Nook was started for that, and doesn't come back then.
pub(crate) fn run() -> wry::Result<()> {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let uninstalling = match args.first().and_then(|a| a.to_str()) {
        Some(INSTALL) => false,
        Some(UNINSTALL) => true,
        _ => return Ok(()),
    };
    if temp().is_none() {
        std::process::exit(from_temp(&args).is_err().into());
    }
    let Some(place) = Place::real() else { std::process::exit(1) };
    // Over the Nook that's there, if one is; else where the installer before 2.5.0 put it.
    let here = installed(&place.root).filter(|f| f.join(EXE).exists());
    let folder = here.clone().or_else(|| Some(known(&FOLDERID_LocalAppData)?.join("Nook"))).unwrap_or_default();
    if args.iter().any(|a| a.eq_ignore_ascii_case("/S")) {
        let done = work(&place, (!uninstalling).then(|| (folder, here.is_none())));
        tidy();
        std::process::exit(done.is_err().into());
    }
    if wry::webview_version().is_err() {
        // SAFETY: constant, 0-terminated texts.
        unsafe {
            let text = w!("Nook shows pages with Microsoft Edge WebView2, a part of Windows that’s missing here.\n\nGet it from Microsoft? Then start this again.");
            if MessageBoxW(None, text, w!("Nook"), MB_YESNO | MB_ICONINFORMATION) == IDYES {
                ShellExecuteW(None, w!("open"), w!("https://go.microsoft.com/fwlink/p/?LinkId=2124703"), None, None, SW_SHOWNORMAL);
            }
        }
        tidy();
        std::process::exit(1);
    }
    window(place, folder, here.is_some(), uninstalling)
}

/// What the installer's window hears; one of Msg, as a loop of its own kind would be another copy of it all.
pub(crate) enum Ask {
    Page(String),
    Done(Result<bool, String>),
}

fn window(place: Place, mut folder: PathBuf, here: bool, uninstalling: bool) -> wry::Result<()> {
    let event_loop = EventLoopBuilder::<Msg>::with_user_event().build();
    let size = LogicalSize::new(640.0, 392.0);
    let window = WindowBuilder::new()
        .with_title(if uninstalling { "Uninstall Nook" } else { "Install Nook" })
        .with_window_icon(icon())
        .with_inner_size(size)
        .with_resizable(false)
        .with_decorations(false)
        .with_transparent(true)
        .with_visible(false) // until the page is there
        .build(&event_loop)
        .expect("failed to create window");
    if let Some(screen) = window.primary_monitor() {
        let (all, own) = (screen.size(), window.outer_size());
        window.set_outer_position(tao::dpi::PhysicalPosition::new(screen.position().x + (all.width as i32 - own.width as i32) / 2, screen.position().y + (all.height as i32 - own.height as i32) / 2));
    }
    let version = env!("CARGO_PKG_VERSION");
    let was = here.then(|| read(&format!("{}{ENTRY}", place.root), "DisplayVersion")).flatten();
    let state = json!({
        "uninstalling": uninstalling, "version": version, "was": was, "folder": folder.to_string_lossy(), "glass": glass(&window),
        "older": was.as_deref().is_some_and(|w| update::newer(w, version)), "data": store::config_dir(),
    });
    let html = dress(&page!("pages/setup.html")).replacen("/*STATE*/{}", &state.to_string().replace('<', "\\u003c"), 1);
    let (proxy, said) = (event_loop.create_proxy(), event_loop.create_proxy());
    use wry::WebViewBuilderExtWindows;
    let mut context = WebContext::new(temp().map(|t| t.join("web")));
    let view = WebViewBuilder::new_with_web_context(&mut context)
        .with_transparent(true)
        .with_devtools(false)
        .with_browser_accelerator_keys(false)
        .with_ipc_handler(move |message| drop(said.send_event(Msg::Setup(Ask::Page(message.into_body())))))
        .with_html(html)
        .build(&window)?;
    let place = std::sync::Arc::new(place);
    let mut busy = false;
    event_loop.run(move |event, _, control_flow| {
        let _ = &context;
        *control_flow = ControlFlow::Wait;
        let (command, arg) = match &event {
            Event::UserEvent(Msg::Setup(Ask::Page(message))) => message.split_once(':').unwrap_or((message, "")),
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => ("close", ""),
            Event::UserEvent(Msg::Setup(Ask::Done(result))) => {
                busy = false;
                let _ = view.evaluate_script(&format!("done({})", match result {
                    Ok(open) => json!({ "open": open }),
                    Err(error) => json!({ "error": error }),
                }));
                return;
            }
            _ => return,
        };
        match command {
            "ready" => {
                window.set_visible(true);
                window.set_focus();
                let _ = view.focus();
            }
            "drag" => drop(window.drag_window()),
            "folder" if !busy => {
                // In a folder of its own, whichever is picked.
                if let Some(picked) = folder_dialog(folder.parent().unwrap_or(&folder)) {
                    folder = if picked.ends_with("Nook") { picked } else { picked.join("Nook") };
                    let _ = view.evaluate_script(&format!("folder({})", json!(folder.to_string_lossy())));
                }
            }
            "go" if !busy => {
                busy = true;
                let (place, proxy, to) = (place.clone(), proxy.clone(), (!uninstalling).then(|| (folder.clone(), arg == "desktop")));
                crate::spawn(move || drop(proxy.send_event(Msg::Setup(Ask::Done(work(&place, to))))));
            }
            "open" | "close" if !busy => {
                if command == "open" {
                    let _ = Command::new(folder.join(EXE)).current_dir(&folder).spawn();
                }
                tidy();
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    })
}

/// Windows 11's own frosted glass behind the window, which shows through where the page is clear. False: Windows is older, and the
/// page paints its own background.
fn glass(window: &Window) -> bool {
    use tao::platform::windows::WindowExtWindows;
    let (hwnd, round, acrylic) = (HWND(window.hwnd() as _), DWMWCP_ROUND, DWMSBT_TRANSIENTWINDOW);
    // SAFETY: our own window, and a number of 4 bytes as both attributes take.
    unsafe {
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const round).cast(), 4);
        DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, (&raw const acrylic).cast(), 4).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reg(args: &[&str]) -> String {
        String::from_utf8_lossy(&Command::new("reg").args(args).output().unwrap().stdout).into_owned()
    }

    /// In folders and a key of its own, never the real ones.
    #[test]
    fn installs_and_leaves_nothing_behind() {
        let all = std::env::temp_dir().join(format!("NookSetupTest-{}", std::process::id()));
        let place = Place { root: r"Software\NookSetupTest\".into(), menu: all.join("menu"), desktop: all.join("desktop") };
        let (folder, key) = (all.join("My Nook"), r"HKCU\Software\NookSetupTest");
        reg(&["delete", key, "/f"]);
        // Over the old installer's, with something of yours in the folder.
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(EXE), "old").unwrap();
        std::fs::write(folder.join(OLD_UNINSTALLER), "old").unwrap();
        put(&format!("{}{BEFORE}", place.root), "", "x").unwrap();

        assert_eq!(work(&place, Some((folder.clone(), true))), Ok(false));
        let names = |at: &Path| std::fs::read_dir(at).map(|d| d.map(|f| f.unwrap().file_name().into_string().unwrap()).collect::<Vec<_>>()).unwrap_or_default();
        assert_eq!(names(&folder), [EXE], "only Nook, and not the old uninstaller");
        assert_eq!(std::fs::metadata(folder.join(EXE)).unwrap().len(), std::fs::metadata(std::env::current_exe().unwrap()).unwrap().len());
        assert_eq!(installed(&place.root), Some(folder.clone()));
        let entry = reg(&["query", &format!(r"{key}\{ENTRY}")]);
        assert!(entry.contains(env!("CARGO_PKG_VERSION")) && entry.contains(&format!("\"{}\" {UNINSTALL} /S", folder.join(EXE).display())), "{entry}");
        assert!(!reg(&["query", key, "/s"]).contains(r"Software\nook\Nook"));
        for link in place.shortcuts() {
            // A .lnk keeps its texts as UTF-16: where it goes, and the taskbar's name for Nook.
            let bytes = std::fs::read(&link).unwrap();
            let has = |text: &str| { let wide: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect(); bytes.windows(wide.len()).any(|w| w == wide) };
            assert!(has(APP_ID) && has("My Nook"), "{}", link.display());
        }

        std::fs::write(folder.join("yours.txt"), "yours").unwrap();
        assert_eq!(work(&place, None), Ok(false));
        assert_eq!(names(&folder), ["yours.txt"]);
        assert!(!place.shortcuts().iter().any(|s| s.exists()) && !place.menu.join("Nook").exists());
        let left = reg(&["query", key, "/s"]);
        assert!(!left.contains("REG_"), "{left}");
        assert!(work(&place, None).is_err(), "it's gone already");
        std::fs::remove_dir_all(&all).unwrap();
        reg(&["delete", key, "/f"]);
    }

    /// In a key of its own, never the real one.
    #[test]
    fn windows_shows_the_installed_version_and_size() {
        let (root, key) = (r"Software\NookUpdateTest\", format!(r"HKCU\Software\NookUpdateTest\{ENTRY}"));
        let folder = std::env::temp_dir().join("NookUpdateTest");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(EXE), [0; 5000]).unwrap();
        std::fs::write(folder.join(OLD_UNINSTALLER), [0; 2000]).unwrap();
        let run = |exe: &Path| refresh(root, exe, "9.8.7");
        reg(&["delete", r"HKCU\Software\NookUpdateTest", "/f"]);
        run(&folder.join(EXE));
        assert!(reg(&["query", &key]).is_empty(), "not installed: no entry is made");
        // As the installer before 2.5.0 wrote it, in quotes.
        put(&format!("{root}{ENTRY}"), "InstallLocation", &format!("\"{}\"", folder.display())).unwrap();
        put(&format!("{root}{ENTRY}"), "DisplayVersion", "0.1.0").unwrap();
        run(Path::new(r"D:\code\nook.exe"));
        let other = reg(&["query", &key]);
        run(Path::new(&folder.join(EXE).to_string_lossy().to_lowercase()));
        let own = reg(&["query", &key]);
        let uninstaller = folder.join(OLD_UNINSTALLER).exists();
        std::fs::remove_dir_all(&folder).unwrap();
        reg(&["delete", r"HKCU\Software\NookUpdateTest", "/f"]);
        assert!(other.contains("0.1.0"), "another copy leaves it alone: {other}");
        assert!(own.contains("9.8.7") && own.contains(UNINSTALL) && !uninstaller, "{own}");
        assert!(own.lines().any(|l| l.contains("EstimatedSize") && l.trim_end().ends_with("0x5")), "5000 bytes are 5 KB: {own}");
    }
}

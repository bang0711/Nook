//! Nook as the system's default browser (Settings › Get started). Linux sets it right away and macOS asks first; Windows
//! lets only its own Settings do it, so there Nook registers itself as a browser and opens that page.

/// "yes", "no", or "missing" when the system doesn't know this copy of Nook (Linux: not installed from the .deb).
pub fn status() -> &'static str {
    match system::is_default() {
        Some(true) => "yes",
        Some(false) => "no",
        None => "missing",
    }
}

pub fn make() {
    if let Err(e) = system::make_default() {
        eprintln!("nook: can't become the default browser: {e}");
    }
}

#[cfg(target_os = "windows")]
pub use system::{unregister, write};

#[cfg(target_os = "windows")]
mod system {
    use windows::{
        Win32::{
            System::{
                Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree},
                Registry::{HKEY_CURRENT_USER, RegDeleteKeyValueW},
            },
            UI::{
                Shell::{AL_EFFECTIVE, AT_URLPROTOCOL, ApplicationAssociationRegistration, IApplicationAssociationRegistration, SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, ShellExecuteW},
                WindowsAndMessaging::SW_SHOWNORMAL,
            },
        },
        core::{HSTRING, w},
    };

    /// What Windows knows Nook's links and pages by.
    const ID: &str = "NookHTML";
    const CLIENT: &str = r"Software\Clients\StartMenuInternet\Nook";
    const LIST: &str = r"Software\RegisteredApplications";

    pub fn is_default() -> Option<bool> {
        // SAFETY: COM calls on the UI thread, where wry has set COM up; Windows allocates the name and Nook frees it.
        unsafe {
            let known: IApplicationAssociationRegistration = CoCreateInstance(&ApplicationAssociationRegistration, None, CLSCTX_INPROC_SERVER).ok()?;
            let Ok(id) = known.QueryCurrentDefault(w!("https"), AT_URLPROTOCOL, AL_EFFECTIVE) else { return Some(false) }; // none chosen
            let ours = id.to_string().is_ok_and(|id| id == ID);
            CoTaskMemFree(Some(id.0.cast_const().cast()));
            Some(ours)
        }
    }

    pub fn make_default() -> Result<(), String> {
        write("", &std::env::current_exe().map_err(|e| e.to_string())?.to_string_lossy()).map_err(|e| e.to_string())?;
        changed();
        // SAFETY: plain calls with constant, 0-terminated strings.
        unsafe {
            // Windows 11 opens Nook's own entry, with "Set default" on top; Windows 10 the list of default apps.
            ShellExecuteW(None, w!("open"), w!("ms-settings:defaultapps?registeredAppUser=Nook"), None, None, SW_SHOWNORMAL);
        }
        Ok(())
    }

    /// Puts Nook in Windows' list of browsers, for this user. It doesn't make it the default.
    /// `under`: a key to write everything below, for the tests.
    pub fn write(under: &str, exe: &str) -> windows::core::Result<()> {
        let (class, about) = (format!(r"Software\Classes\{ID}"), format!(r"{CLIENT}\Capabilities"));
        let (icon, open) = (format!("{exe},0"), format!("\"{exe}\" \"%1\""));
        let values = [
            (class.clone(), "", "Nook HTML Document"),
            (format!(r"{class}\Application"), "ApplicationName", "Nook"),
            (format!(r"{class}\Application"), "ApplicationIcon", &icon),
            (format!(r"{class}\DefaultIcon"), "", &icon),
            (format!(r"{class}\shell\open\command"), "", &open),
            (CLIENT.into(), "", "Nook"),
            (format!(r"{CLIENT}\DefaultIcon"), "", &icon),
            (format!(r"{CLIENT}\shell\open\command"), "", &format!("\"{exe}\"")),
            (about.clone(), "ApplicationName", "Nook"),
            (about.clone(), "ApplicationDescription", "A small, quiet web browser"),
            (about.clone(), "ApplicationIcon", &icon),
            (format!(r"{about}\StartMenu"), "StartMenuInternet", "Nook"),
            (format!(r"{about}\URLAssociations"), "http", ID),
            (format!(r"{about}\URLAssociations"), "https", ID),
            (format!(r"{about}\FileAssociations"), ".htm", ID),
            (format!(r"{about}\FileAssociations"), ".html", ID),
            // Last: with this one Windows starts listing it.
            (LIST.into(), "Nook", &about),
        ];
        values.iter().try_for_each(|(key, name, value)| crate::setup::put(&format!("{under}{key}"), name, value))
    }

    /// The other way round, for uninstalling.
    pub fn unregister(under: &str) {
        // SAFETY: 0-terminated strings that outlive the call.
        let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(format!("{under}{LIST}")), w!("Nook")) };
        crate::setup::forget(&format!("{under}{CLIENT}"));
        crate::setup::forget(&format!(r"{under}Software\Classes\{ID}"));
        changed();
    }

    fn changed() {
        // SAFETY: a plain call: Windows looks at its list of programs again.
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    }
}

#[cfg(target_os = "linux")]
mod system {
    use webkit2gtk::gio::{AppInfo, prelude::AppInfoExt};

    /// The .deb's desktop entry: cargo-packager names it after Nook's identifier or its program, depending on its version.
    fn ours(app: &AppInfo) -> bool {
        app.id().is_some_and(|id| matches!(id.as_str(), "app.nook.browser.desktop" | "nook.desktop"))
    }

    pub fn is_default() -> Option<bool> {
        if AppInfo::default_for_uri_scheme("https").is_some_and(|app| ours(&app)) {
            return Some(true);
        }
        AppInfo::all().iter().any(ours).then_some(false)
    }

    pub fn make_default() -> Result<(), String> {
        let app = AppInfo::all().into_iter().find(ours).ok_or("it isn't installed")?;
        ["x-scheme-handler/http", "x-scheme-handler/https", "text/html"].iter().try_for_each(|kind| app.set_as_default_for_type(kind)).map_err(|e| e.to_string())
    }
}

#[cfg(target_os = "macos")]
mod system {
    use objc2::rc::Retained;
    use objc2_foundation::NSString;

    const APP: &str = "app.nook.browser"; // Cargo.toml's identifier

    // Deprecated for NSWorkspace's calls, which need macOS 12; still there. A CFString is an NSString.
    #[link(name = "CoreServices", kind = "framework")]
    unsafe extern "C" {
        fn LSCopyDefaultHandlerForURLScheme(scheme: &NSString) -> *mut NSString;
        fn LSSetDefaultHandlerForURLScheme(scheme: &NSString, app: &NSString) -> i32;
    }

    pub fn is_default() -> Option<bool> {
        // SAFETY: a "Copy" call: the string it returns, if any, is Nook's to release, which Retained does.
        let now = unsafe { Retained::from_raw(LSCopyDefaultHandlerForURLScheme(&NSString::from_str("https"))) };
        Some(now.is_some_and(|id| id.to_string().eq_ignore_ascii_case(APP)))
    }

    /// macOS asks "Do you want to change your default web browser?" itself.
    pub fn make_default() -> Result<(), String> {
        for scheme in ["http", "https"] {
            // SAFETY: two live strings.
            let status = unsafe { LSSetDefaultHandlerForURLScheme(&NSString::from_str(scheme), &NSString::from_str(APP)) };
            if status != 0 {
                return Err(format!("Launch Services error {status}"));
            }
        }
        Ok(())
    }
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    #[test]
    fn paths_become_links() {
        let link = |arg: &str| crate::platform::link(arg.into());
        assert_eq!(link(r"C:\My pages\100% #1.html"), "file:///C:/My%20pages/100%25%20%231.html");
        assert_eq!(link(r"\\server\share\a.html"), "file://server/share/a.html");
        assert_eq!(link("https://a.b/c?d#e"), "https://a.b/c?d#e");
    }

    /// In a key of its own, never the real ones.
    #[test]
    fn registers_as_a_browser() {
        let reg = |args: &[&str]| String::from_utf8_lossy(&std::process::Command::new("reg").args(args).output().unwrap().stdout).into_owned();
        let root = r"HKCU\Software\NookDefaultTest";
        super::system::write(r"Software\NookDefaultTest\", r"C:\Apps\My Nook\nook.exe").unwrap();
        let all = reg(&["query", root, "/s"]);
        reg(&["delete", root, "/f"]);
        // RegisteredApplications names a key that exists, which gives http and https to an ID that opens Nook with the link.
        assert!(all.contains(r"REG_SZ    Software\Clients\StartMenuInternet\Nook\Capabilities"), "{all}");
        assert!(all.contains(r"NookDefaultTest\Software\Clients\StartMenuInternet\Nook\Capabilities\URLAssociations"), "{all}");
        assert!(all.contains("https    REG_SZ    NookHTML"), "{all}");
        assert!(all.contains(r"NookDefaultTest\Software\Classes\NookHTML\shell\open\command"), "{all}");
        assert!(all.contains(r#"REG_SZ    "C:\Apps\My Nook\nook.exe" "%1""#), "{all}");
    }
}

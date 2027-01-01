//! Saved passwords (nook://passwords, the "Save password?" card and the logins offered on sign-in forms).
//!
//! The whole list is one secret the system keeps encrypted for this user: on Windows a DPAPI file
//! (passwords.dat), on macOS a Keychain item, on Linux a Secret Service item (GNOME Keyring, KWallet). It is
//! never written in the clear, and if it can't be read Nook saves nothing rather than write over it.
//!
//! Pages never get to ask for a password: PASSWORDS_JS tells Nook a sign-in form was sent or a login field got
//! the focus, and Nook takes the site from the tab's real address. Filling happens only when you pick a login,
//! and only into a page that is still on that login's site (fill_script).

use crate::*;
use std::sync::mpsc::{channel, Sender};
use std::sync::OnceLock;

pub(crate) enum Status {
    Loading,
    Ready,
    /// The system's keystore couldn't be read (no keyring, locked and not opened, unreadable data).
    Unavailable(String),
}

/// `logins`: `{origin, username, password, time}`, `origin` as store::origin gives it ("https://site/").
/// `never`: sites you said never to save passwords for.
pub(crate) struct Vault {
    pub(crate) status: Status,
    pub(crate) logins: Vec<Value>,
    pub(crate) never: Vec<String>,
    /// Your keys for translation services (translate.rs), by service. Settings only hears which ones there are.
    pub(crate) keys: std::collections::BTreeMap<String, String>,
}

/// What the card offers after a sign-in.
#[derive(PartialEq, Debug)]
pub(crate) enum Offer {
    Save,
    Update,
}

impl Vault {
    pub(crate) fn new() -> Vault {
        Vault { status: Status::Loading, logins: Vec::new(), never: Vec::new(), keys: Default::default() }
    }

    pub(crate) fn ready(&self) -> bool {
        matches!(self.status, Status::Ready)
    }

    /// The keystore's answer to load(): what it held, or why it couldn't be read.
    pub(crate) fn loaded(&mut self, result: Result<Value, String>) {
        match result {
            Ok(v) => {
                self.logins = v["logins"].as_array().cloned().unwrap_or_default();
                self.never = v["never"].as_array().into_iter().flatten().filter_map(|o| o.as_str().map(str::to_string)).collect();
                self.keys = serde_json::from_value(v["keys"].clone()).unwrap_or_default();
                self.status = Status::Ready;
            }
            Err(e) => self.status = Status::Unavailable(e),
        }
    }

    pub(crate) fn matching(&self, origin: &str) -> Vec<(usize, &Value)> {
        self.logins.iter().enumerate().filter(|(_, l)| l["origin"] == origin).collect()
    }

    /// Whether to offer saving this sign-in, and as what.
    pub(crate) fn offer(&self, origin: &str, username: &str, password: &str) -> Option<Offer> {
        if !self.ready() || password.is_empty() || self.never.iter().any(|n| n == origin) {
            return None;
        }
        match self.logins.iter().find(|l| l["origin"] == origin && l["username"] == username) {
            Some(l) if l["password"] == password => None,
            Some(_) => Some(Offer::Update),
            None => Some(Offer::Save),
        }
    }

    /// Adds the login, or changes the password of the one with the same site and username.
    pub(crate) fn remember(&mut self, origin: &str, username: &str, password: &str, now: u64) {
        match self.logins.iter_mut().find(|l| l["origin"] == origin && l["username"] == username) {
            Some(l) => {
                l["password"] = password.into();
                l["time"] = now.into();
            }
            None => self.logins.push(json!({ "origin": origin, "username": username, "password": password, "time": now })),
        }
    }

    /// For nook://passwords, which gets this only after it asks (so the page's source never holds passwords).
    pub(crate) fn to_page(&self) -> Value {
        let status = match &self.status {
            Status::Loading => "loading".to_string(),
            Status::Ready => "ready".to_string(),
            Status::Unavailable(e) => e.clone(),
        };
        json!({ "status": status, "logins": self.logins, "never": self.never })
    }

    /// Hands the list to the keystore, on a thread of its own (the newest list wins). Never before it was read:
    /// that would replace what's there.
    pub(crate) fn save(&self) {
        if !self.ready() {
            return;
        }
        static WRITER: OnceLock<Sender<String>> = OnceLock::new();
        let writer = WRITER.get_or_init(|| {
            let (tx, rx) = channel::<String>();
            crate::spawn(move || {
                while let Ok(mut text) = rx.recv() {
                    while let Ok(newer) = rx.try_recv() {
                        text = newer;
                    }
                    if let Err(e) = keystore::write(&text) {
                        eprintln!("nook: saving passwords: {e}");
                    }
                }
            });
            tx
        });
        let _ = writer.send(self.to_json().to_string());
    }

    pub(crate) fn to_json(&self) -> Value {
        json!({ "logins": self.logins, "never": self.never, "keys": self.keys })
    }

    /// Another Nook's, from its to_json(), instead of these. Written when this returns.
    #[cfg(target_os = "windows")]
    pub(crate) fn replace(&mut self, with: Value) -> Result<(), String> {
        let mut new = Vault::new();
        new.loaded(Ok(with));
        keystore::write(&new.to_json().to_string())?;
        *self = new;
        Ok(())
    }

    /// Logins from a CSV file (Chrome, Brave, Edge, Firefox, Bitwarden exports). Returns how many were new or changed.
    pub(crate) fn import_csv(&mut self, text: &str, now: u64) -> usize {
        let rows = parse_csv(text);
        let Some((head, rows)) = rows.split_first().filter(|_| self.ready()) else { return 0 };
        let col = |names: &[&str]| head.iter().position(|h| names.contains(&h.trim().to_lowercase().as_str()));
        let (Some(u), Some(n), Some(p)) =
            (col(&["url", "login_uri", "website", "origin"]), col(&["username", "login_username", "user", "login"]), col(&["password", "login_password"]))
        else {
            return 0;
        };
        let mut changed = 0;
        for row in rows {
            let get = |i: usize| row.get(i).map_or("", |s| s.as_str());
            let (user, pass) = (get(n), get(p));
            let Some(origin) = store::origin(get(u).trim()).filter(|_| !pass.is_empty()) else { continue };
            if !self.logins.iter().any(|l| l["origin"] == origin.as_str() && l["username"] == user && l["password"] == pass) {
                self.remember(&origin, user, pass, now);
                changed += 1;
            }
        }
        changed
    }

    /// Chrome's export format, which every password manager imports.
    pub(crate) fn to_csv(&self) -> String {
        let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        let mut out = String::from("name,url,username,password,note\n");
        for l in &self.logins {
            let s = |k: &str| l[k].as_str().unwrap_or("").to_string();
            let name = store::host(&s("origin")).unwrap_or("").to_string();
            out += &[q(&name), q(&s("origin")), q(&s("username")), q(&s("password")), q("")].join(",");
            out.push('\n');
        }
        out
    }
}

/// Reads the keystore on a thread (it can be slow, or ask you to unlock it) and reports to the event loop.
pub(crate) fn load(proxy: EventLoopProxy<Msg>) {
    crate::spawn(move || {
        let result = keystore::read().and_then(|text| match text {
            None => Ok(json!({})),
            Some(t) => serde_json::from_str(&t).map_err(|e| format!("saved passwords are unreadable ({e})")),
        });
        let _ = proxy.send_event(Msg::Vault(result));
    });
}

/// Fills a login into the page, only if it's still on the login's site: `location` can't be faked by the page,
/// and the password is only used inside that check.
pub(crate) fn fill_script(login: &Value) -> String {
    let (origin, user, pass) = (&login["origin"], &login["username"], &login["password"]);
    format!("if (location.origin + '/' === {origin}) window.__nookFill?.({user}, {pass});")
}

/// RFC 4180: quoted fields may hold commas, quotes ("") and line breaks.
fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut field, mut quoted) = (Vec::new(), Vec::new(), String::new(), false);
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = chars.next() {
        match (quoted, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            (true, '"') => quoted = false,
            (true, c) => field.push(c),
            (false, '"') => quoted = true,
            (false, ',') => row.push(std::mem::take(&mut field)),
            (false, '\n') => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            (false, '\r') => {}
            (false, c) => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

#[cfg(target_os = "windows")]
mod keystore {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};

    fn path() -> Result<std::path::PathBuf, String> {
        crate::store::file("passwords.dat").ok_or_else(|| "no folder for Nook's data".into())
    }

    /// DPAPI: in and out of a blob only this Windows user can decrypt.
    fn crypt(data: &[u8], protect: bool) -> Result<Vec<u8>, String> {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        unsafe {
            let done = if protect {
                CryptProtectData(&input, windows::core::w!("Nook passwords"), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
            } else {
                CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
            };
            done.map_err(|e| e.message())?;
            let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            LocalFree(Some(HLOCAL(out.pbData.cast())));
            Ok(bytes)
        }
    }

    pub(super) fn read() -> Result<Option<String>, String> {
        let bytes = match std::fs::read(path()?) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.to_string()),
        };
        String::from_utf8(crypt(&bytes, false)?).map(Some).map_err(|e| e.to_string())
    }

    pub(super) fn write(text: &str) -> Result<(), String> {
        let (path, data) = (path()?, crypt(text.as_bytes(), true)?);
        let tmp = path.with_extension("tmp");
        std::fs::create_dir_all(path.parent().unwrap_or(&path)).and_then(|_| std::fs::write(&tmp, data)).and_then(|_| std::fs::rename(&tmp, &path)).map_err(|e| e.to_string())
    }
}

#[cfg(target_os = "macos")]
mod keystore {
    use std::ffi::c_void;
    const SERVICE: &str = "Nook";
    const ACCOUNT: &str = "passwords";
    const NOT_FOUND: i32 = -25300; // errSecItemNotFound

    // The plain C Keychain calls (deprecated for SecItem*, which needs CoreFoundation dictionaries; still there).
    #[link(name = "Security", kind = "framework")]
    unsafe extern "C" {
        fn SecKeychainFindGenericPassword(keychain: *const c_void, slen: u32, service: *const u8, alen: u32, account: *const u8, plen: *mut u32, pw: *mut *mut c_void, item: *mut *mut c_void) -> i32;
        fn SecKeychainAddGenericPassword(keychain: *const c_void, slen: u32, service: *const u8, alen: u32, account: *const u8, plen: u32, pw: *const c_void, item: *mut *mut c_void) -> i32;
        fn SecKeychainItemModifyAttributesAndData(item: *mut c_void, attrs: *const c_void, len: u32, data: *const c_void) -> i32;
        fn SecKeychainItemFreeContent(attrs: *const c_void, data: *mut c_void) -> i32;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(cf: *const c_void);
    }

    /// The item and, when asked for, its data.
    unsafe fn find(data: bool) -> Result<Option<(*mut c_void, Option<Vec<u8>>)>, String> {
        let (mut len, mut pw, mut item) = (0u32, std::ptr::null_mut(), std::ptr::null_mut());
        let (lp, pp) = if data { (&mut len as *mut u32, &mut pw as *mut *mut c_void) } else { (std::ptr::null_mut(), std::ptr::null_mut()) };
        let status = unsafe { SecKeychainFindGenericPassword(std::ptr::null(), SERVICE.len() as u32, SERVICE.as_ptr(), ACCOUNT.len() as u32, ACCOUNT.as_ptr(), lp, pp, &mut item) };
        match status {
            0 => {
                let bytes = data.then(|| unsafe { std::slice::from_raw_parts(pw as *const u8, len as usize).to_vec() });
                if data {
                    unsafe { SecKeychainItemFreeContent(std::ptr::null(), pw) };
                }
                Ok(Some((item, bytes)))
            }
            NOT_FOUND => Ok(None),
            e => Err(format!("Keychain error {e}")),
        }
    }

    pub(super) fn read() -> Result<Option<String>, String> {
        match unsafe { find(true)? } {
            None => Ok(None),
            Some((item, bytes)) => {
                unsafe { CFRelease(item) };
                String::from_utf8(bytes.unwrap_or_default()).map(Some).map_err(|e| e.to_string())
            }
        }
    }

    pub(super) fn write(text: &str) -> Result<(), String> {
        let status = unsafe {
            match find(false)? {
                Some((item, _)) => {
                    let s = SecKeychainItemModifyAttributesAndData(item, std::ptr::null(), text.len() as u32, text.as_ptr().cast());
                    CFRelease(item);
                    s
                }
                None => SecKeychainAddGenericPassword(std::ptr::null(), SERVICE.len() as u32, SERVICE.as_ptr(), ACCOUNT.len() as u32, ACCOUNT.as_ptr(), text.len() as u32, text.as_ptr().cast(), std::ptr::null_mut()),
            }
        };
        if status == 0 { Ok(()) } else { Err(format!("Keychain error {status}")) }
    }
}

#[cfg(target_os = "linux")]
mod keystore {
    //! libsecret, opened when needed: WebKitGTK already depends on it, so it's there wherever Nook runs, and
    //! Nook needs no build-time library for it.
    use std::ffi::{c_char, c_int, c_void, CStr};
    use std::ptr::{null, null_mut};

    #[repr(C)]
    struct Attribute {
        name: *const c_char,
        kind: c_int, // SECRET_SCHEMA_ATTRIBUTE_STRING = 0
    }
    #[repr(C)]
    struct Schema {
        name: *const c_char,
        flags: c_int,
        attributes: [Attribute; 32],
        reserved: c_int,
        reserved_ptrs: [*mut c_void; 7],
    }
    #[repr(C)]
    struct GError {
        domain: u32,
        code: c_int,
        message: *const c_char,
    }
    type Store = unsafe extern "C" fn(*const Schema, *const c_char, *const c_char, *const c_char, *mut c_void, *mut *mut GError, ...) -> c_int;
    type Lookup = unsafe extern "C" fn(*const Schema, *mut c_void, *mut *mut GError, ...) -> *mut c_char;
    type Free = unsafe extern "C" fn(*mut c_char);
    type ErrorFree = unsafe extern "C" fn(*mut GError);
    unsafe extern "C" {
        fn dlopen(file: *const c_char, mode: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    struct Lib {
        store: Store,
        lookup: Lookup,
        free: Free,
        error_free: ErrorFree,
    }

    fn lib() -> Result<Lib, String> {
        unsafe {
            let h = dlopen(c"libsecret-1.so.0".as_ptr(), 2 /* RTLD_NOW */);
            if h.is_null() {
                return Err("libsecret isn't installed, so there's no keyring to keep passwords in".into());
            }
            let sym = |name: &CStr| {
                let p = dlsym(h, name.as_ptr());
                (!p.is_null()).then_some(p).ok_or_else(|| format!("libsecret has no {name:?}"))
            };
            Ok(Lib {
                store: std::mem::transmute::<*mut c_void, Store>(sym(c"secret_password_store_sync")?),
                lookup: std::mem::transmute::<*mut c_void, Lookup>(sym(c"secret_password_lookup_sync")?),
                free: std::mem::transmute::<*mut c_void, Free>(sym(c"secret_password_free")?),
                error_free: std::mem::transmute::<*mut c_void, ErrorFree>(sym(c"g_error_free")?),
            })
        }
    }

    fn schema() -> Schema {
        let mut attributes: [Attribute; 32] = std::array::from_fn(|_| Attribute { name: null(), kind: 0 });
        attributes[0].name = c"app".as_ptr();
        Schema { name: c"dev.nook.Passwords".as_ptr(), flags: 0, attributes, reserved: 0, reserved_ptrs: [null_mut(); 7] }
    }

    unsafe fn error(lib: &Lib, e: *mut GError) -> String {
        let text = unsafe { CStr::from_ptr((*e).message).to_string_lossy().into_owned() };
        unsafe { (lib.error_free)(e) };
        format!("the keyring didn't answer ({text})")
    }

    pub(super) fn read() -> Result<Option<String>, String> {
        let (lib, schema, mut err) = (lib()?, schema(), null_mut());
        unsafe {
            let p = (lib.lookup)(&schema, null_mut(), &mut err, c"app".as_ptr(), c"nook".as_ptr(), null::<c_char>());
            if !err.is_null() {
                return Err(error(&lib, err));
            }
            if p.is_null() {
                return Ok(None);
            }
            let text = CStr::from_ptr(p).to_string_lossy().into_owned();
            (lib.free)(p);
            Ok(Some(text))
        }
    }

    pub(super) fn write(text: &str) -> Result<(), String> {
        let (lib, schema, mut err) = (lib()?, schema(), null_mut());
        let text = std::ffi::CString::new(text).map_err(|e| e.to_string())?;
        unsafe {
            let ok = (lib.store)(&schema, null(), c"Nook passwords".as_ptr(), text.as_ptr(), null_mut(), &mut err, c"app".as_ptr(), c"nook".as_ptr(), null::<c_char>());
            if !err.is_null() {
                return Err(error(&lib, err));
            }
            if ok == 0 { Err("the keyring didn't save the passwords".into()) } else { Ok(()) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vault() -> Vault {
        let mut v = Vault::new();
        v.loaded(Ok(json!({ "logins": [{ "origin": "https://a.com/", "username": "me", "password": "pw", "time": 1 }], "never": ["https://no.com/"] })));
        v
    }

    #[test]
    fn offers_and_remembers() {
        let mut v = vault();
        assert_eq!(v.offer("https://a.com/", "me", "pw"), None, "already saved");
        assert_eq!(v.offer("https://a.com/", "me", "new"), Some(Offer::Update));
        assert_eq!(v.offer("https://a.com/", "you", "pw"), Some(Offer::Save));
        assert_eq!(v.offer("https://no.com/", "me", "pw"), None, "never for this site");
        assert_eq!(v.offer("https://b.com/", "me", ""), None, "no password");
        v.remember("https://a.com/", "me", "new", 5);
        v.remember("https://b.com/", "", "x", 5);
        assert_eq!(v.logins.len(), 2);
        assert_eq!(v.matching("https://a.com/")[0].1["password"], "new");
        let mut loading = Vault::new();
        assert_eq!(loading.offer("https://a.com/", "me", "pw"), None, "nothing until it's read");
        loading.loaded(Err("no keyring".into()));
        assert_eq!(loading.to_page()["status"], "no keyring");
    }

    #[test]
    fn fills_only_on_the_same_site() {
        let s = fill_script(&json!({ "origin": "https://a.com/", "username": "me\"');", "password": "p</script>" }));
        assert!(s.starts_with("if (location.origin + '/' === \"https://a.com/\") window.__nookFill?.(\"me\\\"');\", \"p</script>\");"), "{s}");
    }

    #[test]
    fn csv_round_trip() {
        let mut v = vault();
        // Firefox's columns, a quoted comma, quote and line break, a BOM, and rows to skip.
        let csv = "\u{feff}\"url\",\"username\",\"password\",\"httpRealm\"\r\n\"https://c.com/login\",\"x,y\",\"p\"\"q\nr\",\"\"\r\nandroid://app,u,p,\nhttps://d.com,u,,\nhttps://a.com,me,pw,\n";
        assert_eq!(v.import_csv(csv, 9), 1, "one new; the empty password, the app and the one already saved are skipped");
        let c = &v.matching("https://c.com/")[0].1;
        assert_eq!((c["username"].as_str(), c["password"].as_str()), (Some("x,y"), Some("p\"q\nr")));
        let mut back = Vault::new();
        back.loaded(Ok(json!({})));
        assert_eq!(back.import_csv(&v.to_csv(), 9), 2, "Chrome's format reads back");
        assert_eq!(back.logins.iter().map(|l| l["password"].clone()).collect::<Vec<_>>(), v.logins.iter().map(|l| l["password"].clone()).collect::<Vec<_>>());
        assert_eq!(Vault::new().import_csv("name,note\na,b\n", 1), 0, "no url or password column");
    }
}

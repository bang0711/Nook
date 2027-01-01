//! Everything in this Nook in one file, and back (Settings › Get started; Windows): what Nook saved, the cookies that keep you
//! signed in, your passwords, and what sites and extensions keep here. Whoever can open that file is signed in as you, so it's
//! locked with a password. Taking one in replaces what's here: it waits in INCOMING until Nook has started again (`arrive`), as
//! the engine holds on to its files.
//! shortcut: not on Linux and macOS, whose engines keep these elsewhere; the cookies, through wry, would be the start there.

use crate::*;
use std::{fs, path::Path};
use windows::Win32::Security::Cryptography::*;

const FILES: &[&str] = &["settings.json", "bookmarks.json", "history.json", "history-older.jsonl", "sites.json", "start.json", "start.jpg", "session.json", "downloads.json", "extensions.json"];
const SITES: &str = "web/EBWebView/Default/IndexedDB";
const FOLDERS: &[&str] = &["extensions", "web/EBWebView/Default/Local Storage", SITES, "web/EBWebView/Default/Local Extension Settings"];
/// shortcut: a site that keeps more than this in a database stays behind (videos to watch offline, say); Settings says so.
const MAX_SITE: u64 = 20 << 20;
const INCOMING: &str = "incoming";
/// In the file beside those: the secrets, and where its Nook kept them (extensions.json has whole paths).
const PASSWORDS: &str = "passwords";
const COOKIES: &str = "cookies";
const HOME: &str = "home";

const NO_PAGE: &str = "Open a window that isn’t private first.";

type Files = Vec<(String, Vec<u8>)>;

pub(crate) enum Event {
    /// The cookies, to go in the file at this path, locked with this password.
    Cookies(PathBuf, String, Result<Value, String>),
    Saved(Result<PathBuf, String>),
    /// What was in one: its passwords and cookies. The rest waits in INCOMING.
    Opened(Result<(Value, Value), String>),
    /// The cookies are in: start again.
    Ready,
}

const MAGIC: &[u8; 16] = b"Nook profile 1\r\n";
const ROUNDS: u64 = 600_000;

/// AES-256-GCM with a key made from the password, by Windows. `tag` is checked when opening, and made when not.
fn crypt(password: &str, salt: &[u8], data: &[u8], tag: &mut [u8; 16], open: bool) -> Result<Vec<u8>, String> {
    let (mut secret, mut key, mut out, mut size) = ([0u8; 32], BCRYPT_KEY_HANDLE::default(), vec![0u8; data.len()], 0);
    // Each file has a salt, and so a key, of its own: the nonce can be the same.
    let (mut nonce, mut magic) = ([0u8; 12], *MAGIC);
    let info = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
        cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
        dwInfoVersion: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION,
        pbNonce: nonce.as_mut_ptr(),
        cbNonce: 12,
        pbAuthData: magic.as_mut_ptr(),
        cbAuthData: 16,
        pbTag: tag.as_mut_ptr(),
        cbTag: 16,
        ..Default::default()
    };
    let (info, flags) = (Some((&raw const info).cast()), BCRYPT_FLAGS(0));
    // SAFETY: every buffer outlives the calls and comes with its size; the key is destroyed.
    let done = unsafe {
        BCryptDeriveKeyPBKDF2(BCRYPT_HMAC_SHA256_ALG_HANDLE, Some(password.as_bytes()), Some(salt), ROUNDS, &mut secret, 0)
            .ok()
            .and_then(|_| BCryptGenerateSymmetricKey(BCRYPT_AES_GCM_ALG_HANDLE, &mut key, None, &secret, 0).ok())
            .and_then(|_| {
                let done = if open { BCryptDecrypt(key, Some(data), info, None, Some(&mut out), &mut size, flags) } else { BCryptEncrypt(key, Some(data), info, None, Some(&mut out), &mut size, flags) };
                let _ = BCryptDestroyKey(key);
                done.ok()
            })
    };
    done.map(|_| out).map_err(|e| e.message())
}

fn lock(password: &str, data: &[u8]) -> Result<Vec<u8>, String> {
    let (mut salt, mut tag) = ([0u8; 16], [0u8; 16]);
    // SAFETY: Windows fills our buffer.
    unsafe { BCryptGenRandom(None, &mut salt, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok().map_err(|e| e.message())?;
    let body = crypt(password, &salt, data, &mut tag, false)?;
    Ok([MAGIC, &salt, &tag, &body[..]].concat())
}

fn unlock(password: &str, file: &[u8]) -> Result<Vec<u8>, String> {
    let rest = file.strip_prefix(MAGIC).filter(|r| r.len() > 32).ok_or("That isn’t a Nook profile.")?;
    let ((salt, rest), mut tag) = (rest.split_at(16), [0u8; 16]);
    tag.copy_from_slice(&rest[..16]);
    crypt(password, salt, &rest[16..], &mut tag, true).map_err(|_| "That password doesn’t open it, or the file is damaged.".into())
}

/// Each file as the length of its name, its name, its length, and itself.
fn pack(files: &Files) -> Vec<u8> {
    let mut out = Vec::with_capacity(files.iter().map(|f| f.0.len() + f.1.len() + 16).sum());
    for (name, bytes) in files {
        for part in [name.as_bytes(), bytes] {
            out.extend((part.len() as u64).to_le_bytes());
            out.extend(part);
        }
    }
    out
}

fn unpack(mut rest: &[u8]) -> Option<Files> {
    let mut next = || {
        let (size, after) = rest.split_first_chunk::<8>()?;
        let (part, after) = after.split_at_checked(usize::try_from(u64::from_le_bytes(*size)).ok()?)?;
        rest = after;
        Some((part, after.is_empty()))
    };
    let mut files = Files::new();
    loop {
        let (name, (bytes, last)) = (String::from_utf8(next()?.0.to_vec()).ok()?, next()?);
        files.push((name, bytes.to_vec()));
        if last {
            return Some(files);
        }
    }
}

/// Whether a profile may put a file there: nowhere but in the places above.
fn belongs(name: &str) -> bool {
    FILES.contains(&name)
        || FOLDERS.iter().filter_map(|f| name.strip_prefix(f)?.strip_prefix('/')).any(|rest| rest.split('/').all(|part| !part.is_empty() && part != "." && part != ".." && !part.contains(['\\', ':'])))
}

fn size(path: &Path) -> u64 {
    fs::read_dir(path).map_or_else(|_| fs::metadata(path).map_or(0, |m| m.len()), |d| d.flatten().map(|f| size(&f.path())).sum())
}

fn add(files: &mut Files, dir: &Path, name: &str) -> std::io::Result<()> {
    let path = dir.join(name);
    if path.is_dir() {
        for entry in fs::read_dir(&path)? {
            let inner = entry?.file_name().to_string_lossy().into_owned();
            // LOCK is empty, and the engine's alone. A site's two folders have the same name up to the last dot.
            let site = || inner.rsplit_once('.').map_or(&*inner, |n| n.0).to_string();
            if inner == "LOCK" || name == SITES && ["leveldb", "blob"].iter().map(|end| size(&path.join(format!("{}.{end}", site())))).sum::<u64>() > MAX_SITE {
                continue;
            }
            add(files, dir, &format!("{name}/{inner}"))?;
        }
    } else {
        match fs::read(&path) {
            Ok(bytes) => files.push((name.into(), bytes)),
            // Never there, or the engine was done with it just now.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// Writes what's in `dir` to the file `to`.
fn save(dir: &Path, to: &Path, password: &str, passwords: &str, cookies: &Value) -> Result<(), String> {
    let mut files: Files = vec![(PASSWORDS.into(), passwords.into()), (COOKIES.into(), cookies.to_string().into()), (HOME.into(), dir.to_string_lossy().into_owned().into())];
    FILES.iter().chain(FOLDERS).try_for_each(|name| add(&mut files, dir, name)).map_err(|e| format!("Nook couldn’t read everything ({e}). Try again."))?;
    let locked = lock(password, &pack(&files))?;
    let part = update::sibling(to, "part");
    fs::write(&part, locked).and_then(|_| fs::rename(&part, to)).map_err(|e| {
        let _ = fs::remove_file(&part);
        format!("It couldn’t be saved there ({e}).")
    })
}

/// Opens the file `from`, and puts all but its passwords and cookies, which it gives, in `dir`'s INCOMING.
fn open(dir: &Path, from: &Path, password: &str) -> Result<(Value, Value), String> {
    let files = unpack(&unlock(password, &fs::read(from).map_err(|e| e.to_string())?)?).ok_or("The file is damaged.")?;
    let text = |name: &str| files.iter().find(|f| f.0 == name).map(|f| String::from_utf8_lossy(&f.1).into_owned()).unwrap_or_default();
    let read = |name: &str| serde_json::from_str::<Value>(&text(name)).map_err(|_| "The file is damaged.");
    let (passwords, cookies, home) = (read(PASSWORDS)?, read(COOKIES)?, text(HOME));
    let (ready, making) = (dir.join(INCOMING), dir.join("incoming.part"));
    let put = || {
        for old in [&ready, &making] {
            if old.exists() {
                fs::remove_dir_all(old)?;
            }
        }
        for (name, bytes) in files.iter().filter(|f| belongs(&f.0)) {
            let (path, changed) = (making.join(name), at_home(name, bytes, Path::new(&home), dir));
            fs::create_dir_all(path.parent().unwrap_or(&making))?;
            fs::write(path, changed.as_deref().unwrap_or(bytes))?;
        }
        // What the profile has: `arrive` takes away the rest, and can start over if it's cut off.
        let has: Vec<&str> = FILES.iter().chain(FOLDERS).copied().filter(|n| making.join(n).exists()).collect();
        fs::write(making.join("has"), has.join("\n"))?;
        fs::rename(&making, &ready) // whole, or not at all
    };
    put().map_err(|e: std::io::Error| format!("Nook couldn’t save what’s in it ({e})."))?;
    Ok((passwords, cookies))
}

/// The folders named in a file, as they are on this computer.
fn at_home(name: &str, bytes: &[u8], then: &Path, now: &Path) -> Option<Vec<u8>> {
    let mut v: Value = serde_json::from_slice(bytes).ok()?;
    match name {
        "settings.json" => {
            for key in ["download_dir", "ai_folder"] {
                if !v[key].as_str().is_some_and(|f| Path::new(f).is_dir()) {
                    v[key] = "".into();
                }
            }
        }
        "extensions.json" => {
            for e in v.as_array_mut()? {
                let folder = e["folder"].as_str().and_then(|f| Path::new(f).strip_prefix(then).ok()).map(|f| now.join(f).to_string_lossy().into_owned());
                e["folder"] = folder.unwrap_or_default().into();
            }
        }
        _ => return None,
    }
    Some(v.to_string().into())
}

/// At startup, before anything reads them: puts an imported profile's files in place.
pub(crate) fn arrive(dir: &Path) {
    let from = dir.join(INCOMING);
    let Ok(has) = fs::read_to_string(from.join("has")) else { return };
    for name in FOLDERS.iter().chain(FILES) {
        let (new, now) = (from.join(name), dir.join(name));
        let there = new.exists();
        if !there && has.lines().any(|h| h == *name) {
            continue; // moved already, the last time
        }
        let put = || {
            match fs::metadata(&now) {
                Ok(m) if m.is_dir() => fs::remove_dir_all(&now)?,
                Ok(_) => fs::remove_file(&now)?,
                Err(_) => {}
            }
            if there {
                fs::create_dir_all(now.parent().unwrap_or(dir))?;
                fs::rename(&new, &now)?;
            }
            Ok::<_, std::io::Error>(())
        };
        // The Nook before this one may still be closing, and its engine after it.
        let mut tries = 0;
        while let Err(e) = put() {
            tries += 1;
            if tries == 50 {
                eprintln!("nook: {} from the imported profile: {e}", now.display());
                return; // the next start goes on from here
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    let _ = fs::remove_dir_all(&from);
}

/// A cookie as the engine gave it, as it takes it: one for a single host needs an address instead of a domain.
fn cookie(c: &Value) -> Value {
    let mut out = json!({});
    for key in ["name", "value", "path", "secure", "httpOnly", "sameSite", "priority", "sourceScheme", "sourcePort", "partitionKey"] {
        if !c[key].is_null() {
            out[key] = c[key].clone();
        }
    }
    if c["session"] != true {
        out["expires"] = c["expires"].clone();
    }
    let domain = c["domain"].as_str().unwrap_or("");
    if domain.starts_with('.') {
        out["domain"] = domain.into();
    } else {
        out["url"] = format!("{}://{domain}{}", if c["secure"] == true { "https" } else { "http" }, c["path"].as_str().unwrap_or("/")).into();
    }
    out
}

impl App {
    /// From Settings: "export:<password>", "pick", "import:<password>".
    pub(crate) fn profile_message(&mut self, arg: &str) -> wry::Result<()> {
        let (cmd, password) = arg.split_once(':').unwrap_or((arg, ""));
        let downloads = downloads::place(&self.s.settings);
        let proxy = self.s.proxy.clone();
        match cmd {
            "export" => {
                let Some(path) = save_dialog(&downloads.join("My Nook.nookprofile")) else { return self.profile_says(json!({})) };
                if !self.s.vault.ready() {
                    return self.profile_says(json!({ "error": "Your passwords can’t be read, so the file wouldn’t have everything." }));
                }
                self.save(true);
                let password = password.to_string();
                let told = move |cookies| drop(proxy.send_event(Msg::Profile(Event::Cookies(path, password, cookies))));
                match self.ext_view() {
                    Some(view) => ask_engine(view, "Storage.getCookies", &json!({}), told),
                    None => told(Err(NO_PAGE.into())),
                }
            }
            "pick" => {
                if let Some(path) = open_dialog(&downloads, "Nook profiles", "*.nookprofile") {
                    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    self.profile = Some(path);
                    return self.profile_says(json!({ "picked": name }));
                }
            }
            "import" => {
                if let (Some(path), Some(dir), password) = (self.profile.clone(), store::config_dir(), password.to_string()) {
                    crate::spawn(move || drop(proxy.send_event(Msg::Profile(Event::Opened(open(&dir, &path, &password))))));
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn profile_says(&self, what: Value) -> wry::Result<()> {
        self.tell_pages("settings", &format!("window.__nookProfile?.({what})"))
    }

    pub(crate) fn profile_event(&mut self, event: Event) -> wry::Result<()> {
        let proxy = self.s.proxy.clone();
        let error = match event {
            Event::Cookies(path, password, Ok(cookies)) => {
                let (dir, passwords) = (store::config_dir().unwrap_or_default(), self.s.vault.to_json().to_string());
                crate::spawn(move || {
                    let done = save(&dir, &path, &password, &passwords, &cookies["cookies"]).map(|_| path);
                    let _ = proxy.send_event(Msg::Profile(Event::Saved(done)));
                });
                return Ok(());
            }
            Event::Saved(Ok(path)) => return self.profile_says(json!({ "saved": path })),
            Event::Opened(Ok((passwords, cookies))) => {
                let done = match self.ext_view() {
                    Some(_) => self.s.vault.replace(passwords).map_err(|e| format!("Your passwords couldn’t be saved ({e}).")),
                    None => Err(NO_PAGE.into()),
                };
                match (done, self.ext_view()) {
                    (Ok(()), Some(view)) => {
                        let all = cookies.as_array().cloned().unwrap_or_default();
                        ask_engine(view, "Network.clearBrowserCookies", &json!({}), |_| ());
                        // One by one: the engine turns down a whole list for one cookie it doesn't like.
                        all.iter().for_each(|c| ask_engine(view, "Network.setCookie", &cookie(c), |_| ()));
                        // Answered once it's done with those.
                        ask_engine(view, "Storage.getCookies", &json!({}), move |_| drop(proxy.send_event(Msg::Profile(Event::Ready))));
                        return Ok(());
                    }
                    (done, _) => {
                        let _ = store::file(INCOMING).map(fs::remove_dir_all);
                        done.err().unwrap_or_default()
                    }
                }
            }
            Event::Ready => {
                if update::relaunch() {
                    self.wins.clear(); // the event loop exits once no window is left
                    return Ok(());
                }
                "Close Nook and open it again to finish.".into()
            }
            Event::Cookies(.., Err(e)) | Event::Saved(Err(e)) | Event::Opened(Err(e)) => e,
        };
        self.profile_says(json!({ "error": error }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_password_opens_it() {
        let data = b"signed in".repeat(1000);
        let locked = lock("correct horse", &data).unwrap();
        assert!(!locked.windows(9).any(|w| w == b"signed in"));
        assert_eq!(unlock("correct horse", &locked), Ok(data.clone()));
        assert!(unlock("correct horsf", &locked).is_err());
        assert_ne!(lock("correct horse", &data).unwrap(), locked, "another salt each time");
        for at in [3, 20, 40, locked.len() - 1] {
            let mut changed = locked.clone();
            changed[at] ^= 1;
            assert!(unlock("correct horse", &changed).is_err(), "a changed byte at {at}");
        }
        assert!(unlock("x", b"PK").is_err() && unlock("x", MAGIC).is_err());
    }

    #[test]
    fn files_go_only_where_they_belong() {
        for ok in ["settings.json", "extensions/a/b.js", "web/EBWebView/Default/Local Storage/leveldb/1.log"] {
            assert!(belongs(ok), "{ok}");
        }
        for bad in ["passwords.dat", "nook.exe", "extensions", "extensions/", "extensions/../../x", r"extensions/..\..\x", "extensions/C:/x", "extensions//x", "/settings.json", "extensionsx/a", "web/x"] {
            assert!(!belongs(bad), "{bad}");
        }
        let files: Files = vec![("a".into(), vec![1, 2]), ("b".into(), vec![])];
        let packed = pack(&files);
        assert_eq!(unpack(&packed), Some(files));
        assert!((0..packed.len()).all(|n| unpack(&packed[..n]).is_none_or(|f| f.len() == 1)), "cut off");
        assert_eq!(unpack(&[255; 20]), None);
    }

    #[test]
    fn a_profile_moves_to_another_nook() {
        let all = std::env::temp_dir().join(format!("nook-profile-{}", std::process::id()));
        let (a, b, file) = (all.join("a"), all.join("b"), all.join("p.nookprofile"));
        let put = |dir: &Path, name: &str, text: &str| {
            fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
            fs::write(dir.join(name), text).unwrap();
        };
        let text = |name: &str| fs::read_to_string(b.join(name)).unwrap_or_default();
        put(&a, "settings.json", r#"{"theme":"dark","download_dir":"Q:\\gone"}"#);
        put(&a, "extensions.json", &json!([{ "key": "k", "folder": a.join("extensions").join("k-1") }]).to_string());
        put(&a, "extensions/k-1/manifest.json", "{}");
        put(&a, "passwords.dat", "only for this computer");
        put(&a, &format!("{SITES}/https_a.com_0.indexeddb.leveldb/LOCK"), "");
        put(&a, &format!("{SITES}/https_a.com_0.indexeddb.leveldb/1.log"), "a");
        put(&a, &format!("{SITES}/https_big.com_0.indexeddb.leveldb/1.log"), "big");
        put(&a, &format!("{SITES}/https_big.com_0.indexeddb.blob/1"), &"x".repeat(MAX_SITE as usize));
        put(&b, "settings.json", "{}");
        put(&b, "bookmarks.json", "[1]");
        put(&b, &format!("{SITES}/https_b.com_0.indexeddb.leveldb/1.log"), "b");
        put(&b, "passwords.dat", "b's");

        save(&a, &file, "pass word", r#"{"logins":[1]}"#, &json!([2])).unwrap();
        assert!(open(&b, &file, "wrong").is_err() && !b.join(INCOMING).exists());
        assert_eq!(open(&b, &file, "pass word"), Ok((json!({ "logins": [1] }), json!([2]))));
        assert_eq!(text("settings.json"), "{}", "nothing changes before the restart");
        arrive(&b);
        let settings: Value = serde_json::from_str(&text("settings.json")).unwrap();
        assert_eq!(settings, json!({ "theme": "dark", "download_dir": "", "ai_folder": "" }));
        assert!(text("extensions.json").contains(&json!(b.join("extensions").join("k-1")).to_string()));
        assert_eq!((text("extensions/k-1/manifest.json").as_str(), text("bookmarks.json").as_str(), text("passwords.dat").as_str()), ("{}", "", "b's"));
        let sites: Vec<_> = fs::read_dir(b.join(SITES)).unwrap().map(|f| f.unwrap().file_name()).collect();
        assert_eq!(sites, ["https_a.com_0.indexeddb.leveldb"]);
        assert!(!b.join(INCOMING).exists() && !b.join(SITES).join("https_a.com_0.indexeddb.leveldb/LOCK").exists());
        fs::remove_dir_all(&all).unwrap();
    }

    #[test]
    fn cookies_for_one_host_stay_so() {
        let c = json!({ "name": "__Host-a", "value": "1", "domain": "accounts.example", "path": "/", "secure": true, "session": true, "expires": -1, "size": 9 });
        assert_eq!(cookie(&c), json!({ "name": "__Host-a", "value": "1", "url": "https://accounts.example/", "path": "/", "secure": true }));
        let c = cookie(&json!({ "name": "b", "value": "", "domain": ".example", "path": "/", "secure": false, "session": false, "expires": 5.5 }));
        assert_eq!((&c["domain"], &c["expires"], &c["url"]), (&json!(".example"), &json!(5.5), &Value::Null));
    }
}

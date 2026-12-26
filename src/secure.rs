//! "Always use secure connections" (Settings › Security), like Chrome's HTTPS-First mode, which the engines don't
//! offer to apps. A page's http:// address is tried as https:// first (the system's curl checks it answers, with
//! a valid certificate); when it doesn't, Nook warns before loading it (insecure.html), unless you chose to
//! continue to that site earlier this session.
use crate::*;
use std::{sync::Mutex, time::Instant};

/// Sites you continued to this session.
static ALLOWED: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Sites whose https:// worked this session: their other http:// links go straight to https://, unchecked.
static SECURE: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Addresses just upgraded (host, http:// address, when): a site whose https:// page sends you back to http://
/// gets the warning instead of a loop.
static UPGRADED: Mutex<Vec<(String, String, Instant)>> = Mutex::new(Vec::new());
const RECENT: Duration = Duration::from_secs(5); // a redirect loop bounces within a second or two

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// "Continue to site" on the warning: http:// is fine for this site until Nook closes.
pub(crate) fn allow(url: &str) {
    if let Some(host) = store::host(url).map(str::to_ascii_lowercase) {
        lock(&ALLOWED).push(host);
    }
}

/// The navigation handler's check of a tab's address. True lets it load; false means Nook took over, and sends
/// Msg::Redirect with the https:// address or the warning page once it knows which. `mode` is one of store::SECURE,
/// `doh` the secure DNS address in use, so the check doesn't look the site up where your network can see.
pub(crate) fn check(url: &str, mode: &str, doh: Option<&str>, tab: u32, proxy: &EventLoopProxy<Msg>) -> bool {
    let Some(rest) = url.strip_prefix("http://") else { return true };
    if mode == "off" || internal(url).is_some() || (mode == "public" && store::private_host(url)) {
        return true;
    }
    let Some(host) = store::host(url).map(str::to_ascii_lowercase) else { return true };
    if lock(&ALLOWED).contains(&host) {
        return true;
    }
    let warning = format!("{}#{url}", page("insecure"));
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let port = authority.rsplit_once(']').map_or(authority, |(_, after)| after).contains(':');
    let looped = {
        let mut upgraded = lock(&UPGRADED);
        upgraded.retain(|(.., at)| at.elapsed() < RECENT);
        upgraded.iter().any(|(_, u, _)| u == url) || upgraded.iter().filter(|(h, ..)| *h == host).count() >= 3
    };
    // A site on its own port rarely has https:// on that port: straight to the warning, as for a loop.
    if port || looped {
        return proxy.send_event(Msg::Redirect(tab, warning)).is_err();
    }
    let (https, url, doh, proxy) = (format!("https://{rest}"), url.to_string(), doh.map(String::from), proxy.clone());
    if lock(&SECURE).contains(&host) {
        lock(&UPGRADED).push((host, url, Instant::now()));
        return proxy.send_event(Msg::Redirect(tab, https)).is_err();
    }
    std::thread::spawn(move || {
        let ok = answers(&https, doh.as_deref());
        if ok {
            lock(&SECURE).push(host.clone());
            lock(&UPGRADED).push((host, url, Instant::now()));
        }
        let _ = proxy.send_event(Msg::Redirect(tab, if ok { https } else { warning }));
    });
    false
}

/// Whether an https:// address answers with a certificate the system trusts (any HTTP status will do).
fn answers(url: &str, doh: Option<&str>) -> bool {
    let mut curl = std::process::Command::new("curl");
    curl.args(["-s", "-o", if cfg!(windows) { "NUL" } else { "/dev/null" }, "-I", "--proto", "=https", "--max-time", "6", "-A", "Mozilla/5.0"]);
    if let Some(doh) = doh {
        curl.args(["--doh-url", doh]);
    }
    #[cfg(target_os = "windows")]
    {
        // Windows' TLS fails when it can't reach a certificate's revocation list; WebView2 lets that pass too.
        curl.arg("--ssl-revoke-best-effort");
        std::os::windows::process::CommandExt::creation_flags(&mut curl, 0x0800_0000); // CREATE_NO_WINDOW
    }
    curl.arg(url).status().is_ok_and(|s| s.success())
}

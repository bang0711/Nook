//! Shields' page protections, as scripts each tab gets in every frame before the page's own: "Block scripts"
//! and "Block fingerprinting". Both skip Nook's pages and sites with Shields down (as they were when the tab
//! opened: the Shields switch reopens its tab).
use crate::*;
use std::hash::{BuildHasher, RandomState};
use std::sync::OnceLock;

/// The start of each script: stop on Nook's pages and on Shields-down sites. `site` is the top page's host, also
/// inside its frames (ancestorOrigins), so a site's ads frames get the same treatment as the site.
fn guard(down: &[String]) -> String {
    format!(
        "let top = location.hostname; \
         if (location.ancestorOrigins?.length) try {{ top = new URL(location.ancestorOrigins[location.ancestorOrigins.length - 1]).hostname; }} catch {{}} /* a sandboxed page is at \"null\" */ \
         if (location.protocol === 'nook:' || {}.some((s) => top === s || top.endsWith('.' + s))) return;",
        Value::from(down.to_vec())
    )
}

/// Block scripts: a Content-Security-Policy of `script-src 'none'`, put in the page's <head> as soon as the
/// parser makes it, before its first script runs (the observer's callback comes first). The page's scripts,
/// inline handlers and javascript: links stop; Nook's own scripts aren't the page's, so they keep working.
pub(crate) fn scripts_js(down: &[String]) -> String {
    format!(
        "(() => {{ {} \
         const put = () => {{ if (!document.head) return false; const m = document.createElement('meta'); m.httpEquiv = 'Content-Security-Policy'; m.content = \"script-src 'none'\"; document.head.prepend(m); return true; }}; \
         if (!put()) {{ const o = new MutationObserver(() => {{ if (put()) o.disconnect(); }}); o.observe(document, {{ childList: true, subtree: true }}); }} }})()",
        guard(down)
    )
}

/// YouTube without video ads (js/youtube.js), except where Shields are down.
pub(crate) fn youtube_js(down: &[String]) -> String {
    format!("(() => {{ {} {YOUTUBE_JS} }})()", guard(down))
}

/// This run's secret, so the noise differs per session as well as per site (Brave's "farbling"). Long, as a page can work its own
/// site's key out and would otherwise find it by trying, and with it every other site's.
fn seed() -> String {
    static SEED: OnceLock<[u64; 2]> = OnceLock::new();
    let [a, b] = *SEED.get_or_init(|| [random(), random()]);
    format!("[{}, {}, {}, {}]", a as u32, a >> 32, b as u32, b >> 32)
}

/// A number nobody can guess.
pub(crate) fn random() -> u64 {
    RandomState::new().hash_one(std::process::id())
}

/// Block fingerprinting, like Brave's standard mode: what canvas, WebGL and audio reveal gets tiny changes, the
/// same on a site for the whole session and different on every other site, so pages still work but can't
/// recognize you across sites or sessions; the processor count is lowered at random. What's rare about the computer
/// is told as what's common: a usual graphics card from the same maker, 8 GB of memory, a full battery, plain Edge.
// shortcut: off Windows, workers aren't covered; shared and service workers nowhere. WebGPU still tells the card's family.
pub(crate) fn fingerprint_js(down: &[String]) -> String {
    format!("(() => {{ {} const SEED = {}; {}}})()", guard(down), seed(), FARBLE)
}

/// The same for a worker on the page at `url`, with the rest of what its pages are told (pages' scripts don't reach workers).
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn worker_js(url: &str, s: &Settings) -> String {
    let mut js = String::new();
    if s.fingerprinting && s.shields_up(url) && let Some(host) = store::host(url) {
        js += &format!("(() => {{ const top = {}; const SEED = {}; {FARBLE}}})();", Value::from(host), seed());
    }
    if s.one_language {
        js += ONE_LANGUAGE_JS;
    }
    if s.gpc {
        js += GPC_JS;
    }
    js
}

/// A browser's list of its names, in a request's header, without the one only apps on WebView2 have.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn plain_brands(list: &str) -> String {
    list.split(", ").filter(|b| !b.starts_with("\"Microsoft Edge WebView2\"")).collect::<Vec<_>>().join(", ")
}

/// Windows: what scripts in pages can't do. Each request's headers say what the scripts do, and workers get theirs: the engine
/// holds each new one until it has them. As the settings were when the tab opened, like the scripts.
#[cfg(target_os = "windows")]
pub(crate) fn install(view: &WebView, s: &Settings) {
    use webview2_com::{DevToolsProtocolEventReceivedEventHandler, Microsoft::Web::WebView2::Win32::*, WebResourceRequestedEventHandler, take_pwstr};
    use windows::core::{HSTRING, Interface, PWSTR, w};
    use wry::WebViewExtWindows;
    if !(s.fingerprinting || s.one_language || s.gpc || s.dnt) {
        return;
    }
    let source = |page: &ICoreWebView2| {
        let mut url = PWSTR::null();
        // SAFETY: a COM call on the live webview that raised the event; `take_pwstr` frees the string.
        unsafe { page.Source(&mut url) }.map(|_| take_pwstr(url)).unwrap_or_default()
    };
    let (webview, mut token) = (view.webview(), Default::default());
    let settings = s.clone();
    let handler = WebResourceRequestedEventHandler::create(Box::new(move |page, args| {
        let (Some(page), Some(args)) = (page, args) else { return Ok(()) };
        // SAFETY: COM calls on the request WebView2 handed us.
        unsafe {
            let headers = args.Request()?.Headers()?;
            if settings.dnt {
                headers.SetHeader(w!("DNT"), w!("1"))?;
            }
            if settings.gpc {
                headers.SetHeader(w!("Sec-GPC"), w!("1"))?;
            }
            if settings.fingerprinting && settings.shields_up(&source(&page)) {
                for name in [w!("sec-ch-ua"), w!("sec-ch-ua-full-version-list")] {
                    let mut list = PWSTR::null();
                    if headers.GetHeader(name, &mut list).is_ok() {
                        headers.SetHeader(name, &HSTRING::from(plain_brands(&take_pwstr(list))))?;
                    }
                }
                for name in [w!("device-memory"), w!("sec-ch-device-memory")] {
                    let mut there = Default::default();
                    headers.Contains(name, &mut there)?;
                    if there.as_bool() {
                        headers.SetHeader(name, w!("8"))?;
                    }
                }
            }
        }
        Ok(())
    }));
    // SAFETY: COM calls on a live webview. The "*" filter is also added for ad blocking; adding it twice is fine.
    let _ = unsafe { webview.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL).and_then(|_| webview.add_WebResourceRequested(&handler, &mut token)) };
    if !(s.fingerprinting || s.one_language || s.gpc) {
        return;
    }
    // Frames from other sites are processes of their own, which have to be asked for their workers too.
    let watch = json!({ "autoAttach": true, "waitForDebuggerOnStart": true, "flatten": true, "filter": [{ "type": "worker" }, { "type": "iframe" }] });
    let (settings, again) = (s.clone(), watch.clone());
    let handler = DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |page, args| {
        let (Some(page), Some(args)) = (page, args) else { return Ok(()) };
        let mut event = PWSTR::null();
        // SAFETY: as above.
        unsafe { args.ParameterObjectAsJson(&mut event)? };
        let event: Value = serde_json::from_str(&take_pwstr(event)).unwrap_or_default();
        let Some(session) = event["sessionId"].as_str() else { return Ok(()) };
        if event["targetInfo"]["type"] == "worker" {
            tell_engine(&page, session, "Runtime.evaluate", &json!({ "expression": worker_js(&source(&page), &settings) }));
        }
        tell_engine(&page, session, "Target.setAutoAttach", &again);
        tell_engine(&page, session, "Runtime.runIfWaitingForDebugger", &json!({})); // whatever became of the others
        Ok(())
    }));
    // SAFETY: COM calls on a live webview, on the UI thread that owns it.
    let heard = unsafe { webview.GetDevToolsProtocolEventReceiver(w!("Target.attachedToTarget")).and_then(|r| r.add_DevToolsProtocolEventReceived(&handler, &mut token)) };
    // Only if someone lets them go on: they wait until then. An engine from before sessions could be told of (2022) can't.
    if heard.is_ok() && webview.cast::<ICoreWebView2_11>().is_ok() {
        tell_engine(&webview, "", "Target.setAutoAttach", &watch);
    }
}

const FARBLE: &str = r#"
  // What's used after the page's own scripts ran, as it was before: with its own in their place, it could see the real values.
  const { apply, defineProperty, getOwnPropertyDescriptor: described } = Reflect, { floor, imul } = Math, Bytes = Uint8Array, Off = self.OffscreenCanvas;
  const own = (proto, name, how) => { const d = proto && described(proto, name), f = d && (how ? d[how] : d.get || d.value); return f && ((self, ...args) => apply(f, self, args)); };
  const typed = Object.getPrototypeOf(Bytes.prototype), size = own(typed, 'length'), pixels = own(self.ImageData?.prototype, 'data');
  // This site's key: XTEA over its name, which doesn't lead back to SEED.
  const site = top.split('.').slice(-2).join('.');
  let key = site.length, half = 0;
  for (let i = 0; i < site.length; i++) {
    key ^= site.charCodeAt(i);
    for (let n = 0, sum = 0; n < 32; n++) {
      key = (key + (((half << 4 ^ half >>> 5) + half) ^ (sum + SEED[sum & 3]))) >>> 0;
      sum = (sum + 0x9e3779b9) >>> 0;
      half = (half + (((key << 4 ^ key >>> 5) + key) ^ (sum + SEED[sum >>> 11 & 3]))) >>> 0;
    }
  }
  const rand = (k) => { let y = (key ^ imul(k + 1, 0x9e3779b1)) >>> 0; y ^= y << 13; y ^= y >>> 17; y ^= y << 5; return (y >>> 0) / 4294967296; };
  // Replaces a method with one that looks native (a proxy of the original). `make` gets the original, and both take (this, arguments).
  const wrap = (proto, name, make) => {
    const orig = proto && proto[name];
    if (typeof orig !== 'function') return;
    const fn = make((self, args) => apply(orig, self, args));
    defineProperty(proto, name, { writable: true, configurable: true, ...described(proto, name), value: new Proxy(orig, { __proto__: null, apply: (_, self, args) => fn(self, args) }) });
  };
  // The same for a value: `make` gets the real one.
  const give = (proto, name, make) => {
    const was = proto && described(proto, name);
    if (was?.get) defineProperty(proto, name, { ...was, get: new Proxy(was.get, { __proto__: null, apply: (get, self) => make(apply(get, self, [])) }) });
  };
  // Flips the lowest bit of a few pixels, at places that depend on the site and the image's size.
  // shortcut: a page that draws a picture it knows can find the places, as in any browser whose noise stays the same; Brave's also depends on the picture.
  const noise = (d) => { const n = size(d) >> 2; if (!n) return; for (let k = 0; k < 10; k++) d[floor(rand(k) * n) * 4 + (k % 3)] ^= 1; };
  const canvases = [[self.HTMLCanvasElement, self.CanvasRenderingContext2D], [Off, self.OffscreenCanvasRenderingContext2D]].map(([c, g]) => ({
    width: own(c?.prototype, 'width'), height: own(c?.prototype, 'height'), widen: own(c?.prototype, 'width', 'set'), heighten: own(c?.prototype, 'height', 'set'),
    context: own(c?.prototype, 'getContext'), draw: own(g?.prototype, 'drawImage'), read: own(g?.prototype, 'getImageData'), put: own(g?.prototype, 'putImageData'),
  }));
  const element = own(self.Document?.prototype, 'createElement');
  // Canvas exports come from a noisy copy, so the page's own canvas stays as it drew it.
  const copy = (canvas, off) => {
    const is = canvases[off], w = is.width(canvas), h = is.height(canvas);
    if (!w || !h) return canvas;
    const c = off ? new Off(w, h) : element(document, 'canvas');
    is.widen(c, w); is.heighten(c, h);
    const g = is.context(c, '2d');
    if (!g) return canvas;
    is.draw(g, canvas, 0, 0);
    const img = is.read(g, 0, 0, w, h);
    noise(pixels(img));
    is.put(g, img, 0, 0);
    return c;
  };
  for (const c of [self.CanvasRenderingContext2D, self.OffscreenCanvasRenderingContext2D]) wrap(c?.prototype, 'getImageData', (orig) => (self, a) => { const img = orig(self, a); noise(pixels(img)); return img; });
  for (const [canvas, name, off] of [[self.HTMLCanvasElement, 'toDataURL', 0], [self.HTMLCanvasElement, 'toBlob', 0], [Off, 'convertToBlob', 1]]) {
    wrap(canvas?.prototype, name, (orig) => (self, a) => orig(copy(self, off), a));
  }
  // A card many have, from the same maker, so pages that pick their quality by it still pick well. (WebKit tells none.)
  const cards = { NVIDIA: 'NVIDIA GeForce RTX 3060 (0x00002504)', AMD: 'AMD Radeon(TM) Graphics (0x00001638)', Intel: 'Intel(R) UHD Graphics 630 (0x00003E9B)' };
  const match = own(RegExp.prototype, 'exec'), kind = own(typed, Symbol.toStringTag), buffer = own(typed, 'buffer'), from = own(typed, 'byteOffset'), long = own(typed, 'byteLength');
  for (const gl of [self.WebGLRenderingContext, self.WebGL2RenderingContext]) {
    wrap(gl?.prototype, 'readPixels', (orig) => (self, a) => { const r = orig(self, a), d = a[6]; if (kind(d)) noise(new Bytes(buffer(d), from(d), long(d))); return r; });
    wrap(gl?.prototype, 'getParameter', (orig) => (self, a) => {
      const r = orig(self, a), maker = a[0] === 37446 && match(/^ANGLE \((NVIDIA|AMD|Intel), /, r)?.[1]; // UNMASKED_RENDERER_WEBGL
      return maker ? `ANGLE (${maker}, ${cards[maker]} Direct3D11 vs_5_0 ps_5_0, D3D11)` : r;
    });
  }
  // Audio: every sample scaled by the same tiny amount (far below hearing), once per buffer.
  const scale = 1 + (rand(20) - 0.5) * 1e-4, seen = new WeakSet(), has = own(WeakSet.prototype, 'has'), add = own(WeakSet.prototype, 'add'), channel = own(self.AudioBuffer?.prototype, 'getChannelData');
  const quiet = (d) => { if (!has(seen, d)) { add(seen, d); for (let i = 0, n = size(d); i < n; i++) d[i] *= scale; } return d; };
  wrap(self.AudioBuffer?.prototype, 'getChannelData', (orig) => (self, a) => quiet(orig(self, a)));
  wrap(self.AudioBuffer?.prototype, 'copyFromChannel', (orig) => (self, a) => { if (a.length > 1) quiet(channel(self, a[1])); return orig(self, a); });
  wrap(self.AnalyserNode?.prototype, 'getFloatFrequencyData', (orig) => (self, a) => { const r = orig(self, a); for (let i = 0, n = size(a[0]); i < n; i++) a[0][i] *= scale; return r; });
  // Between 2 and the real count of processors.
  const nav = Object.getPrototypeOf(navigator), cores = navigator.hardwareConcurrency;
  if (cores > 2) give(nav, 'hardwareConcurrency', () => 2 + floor(rand(21) * (cores - 1)));
  give(nav, 'deviceMemory', () => 8);
  for (const [name, full] of Object.entries({ charging: true, chargingTime: 0, dischargingTime: Infinity, level: 1 })) give(self.BatteryManager?.prototype, name, () => full);
  // Edge's names without "Microsoft Edge WebView2", which only apps like Nook have. (Headers: install.)
  const names = self.NavigatorUAData?.prototype, plain = (list) => list.filter((b) => b.brand !== 'Microsoft Edge WebView2');
  const all = (v) => { for (const k of ['brands', 'fullVersionList']) if (v[k]) v[k] = plain(v[k]); return v; };
  let brands;
  give(names, 'brands', (list) => brands ??= Object.freeze(plain(list)));
  wrap(names, 'getHighEntropyValues', (orig) => (self, a) => orig(self, a).then(all));
  wrap(names, 'toJSON', (orig) => (self, a) => all(orig(self, a)));
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workers_and_headers() {
        let mut s = Settings::default();
        let js = worker_js("https://www.a.com/x", &s);
        assert!(js.contains("top = \"www.a.com\"") && js.contains("languages") && js.contains("globalPrivacyControl"));
        s.shields_down.push("a.com".into());
        let js = worker_js("https://www.a.com/x", &s);
        assert!(!js.contains("SEED") && js.contains("languages"), "Shields down");
        assert_eq!(plain_brands(r#""Microsoft Edge WebView2";v="159", "Chromium";v="159", "Not/A)Brand";v="8""#), r#""Chromium";v="159", "Not/A)Brand";v="8""#);
        assert_eq!(plain_brands(r#""Chromium";v="159""#), r#""Chromium";v="159""#);
    }
}

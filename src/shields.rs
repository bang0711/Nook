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
        "const top = location.ancestorOrigins?.length ? new URL(location.ancestorOrigins[location.ancestorOrigins.length - 1]).hostname : location.hostname; \
         if (location.protocol === 'nook:' || /^nook\\.[a-z]+$/.test(location.hostname) || {}.some((s) => top === s || top.endsWith('.' + s))) return;",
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

/// This run's secret, so the noise differs per session as well as per site (Brave's "farbling").
fn seed() -> u32 {
    static SEED: OnceLock<u32> = OnceLock::new();
    *SEED.get_or_init(|| random() as u32)
}

/// A number nobody can guess.
pub(crate) fn random() -> u64 {
    RandomState::new().hash_one(std::process::id())
}

/// Block fingerprinting, like Brave's standard mode: what canvas, WebGL and audio reveal gets tiny changes, the
/// same on a site for the whole session and different on every other site, so pages still work but can't
/// recognize you across sites or sessions; the processor count is lowered at random.
// shortcut: workers and OffscreenCanvas aren't covered, nor a canvas read through a fresh about:blank frame.
pub(crate) fn fingerprint_js(down: &[String]) -> String {
    format!("(() => {{ {} const SEED = {}; {}}})()", guard(down), seed(), FARBLE)
}

const FARBLE: &str = r#"
  const site = top.split('.').slice(-2).join('.');
  let key = SEED >>> 0;
  for (let i = 0; i < site.length; i++) key = Math.imul(key ^ site.charCodeAt(i), 16777619) >>> 0;
  const rand = (k) => { let y = (key ^ Math.imul(k + 1, 0x9e3779b1)) >>> 0; y ^= y << 13; y ^= y >>> 17; y ^= y << 5; return (y >>> 0) / 4294967296; };
  // Replaces a method with one that looks native (a proxy of the original).
  const wrap = (proto, name, make) => {
    const orig = proto && proto[name];
    if (typeof orig !== 'function') return;
    const fn = make(orig);
    Object.defineProperty(proto, name, { value: new Proxy(orig, { apply: (_, self, args) => fn.apply(self, args) }), writable: true, configurable: true });
  };
  // Flips the lowest bit of a few pixels, at places that depend on the site and the image's size.
  const noise = (d) => { const n = d.length >> 2; if (!n) return; for (let k = 0; k < 10; k++) d[Math.floor(rand(k) * n) * 4 + (k % 3)] ^= 1; };
  const getImageData = CanvasRenderingContext2D.prototype.getImageData;
  wrap(CanvasRenderingContext2D.prototype, 'getImageData', (orig) => function (...a) { const img = orig.apply(this, a); noise(img.data); return img; });
  // Canvas exports come from a noisy copy, so the page's own canvas stays as it drew it.
  const copy = (canvas) => {
    if (!canvas.width || !canvas.height) return canvas;
    const c = document.createElement('canvas');
    c.width = canvas.width; c.height = canvas.height;
    const g = c.getContext('2d');
    if (!g) return canvas;
    g.drawImage(canvas, 0, 0);
    const img = getImageData.call(g, 0, 0, c.width, c.height);
    noise(img.data);
    g.putImageData(img, 0, 0);
    return c;
  };
  for (const name of ['toDataURL', 'toBlob']) wrap(HTMLCanvasElement.prototype, name, (orig) => function (...a) { return orig.apply(copy(this), a); });
  for (const gl of [window.WebGLRenderingContext, window.WebGL2RenderingContext]) {
    wrap(gl?.prototype, 'readPixels', (orig) => function (...a) { const r = orig.apply(this, a); if (ArrayBuffer.isView(a[6])) noise(new Uint8Array(a[6].buffer, a[6].byteOffset, a[6].byteLength)); return r; });
  }
  // Audio: every sample scaled by the same tiny amount (far below hearing), once per buffer.
  const scale = 1 + (rand(20) - 0.5) * 1e-4, seen = new WeakSet();
  const quiet = (d) => { if (!seen.has(d)) { seen.add(d); for (let i = 0; i < d.length; i++) d[i] *= scale; } return d; };
  wrap(window.AudioBuffer?.prototype, 'getChannelData', (orig) => function (...a) { return quiet(orig.apply(this, a)); });
  wrap(window.AnalyserNode?.prototype, 'getFloatFrequencyData', (orig) => function (...a) { const r = orig.apply(this, a); for (let i = 0; i < a[0].length; i++) a[0][i] *= scale; return r; });
  // Between 2 and the real count of processors.
  const cores = navigator.hardwareConcurrency;
  if (cores > 2) {
    const fake = 2 + Math.floor(rand(21) * (cores - 1));
    const get = Object.getOwnPropertyDescriptor(Navigator.prototype, 'hardwareConcurrency').get;
    Object.defineProperty(Navigator.prototype, 'hardwareConcurrency', { get: new Proxy(get, { apply: () => fake }), configurable: true });
  }
"#;

// "Install as an app" (apps.rs): what the site says about itself as one, in its manifest or else in the page. The icons most
// fit for a 256 px one first.
(async () => {
  const meta = (name) => document.querySelector(`meta[name="${name}" i], meta[property="${name}" i]`)?.content;
  const link = document.querySelector('link[rel~="manifest" i]')?.href, here = location.href.split('#')[0];
  let m = {};
  if (link) try { m = await (await fetch(link, { credentials: 'include', signal: AbortSignal.timeout(3000) })).json() || {}; } catch {}
  const full = (url, base) => { try { return new URL(url, base).href; } catch { return here; } };
  const wide = (sizes) => Math.max(0, ...String(sizes || '').split(/\s+/).map((s) => /^any$/i.test(s) ? 256 : parseInt(s) || 0));
  const icons = [];
  for (const i of Array.isArray(m.icons) ? m.icons : []) if (i?.src && !/^\s*(maskable|monochrome)\s*$/i.test(i.purpose || '')) icons.push([full(i.src, link), wide(i.sizes)]);
  for (const l of document.querySelectorAll('link[rel~="apple-touch-icon" i], link[rel~="icon" i]')) icons.push([l.href, wide(l.getAttribute('sizes')) || (/apple/i.test(l.rel) ? 180 : /\.svg/i.test(l.href) ? 256 : 32)]);
  icons.push([full('/favicon.ico', here), 16]);
  const order = (w) => w >= 180 ? w - 1e6 : -w; // the smallest that's big enough, else the biggest
  icons.sort((a, b) => order(a[1]) - order(b[1]));
  const name = [m.short_name, m.name, meta('application-name'), meta('apple-mobile-web-app-title'), meta('og:site_name')].find((n) => typeof n === 'string' && n.trim());
  window.ipc.postMessage('app-info:' + JSON.stringify({ name, url: m.start_url ? full(m.start_url, link) : here, icons: icons.slice(0, 4).map((i) => i[0]) }));
})();

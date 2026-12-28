(() => {
  if (window.top !== window) return;
  const LIMIT = 2000;
  // CSS Custom Highlights colour matches without touching the page's DOM; without them, select the current one.
  const painter = window.CSS && CSS.highlights && window.Highlight;
  let query = '', hits = [], at = -1, host = null, map = null;
  const report = () => window.ipc.postMessage('found:' + (at + 1) + ',' + hits.length);

  // Reader mode covers the page (reader.js): then it's what's searched, and it scrolls by itself.
  const reader = () => document.querySelector('nook-reader')?.shadowRoot?.querySelector('main');
  const scrolled = () => reader()?.scrollTop ?? scrollY;

  function collect() {
    const out = [], needle = query.toLowerCase();
    const skip = /^(SCRIPT|STYLE|NOSCRIPT|TEMPLATE|TEXTAREA)$/;
    const walk = document.createTreeWalker(reader() || document.body || document.documentElement, NodeFilter.SHOW_TEXT,
      { acceptNode: (n) => skip.test(n.parentNode.nodeName) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT });
    // shortcut: matches within one text node only, and toLowerCase can shift offsets for a few letters (İ); fine for find.
    for (let n; out.length < LIMIT && (n = walk.nextNode());) {
      const text = n.data.toLowerCase();
      for (let i = text.indexOf(needle); i >= 0 && out.length < LIMIT; i = text.indexOf(needle, i + needle.length)) {
        const range = new Range();
        range.setStart(n, i);
        range.setEnd(n, i + needle.length);
        const box = range.getBoundingClientRect();
        if (box.width || box.height) out.push({ range, y: box.top + scrolled() }); // skips hidden text
      }
    }
    return out;
  }

  // Style sheets made this way, not with innerHTML or <style>: sites can forbid those (YouTube: Trusted Types).
  const sheet = (css) => { const made = new CSSStyleSheet(); made.replaceSync(css); return made; };
  const colours = sheet('::highlight(nook-find){background-color:#ffe168;color:#1d1a10}::highlight(nook-find-now){background-color:#ff9440;color:#1d1a10}');

  function paint() {
    if (painter) {
      CSS.highlights.set('nook-find', new Highlight(...hits.map((h) => h.range)));
      CSS.highlights.set('nook-find-now', new Highlight(...(at >= 0 ? [hits[at].range] : [])));
      const root = reader()?.getRootNode() || document;
      if (!root.adoptedStyleSheets.includes(colours)) root.adoptedStyleSheets = [...root.adoptedStyleSheets, colours];
    }
    if (!hits.length) return host?.remove();
    if (!host) {
      host = document.createElement('nook-findmap');
      host.style.cssText = 'all:initial!important;display:block!important;position:fixed!important;top:0!important;right:0!important;bottom:0!important;width:12px!important;z-index:2147483646!important;pointer-events:none!important';
      map = host.attachShadow({ mode: 'closed' });
      map.adoptedStyleSheets = [sheet('i{position:absolute;right:2px;width:8px;height:3px;margin-top:-1px;border-radius:2px;background:#e8b800;pointer-events:auto;cursor:pointer}i.now{height:5px;margin-top:-2px;background:#ff7a1a;z-index:1}')];
    }
    const height = Math.max((reader() || document.documentElement).scrollHeight, innerHeight);
    map.replaceChildren();
    hits.forEach((h, k) => {
      const mark = document.createElement('i');
      mark.style.top = (h.y / height * 100) + '%';
      if (k === at) mark.className = 'now';
      mark.onclick = () => go(k);
      map.append(mark);
    });
    document.documentElement.append(host);
  }

  function go(k) {
    at = k;
    paint();
    const { range } = hits[at];
    if (!painter) { getSelection().removeAllRanges(); getSelection().addRange(range); }
    range.startContainer.parentElement?.scrollIntoView({ block: 'center', inline: 'nearest' });
    report();
  }

  window.__nookFindRun = (q, backwards) => {
    if (q !== query || !hits.length) {
      query = q;
      hits = q ? collect() : [];
      // Start at the first match on screen or below, like other browsers.
      at = hits.length ? Math.max(0, hits.findIndex((h) => h.y >= scrolled())) : -1;
      if (at < 0) { paint(); return report(); }
      return go(at);
    }
    go((at + (backwards ? -1 : 1) + hits.length) % hits.length);
  };
})();

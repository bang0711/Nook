// Reader mode: says whether the page is an article ("reader:1"), and on __nookReader() shows just that, over the page,
// in a style of Nook's own ("reader:2"). It's built from the page's text again, tag by tag from a list, so nothing of
// the site's comes along but text, links and pictures. Main frame only.
(() => {
  if (window.top !== window || !/^https?:$/.test(location.protocol) || /^nook\./.test(location.host)) return;
  const LEAST = 1000; // characters of text that make an article
  const text = (n) => (n.textContent || '').replace(/\s+/g, ' ').trim();
  const linked = (n) => [...n.querySelectorAll('a')].reduce((sum, a) => sum + text(a).length, 0) / Math.max(1, text(n).length);
  const ASIDE = 'nav, aside, footer, form, dialog, [role=navigation], [role=complementary], [role=dialog], [hidden], [aria-hidden=true]';
  const CLUTTER = /(^|[\s_-])(ads?|advert\w*|promo\w*|sponsor\w*|share|sharing|social|related|recommend\w*|comments?|disqus|newsletter|subscribe|signup|sidebar|cookies?|consent|popup|modal|breadcrumbs?|toolbar|editsection|noprint)($|[\s_-])/i;
  const named = (n) => CLUTTER.test((n.getAttribute('class') || '') + ' ' + (n.id || ''));

  // The article: the innermost element with most of the page's running text in it, and nothing of it before.
  function article() {
    const own = (n) => [...n.childNodes].reduce((sum, c) => sum + (c.nodeType === 3 ? c.data.trim().length : 0), 0);
    const parts = [...document.querySelectorAll('p, div, font')].map((n) => [n, n.localName === 'p' ? text(n).length : own(n)])
      .filter(([n, length]) => length >= 80 && !n.closest(ASIDE) && linked(n) < .5);
    const within = (n) => parts.reduce((sum, [p, length]) => sum + (n.contains(p) ? length : 0), 0);
    const all = within(document);
    if (all < LEAST || (parts.length < 3 && all < 3 * LEAST)) return null;
    let root = [...document.querySelectorAll('article')].map((n) => [n, within(n)]).sort((a, b) => b[1] - a[1]).find(([, length]) => length > all / 2)?.[0] || document.body;
    for (let most = within(root);;) {
      const inner = [...root.children].find((c) => within(c) >= most * .75);
      if (!inner || inner.localName === 'p' || !inner.contains(parts.find(([p]) => root.contains(p))[0])) return root;
      root = inner;
    }
  }

  const KEEP = new Set('p h1 h2 h3 h4 h5 h6 ul ol li blockquote pre code em strong b i u s sub sup a img figure figcaption table thead tbody tr th td br hr dl dt dd mark small kbd q cite abbr'.split(' '));
  const DROP = new Set('script style noscript template button input select textarea iframe object embed svg canvas video audio link meta'.split(' '));
  const address = (value, kinds) => { try { const u = new URL(value, document.baseURI); return kinds.includes(u.protocol) ? u.href : ''; } catch { return ''; } };
  function picture(n) {
    const lazy = n.dataset.src || n.dataset.original || n.dataset.lazySrc || (n.dataset.srcset || '').trim().split(/\s/)[0];
    const real = n.currentSrc && !n.currentSrc.startsWith('data:') ? n.currentSrc : '';
    const src = address(real || lazy || n.src, ['https:', 'http:', 'data:']);
    if (!src || (real && n.complete && n.naturalWidth < 100)) return null; // an icon, a counter, or one that didn't load
    return Object.assign(document.createElement('img'), { src, alt: n.alt, loading: 'lazy' });
  }
  // Copies what's in `from` to `to`.
  function copy(from, to, title) {
    for (const n of from.childNodes) {
      if (n.nodeType === 3) { to.append(n.data); continue; }
      if (n.nodeType !== 1) continue;
      const tag = n.localName, size = text(n).length;
      if (DROP.has(tag) || n.matches(ASIDE) || getComputedStyle(n).display === 'none') continue;
      if (named(n) && size < text(from).length / 2) continue;
      if (/^h[12]$/.test(tag) && text(n) === title) continue;
      if (/^(ul|ol|div|section)$/.test(tag) && size && n.querySelectorAll('a').length > 2 && linked(n) > .6) continue; // links to elsewhere
      if (tag === 'img') { const img = picture(n); if (img) to.append(img); continue; }
      let into = to;
      if (KEEP.has(tag)) into = document.createElement(tag);
      else if (/^(div|section)$/.test(tag) && [...n.childNodes].some((c) => c.nodeType === 3 && c.data.trim())) into = document.createElement('p');
      if (tag === 'a') { const href = address(n.getAttribute('href') || '', ['https:', 'http:', 'mailto:']); if (href) into.href = href; }
      if (/^t[hd]$/.test(tag)) for (const k of ['colSpan', 'rowSpan']) if (n[k] > 1) into[k] = n[k];
      copy(n, into, title);
      if (into !== to && (into.childNodes.length || /^[bh]r$/.test(tag)) && (/^([bh]r|t[hd])$/.test(tag) || into.textContent.trim() || into.querySelector('img'))) to.append(into);
    }
  }

  const css = `
    :host { all: initial; position: fixed; inset: 0; z-index: 2147483645; color-scheme: light; --bg: #fdfbfd; --text: #2b2633; --muted: #6f6878; --ring: #6d4dc9; --edge: rgb(40 20 60 / .12); --well: rgb(40 20 60 / .05); }
    @media (prefers-color-scheme: dark) { :host { color-scheme: dark; --bg: #211b25; --text: #e6e1eb; --muted: #a59eb0; --ring: #b49cff; --edge: rgb(255 255 255 / .12); --well: rgb(255 255 255 / .06); } }
    main { box-sizing: border-box; height: 100%; overflow-y: auto; padding: 56px 24px 120px; outline: 0; background: var(--bg); color: var(--text); font: 19px/1.7 Charter, 'Iowan Old Style', Georgia, 'Noto Serif', serif; overflow-wrap: break-word; }
    main > * { max-width: 680px; margin: 0 auto; }
    header { padding-bottom: 20px; margin-bottom: 28px !important; border-bottom: 1px solid var(--edge); }
    header p { margin: 0; color: var(--muted); font: 14px/1.5 system-ui, sans-serif; }
    h1, h2, h3, h4, h5, h6 { margin: 1.6em 0 .5em; line-height: 1.25; font-family: system-ui, sans-serif; font-weight: 650; text-wrap: balance; }
    h1 { font-size: 34px; } header h1 { margin: 8px 0 14px; } h2 { font-size: 25px; } h3 { font-size: 21px; } h4, h5, h6 { font-size: 18px; }
    p, ul, ol, dl, blockquote, pre, figure, table { margin: 0 0 1.15em; }
    li { margin-bottom: .35em; }
    a { color: var(--ring); text-decoration-thickness: 1px; text-underline-offset: 3px; }
    a:focus-visible { outline: 2px solid var(--ring); outline-offset: 2px; }
    img { display: block; max-width: 100%; height: auto; margin: 0 auto 1em; border-radius: 8px; }
    p img, li img, td img { display: inline-block; margin: 0; vertical-align: middle; }
    figure img { margin-bottom: 8px; }
    figcaption, small { color: var(--muted); font: 14px/1.5 system-ui, sans-serif; }
    blockquote { padding-left: 20px; border-left: 3px solid var(--ring); color: var(--muted); }
    pre, code, kbd { font: 15px/1.55 ui-monospace, Consolas, Menlo, monospace; }
    pre { padding: 14px 16px; overflow-x: auto; border-radius: 8px; background: var(--well); }
    :not(pre) > code { padding: 2px 5px; border-radius: 5px; background: var(--well); }
    table { display: block; overflow-x: auto; border-collapse: collapse; font: 15px/1.5 system-ui, sans-serif; }
    th, td { padding: 6px 10px; border: 1px solid var(--edge); text-align: start; vertical-align: top; }
    hr { height: 1px; margin: 2em 0; border: 0; background: var(--edge); }`;

  let host = null, before = null, sent = 0;
  const tell = (now) => { if (now !== sent) window.ipc.postMessage('reader:' + (sent = now)); };
  // Find in page starts over: what it found is on the other side now.
  const lost = () => window.__nookFindRun?.('', false);
  function open() {
    const root = article();
    if (!root) return tell(0);
    const meta = (...names) => names.map((n) => document.querySelector(`meta[property="${n}"], meta[name="${n}"]`)?.content?.trim()).find(Boolean) || '';
    const make = (tag, textContent) => Object.assign(document.createElement(tag), { textContent });
    const heads = [...document.querySelectorAll('h1')].map(text).filter(Boolean);
    const title = heads.length === 1 ? heads[0] : heads.filter((h) => h.length > 8 && document.title.includes(h)).sort((a, b) => b.length - a.length)[0] || meta('og:title') || document.title;
    const body = document.createElement('div'), head = document.createElement('header'), main = document.createElement('main');
    copy(root, body, title);
    // About 230 words a minute, or 500 characters where words have no spaces between them.
    const said = body.textContent, words = (said.match(/[^\s\u3040-\u30ff\u4e00-\u9fff]+/g) || []).length / 230 + (said.match(/[\u3040-\u30ff\u4e00-\u9fff]/g) || []).length / 500;
    const author = meta('author', 'article:author');
    head.append(make('p', location.host.replace(/^www\./, '')), make('h1', title),
      make('p', [author.length < 100 && !/^https?:/.test(author) && author, Math.max(1, Math.round(words)) + ' min read'].filter(Boolean).join(' · ')));
    main.append(head, body);
    main.tabIndex = -1;
    main.lang = document.documentElement.lang;
    main.dir = getComputedStyle(root).direction;
    host = document.createElement('nook-reader');
    const shade = host.attachShadow({ mode: 'open' }), sheet = new CSSStyleSheet(); // open: Find in page looks in it (find.js)
    sheet.replaceSync(css);
    shade.adoptedStyleSheets = [sheet];
    shade.append(main);
    before = document.documentElement.style.overflow;
    document.documentElement.style.overflow = 'hidden';
    document.documentElement.append(host);
    main.focus({ preventScroll: true });
    lost();
    tell(2);
  }
  function close() {
    if (!host) return;
    host.remove();
    host = null;
    lost();
    document.documentElement.style.overflow = before;
    tell(1);
  }
  window.__nookReader = () => host ? close() : open();
  addEventListener('keydown', (e) => { if (host && e.key === 'Escape') { e.stopImmediatePropagation(); close(); } }, true);

  // A site's front page is a list of articles, not one.
  const look = () => { if (!host) tell(location.pathname.length > 1 && article() ? 1 : 0); };
  let path = location.pathname, timer = 0;
  const later = (ms) => { clearTimeout(timer); timer = setTimeout(look, ms); };
  addEventListener('DOMContentLoaded', () => later(300));
  addEventListener('load', () => later(1000)); // what scripts added
  const moved = () => { if (path === location.pathname) return; path = location.pathname; close(); later(1500); };
  window.navigation ? navigation.addEventListener('currententrychange', moved) : addEventListener('popstate', moved);
})();

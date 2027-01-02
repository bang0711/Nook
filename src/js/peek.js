// Peek: Shift+click on a link opens it over this page, in a tab of its own (split.rs places it). Nook says which of the two
// this page is (window.__nookPeek): the one on top, where Esc closes it, or the one under it, which dims and shows the buttons.
(() => {
  if (window.top !== window) return;
  const post = (m) => window.ipc.postMessage(m);
  // Last of all, so a site with a use for Shift+click of its own keeps it.
  addEventListener('click', (e) => {
    if (!e.isTrusted || e.defaultPrevented || e.button || !e.shiftKey || e.ctrlKey || e.metaKey || e.altKey) return;
    const link = e.composedPath().find((n) => n.localName === 'a' && n.href);
    if (!link || !/^https?:/.test(link.href) || link.hasAttribute('download')) return;
    e.preventDefault();
    post('peek-link:' + link.href);
  });
  let part = null, layer = null;
  addEventListener('keydown', (e) => {
    if (!part || e.key !== 'Escape' || e.defaultPrevented || e.isComposing || document.fullscreenElement) return;
    e.preventDefault();
    post('peek-close');
  });

  // Made without innerHTML and <style>, as in corners.js.
  const div = (className, ...inside) => {
    const node = Object.assign(document.createElement('div'), { className });
    node.append(...inside);
    return node;
  };
  // Nook draws their tooltips, as the page on top would lie over one made here: it's told which button, or none.
  let timer = 0, tipped = false;
  const tip = (which) => { clearTimeout(timer); if (tipped || which !== '') post('peek-tip:' + which); tipped = which !== ''; };
  const button = (label, path, cmd, which) => {
    const NS = 'http://www.w3.org/2000/svg', svg = document.createElementNS(NS, 'svg'), line = document.createElementNS(NS, 'path');
    svg.setAttribute('viewBox', '0 0 16 16');
    line.setAttribute('d', path);
    svg.append(line);
    const node = Object.assign(document.createElement('button'), { type: 'button', ariaLabel: label, onclick: () => post(cmd), onpointerdown: () => tip(''),
      onpointerenter: () => { clearTimeout(timer); timer = setTimeout(tip, tipped ? 0 : 450, which); },
      onpointerleave: () => { clearTimeout(timer); timer = setTimeout(tip, 80, ''); } });
    node.append(svg);
    return node;
  };
  const make = () => {
    const host = document.createElement('nook-peek');
    host.style.cssText = 'all:initial!important;display:block!important;position:fixed!important;inset:0!important;z-index:2147483647!important';
    const root = host.attachShadow({ mode: 'closed' }), sheet = new CSSStyleSheet();
    sheet.replaceSync(`
      .dim, .frame, .side { position: absolute; }
      .dim { inset: 0; background: rgb(20 14 28 / .5); }
      .frame { border-radius: 12px; box-shadow: 0 0 0 1px rgb(255 255 255 / .14), 0 18px 60px rgb(0 0 0 / .45); }
      .side { display: flex; flex-direction: column; gap: 8px; }
      button { all: unset; box-sizing: border-box; width: 38px; height: 38px; padding: 11px; border-radius: 12px; color: #fff; cursor: pointer;
        background: rgb(30 26 36 / .72); -webkit-backdrop-filter: blur(18px) saturate(1.6); backdrop-filter: blur(18px) saturate(1.6); box-shadow: 0 0 0 1px rgb(255 255 255 / .14), 0 4px 16px rgb(0 0 0 / .3); }
      button:hover { background: rgb(74 64 90 / .9); }
      button:focus-visible { outline: 2px solid #fff; outline-offset: 2px; }
      svg { display: block; fill: none; stroke: currentColor; stroke-width: 1.5; stroke-linecap: round; stroke-linejoin: round; }
      @media (prefers-reduced-motion: no-preference) { .all { animation: in .16s ease-out; } @keyframes in { from { opacity: 0; } } }
    `);
    root.adoptedStyleSheets = [sheet];
    const dim = div('dim'), frame = div('frame');
    const side = div('side', button('Close', 'M4 4l8 8M12 4l-8 8', 'peek-close', 0), button('Open as a tab', 'M9 2.5h4.5V7m0-4.5L8 8m3.5 1.5v3a1 1 0 0 1-1 1h-7a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1h3', 'peek-tab', 1), button('Open side by side', 'M4 3h8a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM8 3v10', 'peek-split', 2));
    const all = div('all', dim, frame, side);
    root.append(all);
    dim.onclick = () => post('peek-close');
    // The page under it doesn't notice.
    host.addEventListener('wheel', (e) => e.preventDefault(), { passive: false });
    for (const type of ['click', 'contextmenu']) host.addEventListener(type, (e) => { e.preventDefault(); e.stopPropagation(); });
    return { host, all, frame, side };
  };
  // true: this page is the one on top. { x, y, w, h, zoom }: where that one is over this page, and this page's zoom. Nothing: neither.
  window.__nookPeek = (at) => {
    part = at;
    if (!at || at === true) {
      tip('');
      layer?.host.remove();
      layer = null;
      return;
    }
    layer ||= make();
    layer.all.style.zoom = 1 / at.zoom;
    layer.frame.style.cssText = `left:${at.x}px;top:${at.y}px;width:${at.w}px;height:${at.h}px`;
    layer.side.style.cssText = `left:${at.x + at.w + 14}px;top:${at.y}px`;
    if (!layer.host.isConnected) document.documentElement.insertBefore(layer.host, document.querySelector('nook-corners'));
  };
})();

// Page translation (translate.rs). Tells Nook the page's language; the rest waits until you ask for a translation. Then
// each run of text goes to Nook as it nears the screen, and comes back as plain text for the same text nodes. The page's
// links and other elements stay the same ones; those in one sentence may trade places, as words do between languages.
(() => {
  if (window.top !== window) return;
  const post = (m) => window.ipc.postMessage(m);
  const language = () => post('tr-lang:' + (document.documentElement?.lang || document.querySelector('meta[http-equiv="content-language" i]')?.content || '').trim());
  addEventListener('DOMContentLoaded', language);
  addEventListener('pageshow', (e) => { if (e.persisted) { stop(); language(); } }); // back to a page kept in memory

  const SKIP = 'script, style, noscript, template, textarea, input, select, code, pre, kbd, samp, svg, math, iframe, [translate=no], .notranslate';
  const skipped = (n) => n.isContentEditable || n.matches(SKIP);
  let run = 0, failed = false, near, watcher, nextId = 0, busy = 0, timer, most = 4000, atOnce = 5;
  let wrote = new WeakMap(); // text node -> { was, now }
  let queue = [];
  const asked = new Map(); // id -> the runs an answer is awaited for
  const known = new Map(); // a run's text -> its translation, for text that repeats or that the page puts back
  const fresh = new Set();
  const moved = []; // elements put in another order: each list as the page had it
  let roots = new Set(); // shadow roots being watched

  // Whether an element's text runs on with what's around it.
  const flows = (n) => /^(inline|contents|ruby)$/.test(getComputedStyle(n).display);
  const blockOf = (n) => {
    while (n.parentElement && flows(n)) n = n.parentElement;
    return n;
  };
  function look(node) {
    const start = node.nodeType === 3 ? node.parentElement : node;
    if (!start?.isConnected || start.closest(SKIP)) return;
    const see = (n) => { const b = blockOf(n); near.unobserve(b); near.observe(b); }; // again, so it reports even if it was in view
    if (node.nodeType === 3) return see(start);
    const walk = document.createTreeWalker(node, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT,
      (n) => n.nodeType === 1 && skipped(n) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT);
    const blocks = new Set();
    for (let n = walk.currentNode; n; n = walk.nextNode()) {
      if (n.nodeType === 3) { if (n.parentElement && /\p{L}/u.test(n.data)) blocks.add(n.parentElement); }
      else if (n.shadowRoot && !roots.has(n.shadowRoot)) inside(n.shadowRoot);
    }
    blocks.forEach(see);
  }
  function inside(root) {
    roots.add(root);
    watch(root);
    for (const n of root.children) look(n);
  }
  const watch = (root) => watcher.observe(root, { childList: true, characterData: true, subtree: true });

  // A block's text, in runs: what a line break, a block or something skipped cuts.
  function runsOf(block) {
    const runs = [];
    let now = [];
    const cut = () => { if (now.some(([n]) => /\p{L}/u.test(n.data))) runs.push(now); now = []; };
    let count = 0;
    const into = (el, unit) => {
      const pre = /^(pre|break-spaces)/.test(getComputedStyle(el).whiteSpace);
      for (const n of el.childNodes) {
        if (n.nodeType === 3) now.push([n, unit, pre]);
        else if (n.nodeType === 1) { if (n.localName === 'br' || skipped(n) || !flows(n)) cut(); else into(n, unit || ++count); }
      }
    };
    into(block, 0);
    cut();
    return runs;
  }
  function collect(block) {
    for (const nodes of runsOf(block)) {
      if (nodes.every(([n]) => wrote.get(n)?.now === n.data)) continue;
      const texts = nodes.map(([n, unit, pre]) => {
        const w = wrote.get(n), text = w?.now === n.data ? w.was : n.data;
        return [pre ? text : text.replace(/[^\S\xa0]+/g, ' '), unit];
      });
      // Numbered from 1 within the run, so the same text has the same key wherever it is.
      const units = [...new Set(texts.map(([, u]) => u).filter(Boolean))];
      for (const t of texts) t[1] = units.indexOf(t[1]) + 1;
      const parts = units.map((u, i) => { let n = nodes[texts.findIndex(([, k]) => k === i + 1)][0]; while (n.parentElement !== block) n = n.parentElement; return n; });
      const item = { parts, nodes: nodes.map(([n]) => n), seen: nodes.map(([n]) => n.data), texts, key: JSON.stringify(texts), size: texts.reduce((a, [t]) => a + t.length, 0) };
      if (known.has(item.key)) put(item, known.get(item.key));
      else if (item.size < 8000) queue.push(item);
    }
    clearTimeout(timer);
    timer = setTimeout(ask, 60);
  }
  function ask() {
    while (run && !failed && busy < atOnce && queue.length) {
      const items = [];
      for (let size = 0; queue.length && items.length < 50 && (!items.length || size + queue[0].size < most); size += items.at(-1).size) items.push(queue.shift());
      asked.set(++nextId, items);
      busy++;
      post('tr-text:' + JSON.stringify({ run, id: nextId, runs: items.map((i) => i.texts) }));
    }
  }
  // Puts elements that share a parent in the order given, in the places they have now.
  function arrange(parts) {
    const now = [...parts].sort((a, b) => a.compareDocumentPosition(b) & 4 ? -1 : 1);
    if (now.every((p, i) => p === parts[i]) || !parts.every((p) => p.isConnected && p.parentNode === parts[0].parentNode)) return false;
    const spots = now.map((p) => { const spot = document.createComment(''); p.replaceWith(spot); return spot; });
    spots.forEach((spot, i) => spot.replaceWith(parts[i]));
    return true;
  }
  function put({ parts, nodes, seen }, [answer, order]) {
    if (nodes.some((n, i) => n.data !== seen[i])) return; // the page changed it meanwhile
    // Moving these would restart them.
    if (!parts.some((p) => p.querySelector('video, audio, iframe, canvas')) && arrange(order.map((u) => parts[u - 1]))) moved.push(parts);
    // The spaces at its ends are the page's, not the translation's.
    const read = nodes.map((n, i) => i).filter((i) => answer[i].trim()).sort((a, b) => nodes[a].compareDocumentPosition(nodes[b]) & 4 ? -1 : 1);
    const lead = seen.join('').match(/^\s*/)[0], trail = seen.join('').match(/\s*$/)[0];
    nodes.forEach((n, i) => {
      const w = wrote.get(n), was = w?.now === n.data ? w.was : n.data;
      let now = answer[i];
      if (i === read[0]) now = lead + now.trimStart();
      if (i === read.at(-1)) now = now.trimEnd() + trail;
      wrote.set(n, { was, now });
      if (n.data !== now) n.data = now;
    });
  }

  function start(n) {
    run = n;
    failed = false;
    busy = 0;
    queue = [];
    asked.clear();
    if (!document.body) return; // Nook starts it again once the page has said its language
    near?.disconnect();
    watcher?.disconnect();
    roots = new Set();
    near = new IntersectionObserver((seen) => {
      const before = queue;
      queue = [];
      const off = ({ boundingClientRect: r }) => r.bottom < 0 || r.top > innerHeight; // near the screen, not on it
      seen.sort((a, b) => off(a) - off(b));
      for (const e of seen) if (e.isIntersecting) { near.unobserve(e.target); collect(e.target); }
      queue.push(...before); // where you are now comes first, not what you scrolled past
    }, { rootMargin: '100% 0px' });
    watcher = new MutationObserver((changes) => {
      const idle = !fresh.size;
      for (const c of changes) {
        if (c.type === 'characterData') { if (wrote.get(c.target)?.now !== c.target.data) fresh.add(c.target); }
        else for (const added of c.addedNodes) if (added.nodeType === 1 || (added.nodeType === 3 && wrote.get(added)?.now !== added.data)) fresh.add(added);
      }
      if (idle && fresh.size) setTimeout(() => { const nodes = [...fresh]; fresh.clear(); if (run) nodes.forEach(look); }, 100);
    });
    watch(document.body);
    look(document.body);
  }
  function stop() {
    if (!run) return;
    run = 0;
    near?.disconnect();
    watcher?.disconnect();
    for (const root of [document, ...roots]) {
      const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
      while (walk.nextNode()) { const n = walk.currentNode, w = wrote.get(n); if (w?.now === n.data) n.data = w.was; }
    }
    while (moved.length) arrange(moved.pop());
    wrote = new WeakMap();
    known.clear(); // the next time may be to another language
  }
  window.__nookTranslate = (n, letters = 4000, asks = 5) => { most = letters; atOnce = asks; if (n) start(n); else stop(); };
  // answer: for each run asked, its nodes' texts; null when the service failed, which ends it (what's done stays).
  window.__nookTranslated = (n, id, answer) => {
    const items = asked.get(id);
    if (n !== run || !items) return;
    asked.delete(id);
    busy--;
    if (!answer) { failed = true; return; }
    items.forEach((item, i) => { if (known.size < 5000) known.set(item.key, answer[i]); put(item, answer[i]); });
    ask();
  };
})();

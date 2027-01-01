// A toolbar button whose menu is open closes it. Pressing the button already did (the menu lost the focus), so what
// counts is what was open at the press: the message that opened it, without the button's place, which can shift.
const OPENS = /^(site|shields|hide-ip|translate-menu|bookmark|marks-card|downloads-menu|menu|tabsearch|heavy|ext|ext-all)(:|$)/;
const BUTTONS = { site: 'site', shields: 'shields', 'hide-ip': 'hide-ip', 'translate-menu': 'translate', bookmark: 'star', 'downloads-menu': 'dl', menu: 'more', tabsearch: 'tabsearch', heavy: 'heavy', 'ext-all': 'all-exts' };
let asked = ['', 0], openMenu = '', pressed = '';
function send(m) {
  if (!OPENS.test(m)) return window.ipc.postMessage(m);
  const button = m.replace(/:\d+/g, ''), again = button === pressed;
  pressed = '';
  if (!again) asked = [button, Date.now()];
  window.ipc.postMessage(again ? 'menu-close' : m);
}
// From Nook: a menu opened (which may be another one, like the page's right-click menu) or closed.
function menuIs(open) {
  openMenu = open && Date.now() - asked[1] < 1000 ? asked[0] : '';
  if (open) asked = ['', 0];
  const [cmd] = openMenu.split(':'), id = cmd === 'marks-card' ? (openMenu.includes('"right"') ? 'all-marks' : 'marks-more') : cmd === 'ext' ? openMenu : BUTTONS[cmd];
  for (const b of document.querySelectorAll(':is(#toolbar, #marks) button[aria-expanded=true]')) b.ariaExpanded = 'false';
  if (id && $(id)) $(id).ariaExpanded = 'true'; // lit (toolbar.css) while its menu is open; the bar's folders are by hold()
}
addEventListener('pointerdown', () => { pressed = openMenu; }, true);
addEventListener('pointerup', () => setTimeout(() => { pressed = ''; }), true);
const flyout = window.__nookFlyout === true; // set by Nook for the overlay copy of this page
let TOP = 48; // --top: ROW_H (TWO_ROWS_H with the tabs on top) in window.rs, and the bookmarks bar's BAR_H (bookmarks.rs) while it shows
// Nook's alcove (assets/icon.svg), for its own pages in the address bar.
const LOGO = '<svg class="logo" viewBox="0 0 64 64" aria-hidden="true"><defs><linearGradient id="lg-a" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#a98bff"/><stop offset="1" stop-color="#5d3bc9"/></linearGradient></defs><rect width="64" height="64" rx="15" fill="url(#lg-a)"/><path d="M17 51V30a15 15 0 0 1 30 0v21z" fill="#2a1f45"/><circle cx="32" cy="34" r="6.5" fill="#ffd27a"/></svg>';
document.body.classList.toggle('flyout', flyout);
document.body.classList.toggle('private', window.__nookPrivate === true);
const mac = navigator.platform.startsWith('Mac');
document.body.classList.toggle('windows', navigator.platform.startsWith('Win'));
document.body.classList.toggle('mac', mac);
const $ = (id) => document.getElementById(id);
const url = $('url');
// The shortcuts' names, from Nook when it starts and when you change them: command -> "Ctrl+T", "" for none.
let KEYS = {};
const tip = (text, cmd) => KEYS[cmd] ? text + ' (' + KEYS[cmd] + ')' : text;
function keyNames(names) {
  KEYS = names;
  url.title = tip('Address', 'focus');
  $('dl').title = tip('Downloads', 'downloads');
  $('reader').title = tip('Reader mode', 'reader');
  $('back').title = tip('Back', 'back');
  $('forward').title = tip('Forward', 'forward');
  shape = ''; // the list says some too
}
let current = '';

// Address bar suggestions: Nook searches history and shows them in the overlay under the field;
// the arrow keys move through them here, since the typing focus stays in this field.
// Inline completion: Nook answers each keystroke with an address you've been to that starts with what's typed
// (`completion`), and the rest of it is filled in, selected, so typing on replaces it. Not while deleting.
// `values`: [text, command] of each row. `arrowed`: the arrow keys chose one, so Enter does what it says.
let values = [], picked = 0, arrowed = false, typed = '', deleting = false, inline = null;
function suggested(v, query, completion, to) {
  if (query !== undefined && query !== typed) return; // an answer to an older keystroke
  values = v; picked = 0; arrowed = false;
  if (inline && url.value === inline.text) return; // already filled in; this is the engine's suggestions arriving
  inline = null;
  const caretAtEnd = url.selectionStart === typed.length && url.selectionEnd === typed.length;
  if (completion && !deleting && document.activeElement === url && url.value === typed && caretAtEnd
      && completion.slice(0, typed.length).toLowerCase() === typed.toLowerCase()) {
    url.value = typed + completion.slice(typed.length);
    url.setSelectionRange(typed.length, url.value.length);
    inline = { text: url.value, to };
  }
}
url.addEventListener('input', (e) => {
  typed = url.value;
  arrowed = false;
  deleting = (e.inputType || '').startsWith('delete');
  inline = null;
  const r = $('field').getBoundingClientRect();
  send('suggest:' + Math.round(r.left) + ',' + Math.round(r.width) + ',' + url.value);
});
url.addEventListener('keydown', (e) => {
  if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && values.length) {
    e.preventDefault();
    picked = (picked + (e.key === 'ArrowDown' ? 1 : -1) + values.length) % values.length;
    arrowed = true;
    url.value = values[picked][0];
    send('pick:' + picked);
  }
  if (e.key === 'Enter') {
    send(arrowed && values[picked] ? values[picked][1] : inline && url.value === inline.text ? inline.to : 'typed:' + url.value);
    values = []; inline = null; arrowed = false;
  }
  if (e.key === 'Escape') {
    if (values.length) { values = []; send('unsuggest'); } else { url.value = current; url.select(); }
  }
});
// A click puts the cursor there; a double click takes the whole address, not one word of it. Ctrl+L does too (window.rs).
url.addEventListener('mousedown', (e) => { if (e.button === 0 && e.detail > 1) { e.preventDefault(); url.select(); } });
// From Nook: something other than a page was picked (a tab, "Dark theme"), so the field is done with what you typed.
function leaveField() { values = []; inline = null; arrowed = false; url.value = current; url.blur(); left = null; }
// Its right-click menu is Nook's, for "Paste and go" (menus.rs's field_menu). The menu takes the keyboard, so what was
// in the field and selected is kept for it.
let kept = null, wasIn = false;
url.addEventListener('pointerdown', () => { wasIn = document.activeElement === url && document.hasFocus(); });
url.addEventListener('contextmenu', (e) => {
  e.preventDefault();
  if (!wasIn && e.button === 2) url.select();
  kept = [url.value, url.selectionStart, url.selectionEnd];
  const r = $('field').getBoundingClientRect(), byKey = e.button !== 2;
  sendJson('url-menu', { x: byKey ? r.left + 40 : e.clientX, y: byKey ? r.bottom : e.clientY, text: kept[0].slice(kept[1], kept[2]), all: !!kept[0] });
});
function urlEdit(what) {
  url.focus();
  if (!kept) return;
  url.value = kept[0];
  url.setSelectionRange(kept[1], kept[2]);
  if (what === 'all') url.select();
  if (what === 'cut') document.execCommand('delete'); // copied by the menu already
  if (what.startsWith('paste')) document.execCommand('insertText', false, what.slice(5));
}
// Later than a click in the suggestions, which lands in another webview and takes the focus first.
let left = null; // what was in the field when another webview, or program, got the keyboard
url.addEventListener('focus', () => { left = null; });
addEventListener('pointerdown', () => { left = null; }, true);
// From Nook, on Windows: its window has the keyboard again and the toolbar had it last. Back to what you were typing.
function back() {
  if (document.activeElement.matches('input')) return; // it kept it
  if (left === null) return send('page');
  const text = left;
  url.focus();
  url.value = typed = text;
  if (text === current) url.select(); else url.setSelectionRange(text.length, text.length);
}
url.addEventListener('blur', () => {
  url.setSelectionRange(0, 0);
  url.scrollLeft = 0;
  // Clicking the page moves the focus to another webview, but this page keeps the field as its focused element:
  // it would keep a grey selection, miss address updates, and take the focus back on the next click here.
  if (!document.hasFocus()) { left = url.value; url.blur(); }
  setTimeout(() => { values = []; send('unsuggest'); }, 150);
});

// Find in page: each keystroke searches again from the top; Enter and Shift+Enter step through matches.
const findText = $('find-text');
function openFind() { $('find').hidden = false; findText.focus(); findText.select(); }
function findStep(back) { send((back ? 'findprev:' : 'findnext:') + findText.value); }
function closeFind() { $('find').hidden = true; found(0, 0); send('findclose'); }
// From Nook: the page's match count (FIND_JS). 2000 is FIND_JS's LIMIT.
function found(at, total) {
  const count = $('find-count');
  count.textContent = total ? at + '/' + total + (total >= 2000 ? '+' : '') : findText.value ? 'No matches' : '';
  count.classList.toggle('none', !total && !!findText.value);
}
findText.addEventListener('input', () => send('findnext:' + findText.value));
findText.addEventListener('keydown', (e) => {
  if (e.key === 'Enter') findStep(e.shiftKey);
  if (e.key === 'Escape') closeFind();
});

// No OS title bar: empty space drags the window, double-click maximizes, the outer 6px resizes.
const EDGE = 6;
const CURSORS = { North: 'ns', South: 'ns', East: 'ew', West: 'ew', NorthWest: 'nwse', SouthEast: 'nwse', NorthEast: 'nesw', SouthWest: 'nesw' };
let state = { maximized: false };
function edgeAt(e) {
  if (state.maximized || flyout || mac) return ''; // macOS windows resize natively
  const v = e.clientY < EDGE ? 'North' : e.clientY > innerHeight - EDGE ? 'South' : '';
  const h = e.clientX < EDGE ? 'West' : e.clientX > innerWidth - EDGE ? 'East' : '';
  return v + h;
}
addEventListener('mousemove', (e) => {
  const edge = edgeAt(e);
  document.documentElement.style.cursor = edge ? CURSORS[edge] + '-resize' : '';
});
addEventListener('mousedown', (e) => {
  if (e.button !== 0 || document.body.classList.contains('menu')) return;
  const edge = edgeAt(e);
  if (edge) { e.preventDefault(); send('resize:' + edge); return; }
  if (e.target.closest('button, input, label, .tab, .section, #find, #divide, #grip')) return;
  e.preventDefault();
  send(e.detail === 2 ? 'maximize' : 'drag');
});
// The engine's own right-click menu (Reload, Inspect...) makes no sense on browser controls.
addEventListener('contextmenu', (e) => { if (!e.target.closest('input')) e.preventDefault(); });
// The toolbar's own: which buttons it shows.
$('toolbar').addEventListener('contextmenu', (e) => { if (!e.target.closest('#field, #find')) send('toolbar-menu:' + Math.round(e.clientX) + ',' + Math.round(e.clientY)); });

// The page is a native view, not HTML, so it can't share the CSS transition: report the sidebar's width
// every frame while it animates and Rust moves the page along with it.
const reduce = matchMedia('(prefers-reduced-motion: reduce)');
function followSidebar() {
  if (reduce.matches) return send('width:done');
  const sidebar = $('sidebar');
  const end = performance.now() + 220; // the .18s transition plus a little slack
  const frame = (now) => {
    send('width:' + Math.round(sidebar.getBoundingClientRect().width));
    if (now < end) requestAnimationFrame(frame); else send('width:done');
  };
  requestAnimationFrame(frame);
}

// Collapsed: resting on the rail opens the peek sidebar (after a short pause, so just passing over doesn't);
// leaving it closes it.
if (flyout) {
  document.documentElement.addEventListener('mouseleave', () => {
    if (!document.body.classList.contains('menu') && !previewing() && !dragging) drawer(RAIL, () => send('peek:0'));
  });
  document.documentElement.addEventListener('mouseenter', () => { if (drawerW < SIDE && !previewing()) drawer(SIDE); }); // caught while closing
} else {
  const sidebar = $('sidebar');
  let timer;
  sidebar.addEventListener('mouseenter', () => { if (state.collapsed) timer = setTimeout(() => { if (!dragging) send('peek:1'); }, 150); });
  sidebar.addEventListener('mouseleave', () => clearTimeout(timer));
}

// Overlay only: the peek sidebar slides out from the rail like a drawer. The overlay is a native view, so
// its width is sent each frame ("peekw:N") and Nook shows that much of it; the content keeps its full width.
const RAIL = 52, GAP = 8; // RAIL_W and GAP in window.rs
let SIDE = 240; // the full sidebar's width: Win::side
function setSide(px) {
  if (px === SIDE) return;
  SIDE = px;
  document.documentElement.style.setProperty('--sidebar', px + 'px');
}
// Runs f once the overlay has painted, while Nook keeps it parked off-window. WebKitGTK doesn't paint (or run
// animation frames) for a parked view at all, so after 60ms go anyway.
function afterPaint(f) {
  let done = false;
  const go = () => { if (!done) { done = true; f(); } };
  requestAnimationFrame(() => requestAnimationFrame(go));
  setTimeout(go, 60);
}
// Runs f, which brings the overlay in, once what's drawn there has its glass, so nobody sees it turn into glass.
// After 250ms without it: the page may be too busy to give its picture, and macOS has none.
let coming = null, glassTimer;
function onGlass(f) {
  document.body.classList.add('pending'); // entrance held at its first frame until it's on screen (cameIn())
  coming = f;
  clearTimeout(glassTimer);
  if (shot || mac) comeIn();
  else glassTimer = setTimeout(comeIn, 250);
}
function comeIn() {
  const f = coming;
  clearTimeout(glassTimer);
  if (f) afterPaint(() => {
    if (coming !== f) return; // something else is on its way in by now
    coming = null;
    f();
  });
}
// From Nook, once the overlay is at its place: what's in it makes its entrance now, not while nobody sees it.
function cameIn() { document.body.classList.remove('pending'); }

// Eases a number from `from` to `to` over 160ms (at once with reduced motion), calling step each frame.
// Returns a function that stops it.
function tween(from, to, step, done) {
  const start = performance.now(), ms = reduce.matches ? 0 : 160;
  let raf;
  const frame = (now) => {
    const t = ms ? Math.min(1, (now - start) / ms) : 1;
    step(Math.round(from + (to - from) * (1 - (1 - t) ** 3))); // ease-out
    if (t < 1) raf = requestAnimationFrame(frame); else done?.();
  };
  // The first step runs now, not next frame: a parked drawer must come in before frames run (see afterPaint).
  if (!ms) { step(to); done?.(); return () => {}; }
  step(from);
  raf = requestAnimationFrame(frame);
  return () => cancelAnimationFrame(raf);
}
let drawerW = RAIL, stopDrawer;
function drawer(to, done) {
  stopDrawer?.();
  document.body.classList.toggle('open', to === SIDE);
  if (to === SIDE && !shape && state.tabs) render(state); // changed since peeked()
  stopDrawer = tween(drawerW, to, (w) => { drawerW = w; send('peekw:' + w); }, done);
}

// Overlay only, called from Nook each time the peek sidebar is shown: slides it out. It comes in looking
// just like the rail under it (the same glass, no labels), so nobody sees them swap. It waits like that too: a parked
// view's last change can reach the screen a frame late.
function peeked() {
  drawerW = RAIL;
  document.body.classList.remove('menu', 'previewing', 'open');
  document.body.classList.add('pending');
  $('preview').classList.remove('on');
  shot = panels = coming = null;
  frostSeq++; // a picture still on its way was for a menu now gone
  layFrost();
  if (!shape && state.tabs) render(state, true);
  afterPaint(() => { // Nook parks it off-window until the first frame
    cameIn();
    drawer(SIDE);
  });
}

// Overlay only: a menu, prompt or suggestion list. Items carry the command to send when chosen.
let isSuggest = false;
// Copies during the click itself (the overlay has focus then, which the clipboard needs).
function copyText(text) {
  const area = el('textarea', { value: text });
  document.body.append(area);
  area.select();
  document.execCommand('copy');
  area.remove();
}

// Suggestions: the typed words in bold in a history row's title and address (any case), like Brave: where a
// word starts ("co" in "Checkout – Stripe.com" only in ".com"), or its first place if no word starts with it.
let typedWords = [];
const wordStart = (text, i) => i === 0 || !/[\p{L}\p{N}]/u.test(text[i - 1]);
function markTyped(span) {
  const text = span.textContent, lower = text.toLowerCase();
  if (!typedWords.length || lower.length !== text.length) return; // a case change that alters length: leave it plain
  const hit = new Array(text.length).fill(false);
  for (const w of typedWords) {
    const at = [];
    for (let i = lower.indexOf(w); i !== -1; i = lower.indexOf(w, i + 1)) at.push(i);
    const starts = at.filter((i) => wordStart(text, i));
    for (const i of starts.length ? starts : at.slice(0, 1)) hit.fill(true, i, i + w.length);
  }
  const parts = [];
  for (let i = 0; i < text.length;) {
    let j = i;
    while (j < text.length && hit[j] === hit[i]) j++;
    parts.push(hit[i] ? el('b', { textContent: text.slice(i, j) }) : text.slice(i, j));
    i = j;
  }
  span.replaceChildren(...parts);
}

function menuRows(items) {
  const rows = [];
  for (const it of items) {
    if (it.sep) { rows.push(el('div', { className: 'sep', role: 'separator' })); continue; }
    if (it.heading) { rows.push(el('p', { className: 'heading', textContent: it.heading })); continue; } // a row tall (MENU_ROW)
    if (it.swatches) { // a row of colours (MENU_ROW tall), the current one checked
      rows.push(el('div', { className: 'swatches', role: 'group', ariaLabel: 'Colour' }, ...it.swatches.map((c) =>
        el('button', { className: 'swatch g-' + c.color, role: 'menuitemradio', ariaChecked: String(!!c.on), ariaLabel: c.color, title: c.color[0].toUpperCase() + c.color.slice(1),
          onmousedown: (e) => { if (e.button === 0) { e.preventDefault(); send(c.cmd); } },
          onkeydown: (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); send(c.cmd); } } }))));
      continue;
    }
    const item = el('button', { className: 'item', role: 'menuitem', tabIndex: isSuggest ? -1 : 0, disabled: !!it.disabled }, el('span', { className: 'label', textContent: it.label }));
    if (it.icon) item.insertAdjacentHTML('afterbegin', svg(it.icon));
    if (it.on !== undefined) { // on or off, with a tick when it's on
      item.setAttribute('role', 'menuitemcheckbox');
      item.ariaChecked = String(it.on);
    }
    if (it.dot) item.prepend(el('span', { className: 'dot g-' + it.dot }));
    if (it.img) { // a site's favicon (Nook checked the address), its icon if it fails to load
      const img = el('img', { className: 'favicon', alt: '', src: it.img }), glyph = item.querySelector('svg');
      img.onerror = () => img.replaceWith(glyph || '');
      glyph?.replaceWith(img);
    }
    if (it.sub) item.append(el('span', { className: 'sub', textContent: it.sub }));
    if (it.hl) item.querySelectorAll('.label, .sub').forEach(markTyped);
    if (it.detail) { item.classList.add('two'); item.append(el('span', { className: 'detail', textContent: it.detail })); }
    if (it.kbd) item.append(el('kbd', { textContent: it.kbd }));
    if (it.on) item.insertAdjacentHTML('beforeend', svg('check'));
    if (it.submenu) { item.dataset.submenu = ''; item.setAttribute('aria-haspopup', 'menu'); }
    // Removable rows: a ✕ for the pointer, Delete for the keys (a button can't hold another button).
    if (it.remove) {
      const rm = el('span', { className: 'rm', title: it.tip + ' (Delete)', ariaHidden: 'true' });
      rm.innerHTML = svg('close');
      rm.addEventListener('mousedown', (e) => { if (e.button === 0) { e.preventDefault(); e.stopPropagation(); send(it.remove); } });
      item.append(rm);
      item.setAttribute('aria-keyshortcuts', 'Delete');
      item.addEventListener('keydown', (e) => { if (e.key === 'Delete') { e.preventDefault(); send(it.remove); } });
    }
    // mousedown, not click: suggestions close when the address field loses focus, which happens first.
    const choose = (keys) => {
      if (it.disabled) return;
      if (it.submenu && subSpec) return setSub(true, keys);
      if (it.copy !== undefined) copyText(it.copy);
      if (it.done) { // stays open: the item says it worked for 2s, then goes back
        const label = item.querySelector('.label');
        const icon = (name) => { const t = document.createElement('template'); t.innerHTML = svg(name); item.querySelector('svg')?.replaceWith(t.content.firstChild); };
        clearTimeout(item.timer);
        label.textContent = it.done;
        icon('check');
        item.timer = setTimeout(() => { label.textContent = it.label; icon(it.icon); }, 2000);
        return keys && item.focus(); // copyText's field took the focus; give it back to a keyboard user
      }
      send(it.cmd);
    };
    item.addEventListener('mousedown', (e) => { if (e.button === 0) { e.preventDefault(); choose(false); } });
    item.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); choose(true); } });
    // Like Brave's: hovering the item opens its submenu after a moment, hovering another closes it.
    // Rows inside the submenu leave it alone: they'd otherwise close it as you move down them.
    if (!isSuggest) item.addEventListener('mouseenter', () => { if (!$('sub').contains(item)) subLater(!!it.submenu); });
    if (!it.tools) { rows.push(item); continue; }
    // Its own small buttons, beside it; one with `on` is a switch.
    rows.push(el('div', { className: 'line', role: 'none' }, item, ...it.tools.map((t) => {
      const b = el('button', { className: 'icon', title: t.tip, ariaLabel: it.label + ': ' + t.tip });
      b.setAttribute('role', t.on === undefined ? 'menuitem' : 'menuitemcheckbox');
      if (t.on !== undefined) b.ariaChecked = String(t.on);
      b.innerHTML = svg(t.icon);
      b.onmousedown = (e) => { if (e.button === 0) { e.preventDefault(); send(t.cmd); } };
      b.onkeydown = (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); send(t.cmd); } };
      return b;
    })));
  }
  return rows;
}

// The open menu's spec when it has a submenu (see showMenu), and the hover delay's timer.
let subSpec = null, subTimer;
function place(node, r) {
  const [left, top, width, height] = (r || ['', '', '', '']).map((v) => v === '' ? '' : v + 'px');
  Object.assign(node.style, { left, top, width, height });
}
function setSub(open, focus) {
  clearTimeout(subTimer);
  const sub = $('sub');
  if (!subSpec) return;
  if (sub.classList.contains('open') !== open) {
    sub.classList.toggle('open', open);
    $('menu').querySelector('[data-submenu]')?.classList.toggle('open', open);
    // Windows clips the overlay to the panels on show (round_corners in platform.rs).
    if (document.body.classList.contains('windows')) send('region:' + JSON.stringify(subSpec.layout.slice(0, open ? 2 : 1)));
  }
  if (open && focus) sub.querySelector('.item:not(:disabled)')?.focus();
}
function subLater(open) {
  clearTimeout(subTimer);
  subTimer = setTimeout(() => setSub(open), open ? 120 : 250);
}
$('sub').addEventListener('mouseenter', () => clearTimeout(subTimer)); // on its way there over another item

// A right-click menu over the open panel, which stays (menus.rs's menu_over): spec.layout is [panel, menu], each x, y,
// w, h in the overlay. `over`: the panel's row it's for.
let over = null;
function overMenu(spec) {
  const [panel, at] = spec.layout, sub = $('sub'), windows = document.body.classList.contains('windows');
  const region = (...on) => { if (windows) send('region:' + JSON.stringify(on)); };
  if (!document.body.classList.contains('menu') || !panels) return;
  over?.classList.remove('held');
  over = $('menu').contains(document.activeElement) ? document.activeElement : $('menu');
  if (over !== $('menu')) over.classList.add('held');
  sub.classList.remove('open');
  region(panel); // not where another one was, before this one has drawn
  place($('menu'), [0, 0, Math.round($('menu').getBoundingClientRect().width), panel[3]]); // as big as it was, in the bigger overlay
  $('menu').classList.add('placed');
  place(sub, at);
  sub.classList.add('wait'); // as `pending`: its entrance starts once it's on screen
  sub.replaceChildren(...menuRows(spec.items));
  panels[1] = [at[0] + panels[0][0], at[1] + panels[0][1], at[2], at[3]];
  sub.classList.add('open');
  layFrost();
  layPage();
  sub.focus({ preventScroll: true }); // the overlay hasn't grown yet: it would scroll the panel
  const w = Math.max(panel[2], at[0] + at[2]), h = Math.max(panel[3], at[1] + at[3]), row = over;
  send('over-size:' + w + ',' + h);
  sized(w, h, () => afterPaint(() => {
    if (over === row) region(panel, at);
    afterPaint(() => sub.classList.remove('wait'));
  }));
}
// Runs f once the overlay is w by h, or after a moment if it's not going to be.
function sized(w, h, f) {
  const there = () => Math.abs(innerWidth - w) < 2 && Math.abs(innerHeight - h) < 2;
  const go = () => { removeEventListener('resize', check); clearTimeout(timer); f(); };
  const check = () => { if (there()) go(); };
  const timer = setTimeout(go, 150);
  addEventListener('resize', check);
  check();
}
function closeOver() {
  if (!over) return;
  const row = over;
  over = null;
  row.classList.remove('held');
  $('sub').classList.remove('open');
  panels[1] = undefined;
  row.focus();
  $('menu').querySelector('.marks').fit();
}
// A press on the panel only closes the menu over it; a right-click may be for another row's.
$('menu').addEventListener('mousedown', (e) => {
  if (!over) return;
  if (e.button === 2 && e.target.closest('.ts-list .item')) return;
  e.preventDefault();
  e.stopPropagation();
  closeOver();
}, true);

// seq: when non-zero, Nook drew this menu out of sight and brings it in on "shown:seq", sent once it's painted as glass.
function showMenu(spec, seq) {
  if (previewing()) { document.body.classList.remove('previewing'); $('preview').classList.remove('on'); }
  else hidePreview();
  over = null;
  isSuggest = !!spec.suggest;
  typedWords = isSuggest ? String(spec.query || '').toLowerCase().split(/\s+/).filter(Boolean) : [];
  $('menu').classList.toggle('suggest', isSuggest);
  const menu = $('menu');
  menu.style.transformOrigin = spec.origin || 'top left';
  // Replay the entrance for each menu, but not each time the suggestions (or the downloads bubble) update.
  if (!(isSuggest || spec.update) || !document.body.classList.contains('menu')) {
    document.body.classList.remove('menu');
    void menu.offsetWidth;
  }
  document.body.classList.add('menu');
  if (spec.at) { document.body.style.setProperty('--ox', spec.at[0]); document.body.style.setProperty('--oy', spec.at[1]); }
  const rows = [];
  if (spec.title) {
    const title = el('p', { className: 'title' }, el('span', { textContent: spec.title }));
    if (spec.close) { // a card rather than a menu: it says how to dismiss it
      const close = el('button', { className: 'icon', title: 'Close', ariaLabel: 'Close', onclick: () => send('menu-close') });
      close.innerHTML = svg('stop');
      title.append(close);
    }
    rows.push(title);
  }
  if (spec.qr) { // an SVG menus.rs made (qr_card), and the address as text
    const code = el('div', { className: 'qr', role: 'img', ariaLabel: 'QR code for this page' });
    code.innerHTML = spec.qr;
    rows.push(code);
  }
  document.querySelector('.bm-list')?.remove();
  bm = asking = null;
  if (spec.dialog) rows.push(dialogCard(spec.dialog));
  else if (spec.bookmark) { const [pic, form] = bookmarkCard(spec.bookmark); rows.unshift(pic); rows.push(form); } // picture above the title
  else if (spec.login) rows.push(loginCard(spec.login));
  else if (spec.ip) rows.push(ipCard(spec.ip));
  else if (spec.shields) rows.push(shieldsCard(spec.shields));
  else if (spec.site) rows.push(siteCard(spec.site));
  else if (spec.space) rows.push(spaceCard(spec.space));
  else if (spec.tabsearch) rows.push(tabSearchCard(spec.tabsearch, spec.update));
  else if (spec.marks) rows.push(marksCard(spec.marks));
  else if (spec.markedit) rows.push(markEdit(spec.markedit));
  else if (!spec.items.length) rows.push(el('p', { className: 'empty', textContent: spec.empty || '' }));
  rows.push(...menuRows(spec.items));
  // A submenu, when menus.rs made room for it: spec.layout is [menu, submenu], each x, y, w, h.
  subSpec = spec.sub && spec.layout ? spec : null;
  place(menu, spec.layout?.[0]);
  menu.classList.toggle('placed', !!spec.layout);
  document.body.classList.toggle('peeking', !!spec.peeking);
  if (!spec.peeking) document.body.classList.remove('open');
  clearTimeout(subTimer);
  $('sub').classList.remove('open');
  place($('sub'), spec.layout?.[1]);
  $('sub').replaceChildren(...(subSpec ? menuRows(spec.sub.items) : []));
  // Switching an item with the keys redraws the menu: they stay on that item.
  const at = spec.update ? [...menu.querySelectorAll('[role=menuitemcheckbox]')].indexOf(document.activeElement) : -1;
  $('menu').replaceChildren(...rows);
  // A menu coming in gets a new picture of the page behind it; one changing in place keeps its own.
  if (seq) { shot = null; send('frost:' + ++frostSeq); }
  panels = spec.at && [spec.layout?.[0] || [0, 0, spec.at[2], spec.at[3]], spec.layout?.[1]].map((r) => r && [r[0] + spec.at[0], r[1] + spec.at[1], r[2], r[3]]);
  if (spec.marks || spec.dialog) rows[0].fit();
  layFrost();
  layPage();
  const show = () => send('shown:' + seq);
  // Over the peek sidebar the overlay has just widened, and its new part takes a moment more to reach the screen.
  if (seq) onGlass(spec.peeking ? () => afterPaint(show) : show);
  pick(isSuggest ? 0 : -1);
  // The list, so no item shows a focus ring until arrows/Tab; the bookmark card's name, selected for retyping.
  if (spec.dialog) requestAnimationFrame(rows[0].start);
  else if (spec.bookmark || spec.markedit || spec.space) requestAnimationFrame(() => $('bm-name').select());
  else if (spec.login) requestAnimationFrame(() => $('pw-save').focus());
  else if (spec.tabsearch || spec.marks?.right !== undefined) requestAnimationFrame(() => $('ts-q').focus());
  else if (!isSuggest) requestAnimationFrame(() => (menu.querySelectorAll('[role=menuitemcheckbox]')[at] || menu).focus());
}
// The downloads bubble is open and some are running: their second lines (menus.rs shows the newest first, as `list` is).
function progress(list) {
  $('menu').querySelectorAll('.item.two .detail').forEach((line, i) => { if (list[i]?.done === null) line.textContent = list[i].detail; });
}
// A button showing a bookmarks folder, which opens the tree of them to choose another.
function folderPick(folders, folder, chosen) {
  const shown = (f) => f ? f.split('/').join(' › ').replaceAll('∕', '/') : 'Bookmarks';
  const pick = el('button', { type: 'button', id: 'bm-folder', className: 'pick' }, el('span', { textContent: shown(folder) }));
  pick.insertAdjacentHTML('beforeend', '<svg viewBox="0 0 16 16"><path d="m4 6 4 4 4-4"/></svg>');
  pick.setAttribute('aria-haspopup', 'listbox');
  pick.setAttribute('aria-expanded', 'false');
  pick.onclick = () => document.querySelector('.bm-list') ? close(false) : open();
  pick.onkeydown = (e) => { if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); e.stopPropagation(); open(); } };
  function close(focus) {
    document.querySelector('.bm-list')?.remove();
    pick.setAttribute('aria-expanded', 'false');
    if (focus) pick.focus();
  }
  function open() {
    const options = ['', ...folders];
    const list = el('div', { className: 'bm-list', id: 'bm-list', tabIndex: -1 });
    list.setAttribute('role', 'listbox');
    list.setAttribute('aria-label', 'Folder');
    let active = Math.max(0, options.indexOf(folder));
    const rows = options.map((f, i) => {
      const row = el('div', { id: 'bm-opt' + i, textContent: f.split('/').pop().replaceAll('∕', '/') || 'Bookmarks', title: shown(f) });
      row.style.paddingLeft = 10 + (f ? f.split('/').length * 14 : 0) + 'px'; // a tree, like the Bookmarks page's
      row.setAttribute('role', 'option');
      row.setAttribute('aria-selected', String(f === folder));
      row.onpointermove = () => setActive(i);
      row.onclick = () => choose(i);
      return row;
    });
    list.append(...rows);
    const setActive = (i) => {
      rows[active].classList.remove('active');
      active = Math.min(rows.length - 1, Math.max(0, i));
      rows[active].classList.add('active');
      list.setAttribute('aria-activedescendant', rows[active].id);
      rows[active].scrollIntoView({ block: 'nearest' });
    };
    const choose = (i) => {
      close(true);
      if (options[i] === folder) return;
      folder = options[i];
      pick.firstChild.textContent = shown(folder);
      chosen(folder);
    };
    list.onkeydown = (e) => {
      const step = { ArrowDown: 1, ArrowUp: -1, PageDown: 5, PageUp: -5 }[e.key];
      if (step) setActive(active + step);
      else if (e.key === 'Home') setActive(0);
      else if (e.key === 'End') setActive(rows.length - 1);
      else if (e.key === 'Enter' || e.key === ' ') choose(active);
      else if (e.key === 'Escape') close(true); // and not the card
      else if (e.key === 'Tab') return close(false);
      else return;
      e.preventDefault();
      e.stopPropagation();
    };
    list.onfocusout = (e) => { if (!list.contains(e.relatedTarget) && e.relatedTarget !== pick) close(false); };
    document.body.append(list);
    const r = pick.getBoundingClientRect(), box = $('menu').getBoundingClientRect(), need = rows.length * 32 + 8;
    Object.assign(list.style, { left: r.left + 'px', width: r.width + 'px' });
    if (need <= box.bottom - r.bottom - 8) list.style.top = r.bottom + 4 + 'px';
    else {
      const h = Math.min(need, r.top - box.top - 8);
      Object.assign(list.style, { top: r.top - 4 - h + 'px', maxHeight: h + 'px', transformOrigin: 'bottom' });
    }
    pick.setAttribute('aria-expanded', 'true');
    setActive(active);
    list.focus();
  }
  return pick;
}
// The bookmark button's card (menus.rs's bookmark_card): b is {tab, url, name, folder, folders}. Name and folder save as
// they change (and when the card closes, which blurs the name), Remove drops the bookmark.
let bm = null; // { tab, pic }: the card's tab, whose new picture thumb() puts in
function bookmarkCard(b) {
  const pic = el('img', { alt: '' });
  pic.onload = () => pic.classList.add('on');
  bm = { tab: b.tab, pic };
  if (thumbs.has(b.tab)) pic.src = thumbs.get(b.tab);
  let folder = b.folder || '';
  const name = el('input', { id: 'bm-name', value: b.name || '', spellcheck: false, autocomplete: 'off' });
  const save = () => send('bookmark-set:' + JSON.stringify({ url: b.url, title: name.value, folder }));
  const done = () => { save(); send('menu-close'); };
  name.addEventListener('change', save);
  name.addEventListener('keydown', (e) => { if (e.key === 'Enter') done(); });
  const pick = folderPick(b.folders, folder, (f) => { folder = f; save(); });
  const remove = el('button', { type: 'button', textContent: 'Remove', onclick: () => send('bookmark-remove:' + b.url) });
  const ok = el('button', { type: 'button', className: 'primary', textContent: 'Done', onclick: done });
  return [
    el('div', { className: 'bm-pic', ariaHidden: 'true' }, el('div', {}, pic)),
    el('div', { className: 'bm' }, el('label', { htmlFor: 'bm-name', textContent: 'Name' }), name,
      el('label', { htmlFor: 'bm-folder', textContent: 'Folder' }), pick, el('div', { className: 'bm-act' }, remove, ok)),
  ];
}

// A page's alert(), confirm(), prompt() or "Leave this page?" (dialogs.rs): d is {id, kind, site, text, value, again}.
// The page stands still until it's answered, so only its buttons and the keys close it (asking).
let asking = null;
function dialogCard(d) {
  const leave = d.kind === 'leave';
  const text = el('p', { className: 'dlg-text', id: 'dlg-text', textContent: leave ? 'Changes you made may not be saved.' : d.text });
  const field = d.kind === 'prompt' && el('input', { type: 'text', value: d.value, spellcheck: false, autocomplete: 'off' });
  field && field.setAttribute('aria-labelledby', 'dlg-text');
  const stop = d.again && el('input', { type: 'checkbox' });
  const reply = (ok) => { if (asking === reply) { asking = null; send('dialog:' + JSON.stringify({ id: d.id, ok, text: field ? field.value : '', stop: !!stop && stop.checked })); } };
  const button = (label, ok) => el('button', { type: 'button', className: ok ? 'primary' : '', textContent: label, onclick: () => reply(ok) });
  asking = reply;
  if (field) field.addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.isComposing) reply(true); });
  const card = el('div', { className: 'dlg' }, ...[
    el('b', { id: 'dlg-title', textContent: leave ? 'Leave this page?' : (d.site || 'This page') + ' says' }), text, field,
    stop && el('label', { className: 'dlg-stop' }, stop, 'Don’t let this page show more of these'),
    el('div', { className: 'bm-act' }, ...[d.kind !== 'alert' && button(leave ? 'Stay' : 'Cancel', false), button(leave ? 'Leave' : 'OK', true)].filter(Boolean)),
  ].filter(Boolean));
  card.setAttribute('role', 'alertdialog');
  card.setAttribute('aria-labelledby', 'dlg-title');
  card.setAttribute('aria-describedby', 'dlg-text');
  // As tall as what it says, up to a point (then that scrolls). Like the bookmarks panel, it tells Nook.
  card.fit = () => {
    card.style.flex = 'none';
    const h = card.offsetHeight;
    card.style.flex = '';
    panels[0][3] = h + 14;
    send('marks-h:' + h);
  };
  card.start = () => { const at = field || card.querySelector('.primary'); at.focus(); field && field.select(); };
  return card;
}

// "Save password?" after a sign-in (menus.rs's login_card): l is {site, username, password, update}. The
// username and password can be corrected first; Nook knows which site it's for.
function loginCard(l) {
  const user = el('input', { id: 'pw-user', value: l.username, spellcheck: false, autocomplete: 'off', placeholder: 'No username' });
  const pass = el('input', { id: 'pw-pass', type: 'password', value: l.password, spellcheck: false, autocomplete: 'off' });
  const eye = el('button', { type: 'button', className: 'icon', title: 'Show password', ariaLabel: 'Show password' });
  eye.innerHTML = svg('eye');
  eye.onclick = () => {
    const show = pass.type === 'password';
    pass.type = show ? 'text' : 'password';
    eye.title = eye.ariaLabel = show ? 'Hide password' : 'Show password';
    eye.innerHTML = svg(show ? 'noeye' : 'eye');
  };
  const save = () => { if (pass.value) send('pw-save:' + JSON.stringify({ username: user.value, password: pass.value })); };
  for (const i of [user, pass]) i.addEventListener('keydown', (e) => { if (e.key === 'Enter') save(); });
  const never = el('button', { type: 'button', textContent: 'Never', title: 'Never save passwords on ' + l.site, onclick: () => send('pw-never') });
  const ok = el('button', { type: 'button', id: 'pw-save', className: 'primary', textContent: l.update ? 'Update' : 'Save', onclick: save });
  return el('div', { className: 'bm' }, el('label', { htmlFor: 'pw-user', textContent: 'Username on ' + l.site }), user,
    el('label', { htmlFor: 'pw-pass', textContent: 'Password' }), el('div', { className: 'pwf' }, pass, eye), el('div', { className: 'bm-act' }, never, ok));
}

// Frosted glass for menus. CSS can't blur another webview, so Nook sends a picture of the page (frost()), which is
// blurred once, very small, and laid behind the panel. It's a still: a video won't move in it.
let frostSeq = 0, shot = null, panels = null; // panels: the menu's, submenu's and preview card's x, y, w, h in the window
const dark = matchMedia('(prefers-color-scheme: dark)');
function frost(seq, src, x, y, w, h) {
  if (seq !== String(frostSeq)) return; // for a menu already gone
  const img = new Image();
  img.onload = () => {
    if (seq !== String(frostSeq)) return;
    // The whole window at 1/24, then up to 1/8: that's the blur. Engines with canvas filters smooth it and lift the
    // colours. The page's left and top edges are carried on under the sidebar and toolbar, so a menu partly over
    // those has no seam.
    const W = x + w, H = y + h, X = Math.round(x / 24), Y = Math.round(y / 24);
    const small = (k) => el('canvas', { width: Math.ceil(W / k), height: Math.ceil(H / k) });
    const tiny = small(24), c = small(8), t = tiny.getContext('2d'), g = c.getContext('2d', { willReadFrequently: true });
    t.imageSmoothingQuality = g.imageSmoothingQuality = 'high';
    for (const [sw, dx, dw] of [[.1, 0, X], [1, X, tiny.width - X]])
      for (const [sh, dy, dh] of [[.05, 0, Y], [1, Y, tiny.height - Y]]) t.drawImage(img, 0, 0, img.width * sw, img.height * sh, dx, dy, dw, dh);
    for (const filter of ['saturate(1.8)', 'blur(2px) saturate(1.8)']) { // the first fills the edges, which the blur fades
      g.filter = filter;
      g.drawImage(tiny, 0, 0, c.width, c.height);
    }
    shot = { g, src: 'url(' + c.toDataURL() + ')', w: W, h: H, page: [img, x, y, w - GAP, h - GAP] }; // the page ends a gap before
    layFrost();
    layPage();
    if (glassy() && document.body.classList.contains('windows')) $('pane').replaceChildren(glowLayer(frame(img, x, y, w, h)));
    comeIn();
  };
  img.src = src;
}
function layFrost() {
  [$('menu'), $('sub'), $('preview')].forEach((node, i) => {
    const on = shot && panels?.[i], fresh = !node.classList.contains('frost');
    node.classList.toggle('frost', !!on);
    if (!on) return node.style.removeProperty('--veil');
    const [x, y, w, h] = panels[i], set = (k, v) => node.style.setProperty(k, v);
    set('--shot', shot.src);
    for (const [k, v] of [['--sx', -x], ['--sy', -y], ['--sw', shot.w], ['--sh', shot.h]]) set(k, v + 'px');
    if (fresh) void node.offsetWidth; // so the tint fades from solid, when it comes late
    const { width, height } = shot.g.canvas, at = (v, max) => Math.min(max - 1, Math.max(0, Math.floor(v / 8)));
    const left = at(x, width), top = at(y, height);
    set('--veil', veilOver(shot.g, left, top, at(x + w, width) - left + 1, at(y + h, height) - top + 1));
  });
}
// Windows can't see through the overlay, so there the page's sharp picture goes under the panels: they fade and zoom in
// over that, as they do over the page itself elsewhere.
function layPage() {
  if (!document.body.classList.contains('windows')) return;
  const page = $('page'), [ox, oy] = ['--ox', '--oy'].map((v) => parseFloat(document.body.style.getPropertyValue(v)) || 0);
  const on = (panels || []).filter(Boolean), end = (i) => Math.max(0, ...on.map((p) => p[i] + p[i + 2]));
  const wide = shot ? Math.max(0, end(0) - ox) : 0, tall = shot ? Math.max(0, end(1) - oy) : 0;
  page.width = wide * devicePixelRatio; // also clears it
  page.height = tall * devicePixelRatio;
  if (!wide || !tall) return;
  Object.assign(page.style, { width: wide + 'px', height: tall + 'px' });
  const [img, x, y, w, h] = shot.page, g = page.getContext('2d');
  g.scale(devicePixelRatio, devicePixelRatio);
  g.drawImage(img, x - ox, y - oy, w, h);
}
// How strong the tint over part of a blurred picture has to be: its brightest (dark theme) or darkest (light) spot
// decides.
function veilOver(g, ...part) {
  const px = g.getImageData(...part).data, night = dark.matches || document.body.classList.contains('private');
  let worst = night ? 0 : 255;
  for (let p = 0; p < px.length; p += 4) {
    const v = px[p] * .2126 + px[p + 1] * .7152 + px[p + 2] * .0722 + (night ? 0 : 255 - px[p + 3]);
    worst = night ? Math.max(worst, v) : Math.min(worst, v);
  }
  const [tint, limit] = night ? [35, 88] : [249, 205]; // the tint's own brightness, and how far from it is still readable
  const veil = night === worst > limit ? (worst - limit) / (worst - tint) : 0;
  return Math.min(.86, Math.max(.5, veil)).toFixed(2);
}

// The window's glass (#pane): tab id -> its light, the blurred page mirrored outwards from where it sits, and the tint
// it needs. Made from the same pictures as the previews; a few thousand pixels each.
const glows = new Map();
const glassy = () => state.barGlass || state.glass && !state.top;
function glow(id, img) {
  const left = state.top ? GAP : state.collapsed ? RAIL : SIDE;
  const [w, h] = flyout ? ['--w', '--h'].map((v) => parseFloat(document.body.style.getPropertyValue(v))) : [innerWidth, innerHeight];
  glows.set(id, frame(img, left, TOP, w - left, h - TOP));
  showGlow();
}
// For a window with its page, w by h, at x, y.
function frame(img, x, y, w, h) {
  const W = Math.max(1, x + w), H = Math.max(1, y + h), X = Math.round(x / 48), Y = Math.round(y / 48);
  const canvas = (w, h) => el('canvas', { width: Math.max(1, Math.ceil(w)), height: Math.max(1, Math.ceil(h)) });
  const page = canvas(w / 48, h / 48), tiny = canvas(W / 48, H / 48), c = canvas(W / 16, H / 16);
  const p = page.getContext('2d'), t = tiny.getContext('2d'), g = c.getContext('2d', { willReadFrequently: true });
  p.imageSmoothingQuality = g.imageSmoothingQuality = 'high';
  p.drawImage(img, 0, 0, page.width, page.height);
  for (const sx of [1, -1]) for (const sy of [1, -1]) { t.setTransform(sx, 0, 0, sy, X, Y); t.drawImage(page, 0, 0); }
  g.filter = 'blur(2px) saturate(1.8)';
  g.drawImage(tiny, -3, -3, c.width + 6, c.height + 6); // past the edges, which the blur would fade
  // Always in view, so quieter than a menu's glass. Under the rail, as much as the peek sidebar over it needs.
  const worst = Math.max(veilOver(g, 0, 0, Math.ceil((state.top ? x : SIDE) / 16), c.height), veilOver(g, 0, 0, c.width, Math.ceil(y / 16)));
  const clear = Math.min(.9, Math.max(.7, worst + .08));
  // Its colour at the page's corners, which the page draws itself (js/corners.js).
  const tint = getComputedStyle(document.body).getPropertyValue('--tint').trim().split(/\s+/).map(Number);
  const at = (cx, cy) => {
    const px = g.getImageData(Math.min(c.width - 1, Math.floor(cx / 16)), Math.min(c.height - 1, Math.floor(cy / 16)), 1, 1).data;
    return tint.map((v, i) => Math.round(v * clear + px[i] * (1 - clear)));
  };
  const right = W - GAP - 4, bottom = H - GAP - 4;
  return { shot: 'url(' + c.toDataURL() + ')', clear: clear.toFixed(2), corners: [at(x + 4, y + 4), at(right, y + 4), at(x + 4, bottom), at(right, bottom)] };
}
function glowLayer(now) {
  const layer = el('div', { className: 'glow', shot: now.shot });
  layer.style.setProperty('--shot', now.shot);
  layer.style.setProperty('--clear', now.clear);
  return layer;
}
// The active tab's, faded in over the last one, which stays until there's a picture of the new page.
function showGlow() {
  const now = glows.get(state.tabs?.[state.active]?.id), pane = $(flyout ? 'glass' : 'pane');
  if (!now) return;
  pageCorners(now.corners);
  if (pane.lastElementChild?.shot === now.shot) return;
  const layer = glowLayer(now);
  if (flyout) return pane.replaceChildren(layer); // mostly parked, where a fade might not run until it's on screen
  pane.append(layer);
  layer.animate({ opacity: [0, 1] }, reduce.matches ? 0 : 400).onfinish = () => { while (layer.previousSibling) layer.previousSibling.remove(); };
}
// null: the window's plain backdrop, as where the glass has faded out.
function pageCorners(colours) {
  if (flyout) return;
  const all = state.barGlass && (state.glass || state.top), side = state.glass && !state.top;
  const now = JSON.stringify((colours || []).map((c, i) => all || side && i === 2 ? c : null));
  if (now !== pageCorners.sent) send('corners:' + (pageCorners.sent = now));
}
if (!flyout) dark.addEventListener('change', () => { if (glassy()) setTimeout(() => send('snap'), 500); }); // once the page has changed too

// Bookmarks: the bar under the toolbar, and in the overlay the panel, folder lists and edit card (bookmarks.rs). Nook
// sends both webviews the list (folders { folder } in tree order, then { url, title, folder, icon }) and { origin: icon } for those without one.
let marksAll = [], markIcons = {};
const BAR = 'Bookmarks bar'; // the folder other browsers' bars are imported to
const upTo = (f) => f.slice(0, Math.max(0, f.lastIndexOf('/')));
const homeOf = (b) => b.url ? b.folder || '' : upTo(b.folder);
const under = (f) => marksAll.filter((b) => homeOf(b) === f); // folders, then bookmarks
const withinFolder = (f, top) => f === top || f.startsWith(top + '/');
const hasBar = () => marksAll.some((b) => !b.url && b.folder === BAR);
// What the bar shows: what's in "Bookmarks bar", when there is one, then the rest of the top level.
const barItems = () => hasBar() ? [...under(BAR), ...under('').filter((b) => b.url || b.folder !== BAR)] : under('');
const folderName = (f) => f.split('/').pop().replaceAll('∕', '/') || 'Bookmarks'; // bookmarks.rs keeps a "/" as "∕"
const markName = (b) => b.url ? b.title || host(b.url) || b.url : folderName(b.folder);
const keyOf = (b) => b.url ? { url: b.url } : { folder: b.folder };
const sendJson = (cmd, v) => send(cmd + ':' + JSON.stringify(v));
function markIcon(b) {
  const glyph = el('span', {});
  glyph.innerHTML = svg(b.url ? 'globe' : 'folder');
  const src = b.icon || b.url && (() => { try { return markIcons[new URL(b.url).origin + '/']; } catch { return ''; } })();
  if (!src) return glyph.firstChild;
  const img = el('img', { className: 'favicon', alt: '', src, draggable: false });
  img.onerror = () => img.replaceWith(glyph.firstChild);
  return img;
}
function marks(list, icons) {
  [marksAll, markIcons] = [list, icons];
  if (!flyout) drawBar();
  else if (document.body.classList.contains('menu')) { closeOver(); $('menu').querySelector('.marks')?.draw(); } // changed from its own menu, or elsewhere
}

let markDrag = null, markOver = null;
function drawBar() {
  const items = barItems();
  const more = el('button', { className: 'icon', id: 'marks-more', title: 'More bookmarks', ariaLabel: 'More bookmarks', hidden: true });
  more.innerHTML = '<svg viewBox="0 0 16 16"><path d="m4 4 4 4-4 4m4.5-8 4 4-4 4"/></svg>';
  more.onclick = () => sendJson('marks-card', { more: $('marks').querySelectorAll('.mark:not([hidden])').length, x: Math.round(more.getBoundingClientRect().left) });
  $('marks').replaceChildren(...items.map(barItem), more);
  fitBar();
}
// Those that don't fit go in the » list.
function fitBar() {
  const all = [...$('marks').querySelectorAll('.mark')], more = $('marks-more');
  if (!more) return;
  for (const b of all) b.hidden = false;
  more.hidden = true;
  const end = $('marks').clientWidth - 8;
  if (!all.length || all.at(-1).offsetLeft + all.at(-1).offsetWidth <= end) return;
  const first = all.findIndex((b) => b.offsetLeft + b.offsetWidth > end - 34);
  all.slice(first).forEach((b) => { b.hidden = true; });
  more.hidden = false;
}
if (!flyout) new ResizeObserver(fitBar).observe($('marks'));
function barItem(b) {
  const node = el('button', { className: 'mark', draggable: true, title: b.url ? markName(b) + '\n' + b.url : markName(b) }, markIcon(b), el('span', { textContent: markName(b) }));
  if (!b.url) node.ariaHasPopup = 'menu';
  node.dataset.menu = b.url ? 'u' + b.url : 'f' + b.folder;
  node.classList.toggle('held', node.dataset.menu === held);
  node.onclick = (e) => {
    if (!b.url) sendJson('marks-card', { folder: b.folder, x: Math.round(node.getBoundingClientRect().left) });
    else if (e.detail < 2) send((e.ctrlKey || e.metaKey ? 'open:' : 'visit:') + b.url); // a double click opens it once
  };
  node.onauxclick = (e) => { if (e.button === 1 && b.url) send('open:' + b.url); };
  node.oncontextmenu = (e) => { e.preventDefault(); e.stopPropagation(); sendJson('marks-menu', { ...keyOf(b), x: e.clientX, y: e.clientY }); };
  node.ondragstart = (e) => { markDrag = b; e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData(b.url ? 'text/uri-list' : 'text/plain', b.url || markName(b)); };
  node.ondragend = () => { markDrag = null; markHere(null); };
  node.ondragover = (e) => { const where = markDrag && dropAt(e, node, b); markHere(where ? node : null, where); e.stopPropagation(); if (where) e.preventDefault(); };
  node.ondragleave = () => markHere(null);
  node.ondrop = (e) => {
    const where = markDrag && dropAt(e, node, b);
    e.preventDefault();
    e.stopPropagation();
    if (where) {
      const to = where === 'into' ? b.folder : homeOf(b), key = b.url ? 'url' : 'folder';
      const row = under(to).filter((x) => !x.url === !b.url && x[key] !== markDrag[key]);
      moveMark(to, where === 'into' ? undefined : row[row.findIndex((x) => x[key] === b[key]) + (where === 'after')]?.[key]);
    }
    markHere(null);
  };
  return node;
}
function moveMark(to, before) {
  sendJson('bookmark-edit', { do: 'move', ...keyOf(markDrag), to, before });
  markDrag = null;
}
// Where a drop on `b` goes: 'into' a folder, 'before' or 'after' one of the same kind, or nowhere.
function dropAt(e, node, b) {
  const r = node.getBoundingClientRect(), x = (e.clientX - r.left) / r.width;
  if (b.url) return markDrag.url && markDrag.url !== b.url ? (x < .5 ? 'before' : 'after') : null;
  if (markDrag.url) return markDrag.folder === b.folder ? null : 'into';
  if (withinFolder(b.folder, markDrag.folder)) return null;
  return x < .25 ? 'before' : x > .75 ? 'after' : homeOf(markDrag) === b.folder ? null : 'into';
}
function markHere(node, where) {
  markOver?.node.classList.remove(markOver.where);
  markOver = node && { node, where };
  node?.classList.add(where);
}
// The empty rest of the bar: a drop goes last.
$('marks').ondragover = (e) => { if (markDrag) e.preventDefault(); };
$('marks').ondrop = (e) => { e.preventDefault(); if (markDrag) moveMark(hasBar() ? BAR : ''); };
$('marks').oncontextmenu = (e) => { e.preventDefault(); sendJson('marks-menu', { x: e.clientX, y: e.clientY }); };

// Overlay only: bookmarks as a tree (bookmarks.rs's bookmarks_card). c: { right } for all of them, with a search field;
// { folder } for one of the bar's; { more: n } for the bar's from its nth on. Folders open in place.
const FOLD = { duration: 200, easing: 'cubic-bezier(.16, 1, .3, 1)' }; // like the sidebar's groups
const marksOpen = new Set([BAR]); // the panel's open folders, kept until the window closes
function marksCard(c) {
  const all = c.right !== undefined, open = all ? marksOpen : new Set();
  const list = el('div', { className: 'ts-list' }), q = el('input', { id: 'ts-q', type: 'search', placeholder: 'Search bookmarks', ariaLabel: 'Search bookmarks', spellcheck: false, autocomplete: 'off' });
  const row = (b, depth, sub) => {
    const node = el('button', { className: 'item', role: 'menuitem', title: b.url || '' }, markIcon(b), el('span', { className: 'label', textContent: markName(b) }));
    node.style.paddingLeft = 10 + depth * 16 + 'px';
    node.dataset.key = JSON.stringify(keyOf(b));
    if (sub) node.append(el('span', { className: 'sub', textContent: sub }));
    // The list is drawn as it will be, then what's in the folder slides open, or a copy of what was slides shut.
    const toggle = (on = !open.has(b.folder)) => {
      if (on === open.has(b.folder)) return;
      const was = rows, at = rows.indexOf(node);
      open[on ? 'add' : 'delete'](b.folder);
      draw(node.dataset.key, true);
      if (reduce.matches) return;
      const kids = (on ? rows : was).slice(at + 1, at + 1 + Math.abs(rows.length - was.length));
      const box = el('div', { className: 'fold', inert: !on }, ...kids), tall = Math.min(kids.length * 36, 520) + 'px';
      const way = (shut, full) => on ? [shut, full] : [full, shut];
      rows[at].after(box);
      box.animate({ height: way('0px', tall), opacity: way(0, 1) }, FOLD).onfinish = () => { if (!on) box.remove(); };
      rows[at].querySelector('.chev').animate({ transform: way('rotate(-90deg)', 'rotate(0deg)') }, FOLD);
    };
    if (!b.url) {
      node.ariaExpanded = String(open.has(b.folder));
      node.insertAdjacentHTML('beforeend', svg('chev'));
      node.lastChild.classList.add('chev');
    }
    const choose = (tab) => b.url ? send((tab ? 'open:' : 'visit:') + b.url) : toggle();
    node.onmousedown = (e) => { if (e.button < 2) { e.preventDefault(); choose(e.button === 1 || e.ctrlKey || e.metaKey); } };
    node.onkeydown = (e) => {
      if (e.key === 'Enter' || e.key === ' ') choose(e.ctrlKey || e.metaKey);
      else if (!b.url && (e.key === 'ArrowRight' || e.key === 'ArrowLeft')) toggle(e.key === 'ArrowRight');
      else return;
      e.preventDefault();
    };
    node.oncontextmenu = (e) => {
      e.preventDefault();
      if (moving) fit(); // the panel at its full size, not halfway there
      node.focus();
      sendJson('marks-menu', { ...keyOf(b), over: true, x: Math.round(e.clientX + panels[0][0]), y: Math.round(e.clientY + panels[0][1]) });
    };
    return node;
  };
  const tree = (items, depth) => items.flatMap((b) => b.url || !open.has(b.folder) ? [row(b, depth)]
    : [row(b, depth), ...(under(b.folder).length ? tree(under(b.folder), depth + 1) : [empty('Nothing in this folder', depth + 1)])]);
  const empty = (text, depth = 0) => { const p = el('p', { className: 'empty', textContent: text }); p.style.paddingLeft = 10 + depth * 16 + 'px'; return p; };
  let rows = [], placed = false, moving = null; // placed: Nook has put the card up, and showMenu called fit()
  // Draws the list; `key`: the row to focus after. Then tells Nook how tall the card is; `slide`: getting there smoothly.
  function draw(key, slide) {
    const words = q.value.toLowerCase().split(/\s+/).filter(Boolean);
    const top = all ? under('') : c.folder !== undefined ? under(c.folder) : barItems().slice(c.more);
    rows = words.length ? marksAll.filter((b) => b.url && words.every((w) => (b.title + ' ' + b.url + ' ' + b.folder).toLowerCase().includes(w))).map((b) => row(b, 0, folderName(b.folder || ''))) : tree(top, 0);
    if (!rows.length) rows = [empty(words.length ? 'No bookmarks match' : all ? 'No bookmarks yet' + (KEYS.bookmark ? ': ' + KEYS.bookmark + ' adds one' : '') : 'Nothing in this folder')];
    list.replaceChildren(...rows);
    if (key) rows.find((r) => r.dataset.key === key)?.focus();
    if (placed) fit(slide);
  }
  function fit(slide) {
    placed = true;
    const from = Math.round(card.getBoundingClientRect().height);
    moving?.cancel();
    moving = null;
    const h = Math.min(520, rows.length * 36 + (all ? 46 + 45 : 0)); // rows, the search field, and the last row with its line
    panels[0][3] = h + 14; // its glass
    if (!slide || reduce.matches || from === h) {
      send('marks-h:' + h);
      // After a menu over it: as tall as the overlay again, once that has shrunk back.
      const menu = $('menu');
      if (menu.classList.contains('placed')) sized(panels[0][2], h + 14, () => { if (!over) { place(menu); menu.classList.remove('placed'); } });
      return;
    }
    // The overlay is as tall as the taller of the two while the card moves in it. Windows can't see through the rest
    // of it, so there the glass stays that tall and Nook cuts it off at the card's end, frame by frame.
    const windows = document.body.classList.contains('windows'), most = Math.max(from, h), pad = windows ? 0 : 14;
    const cut = (now) => send('marks-h:' + most + ',' + now);
    cut(from);
    const move = moving = (windows ? card : $('menu')).animate({ maxHeight: [from + pad + 'px', h + pad + 'px'] }, FOLD);
    move.onfinish = () => { moving = null; if (card.isConnected) send('marks-h:' + h); };
    requestAnimationFrame(function frame() {
      if (!card.isConnected) return move.cancel(); // another menu took its place
      if (moving !== move || move.playState !== 'running') return;
      if (windows) cut(Math.round(card.getBoundingClientRect().height));
      requestAnimationFrame(frame);
    });
  }
  const card = el('div', { className: 'ts marks' }, list);
  if (all) {
    const field = el('label', { className: 'ts-q' }, q);
    field.insertAdjacentHTML('afterbegin', svg('search'));
    q.oninput = () => draw();
    q.onkeydown = (e) => {
      if (e.key === 'ArrowDown') list.querySelector('.item')?.focus();
      else if (e.key === 'Enter' && q.value) { const first = rows[0].dataset.key; if (first) send('visit:' + JSON.parse(first).url); }
      else return;
      e.preventDefault();
    };
    card.prepend(field);
    card.append(...menuRows([{ sep: true }, { icon: 'bookmarks', label: 'Manage bookmarks', cmd: 'bookmarks' }]));
  }
  card.fit = fit;
  card.draw = () => draw(document.activeElement.dataset.key);
  draw();
  return card;
}

// Overlay only: the card to edit or add a bookmark or folder (bookmarks.rs's bookmarks_edit): e has its url or folder,
// or the folder to add in (add: a bookmark, new: a folder).
function markEdit(e) {
  const isFolder = e.folder !== undefined || e.new !== undefined, adding = e.add ?? e.new;
  const it = adding !== undefined ? null : marksAll.find((b) => isFolder ? !b.url && b.folder === e.folder : b.url === e.url);
  let folder = it ? homeOf(it) : adding || '';
  const field = (id, value) => el('input', { id, value, spellcheck: false, autocomplete: 'off', maxLength: id === 'bm-name' ? 500 : 5000 });
  const name = field('bm-name', it ? (isFolder ? folderName(it.folder) : it.title) : ''), address = field('bm-url', it?.url || '');
  const places = marksAll.filter((b) => !b.url && !(it && isFolder && withinFolder(b.folder, it.folder))).map((b) => b.folder);
  const label = (id, text) => el('label', { htmlFor: id, textContent: text });
  const [nameLabel, urlLabel] = [label('bm-name', 'Name'), label('bm-url', 'Address')];
  const wrong = (input, node, text) => { node.textContent = text; node.classList.add('wrong'); input.focus(); };
  const save = () => {
    const title = name.value.trim();
    if (isFolder) {
      if (!title) return wrong(name, nameLabel, 'Name: give the folder one');
      const path = (folder ? folder + '/' : '') + title.replaceAll('/', '∕');
      if (path !== it?.folder && marksAll.some((b) => !b.url && b.folder === path)) return wrong(name, nameLabel, 'Name: there’s a folder called that already');
      return sendJson('bookmark-edit', { do: 'folder', was: it?.folder || '', name: title, parent: folder });
    }
    const typed = address.value.trim();
    let to;
    try { to = new URL(/^[a-z][a-z\d+.-]*:\/\//i.test(typed) ? typed : 'https://' + typed); } catch { /* said below */ }
    if (!to || !/^https?:$/.test(to.protocol)) return wrong(address, urlLabel, 'Address: enter a website’s, like example.com');
    if (to.href !== it?.url && marksAll.some((b) => b.url === to.href)) return wrong(address, urlLabel, 'Address: bookmarked already');
    sendJson('bookmark-edit', { do: 'bookmark', was: it?.url || '', url: to.href, title, folder });
  };
  for (const input of [name, address]) input.onkeydown = (ev) => { if (ev.key === 'Enter') save(); };
  const form = el('div', { className: 'bm' }, nameLabel, name, ...(isFolder ? [] : [urlLabel, address]),
    label('bm-folder', isFolder ? 'Inside' : 'Folder'), folderPick(places, folder, (f) => { folder = f; }),
    el('div', { className: 'bm-act' }, el('button', { type: 'button', textContent: 'Cancel', onclick: () => send('menu-close') }), el('button', { type: 'button', className: 'primary', textContent: 'Save', onclick: save })));
  form.style.height = (isFolder ? 2 : 3) * 64 + 48 + 'px'; // EDIT_FIELD, EDIT_BUTTONS
  return form;
}

// A workspace's name and colour (spaces.rs's space_card): c is { id (null: a new one), name, color, colors, to: where its
// tabs go if it's deleted }.
function spaceCard(c) {
  let color = c.color;
  const name = el('input', { id: 'bm-name', value: c.name, placeholder: 'Work', spellcheck: false, autocomplete: 'off', maxLength: 40 });
  const label = el('label', { htmlFor: 'bm-name', textContent: 'Name' });
  const save = () => {
    if (!name.value.trim()) { label.textContent = 'Name: give the workspace one'; label.classList.add('wrong'); return name.focus(); }
    sendJson('space-save', { id: c.id, name: name.value, color });
  };
  name.onkeydown = (e) => { if (e.key === 'Enter') save(); };
  const colours = el('div', { className: 'swatches', role: 'radiogroup', ariaLabel: 'Colour' }, ...c.colors.map((k) =>
    el('button', { type: 'button', className: 'swatch g-' + k, role: 'radio', ariaChecked: String(k === color), ariaLabel: k, title: k[0].toUpperCase() + k.slice(1),
      onclick: (e) => { color = k; for (const b of colours.children) b.ariaChecked = String(b === e.currentTarget); } })));
  const button = (textContent, onclick, className = '') => el('button', { type: 'button', textContent, onclick, className });
  const remove = c.to && button('Delete', () => send('space-delete:' + c.id));
  if (remove) remove.title = 'Its tabs move to ' + c.to;
  return el('div', { className: 'bm space' }, label, name, el('label', { textContent: 'Colour' }), colours,
    el('div', { className: 'bm-act' }, ...(remove ? [remove] : []), button(c.id === null ? 'Create' : 'Save', save, 'primary')));
}

// The site card (site.rs's site_card): c is { secure, perms: [[kind, allowed or null], ...] }. Each choice is
// sent as it's made; "ask" is the engine's own question (for sound: just playing).
const KINDS = { location: 'Location', camera: 'Camera', microphone: 'Microphone', notifications: 'Notifications', clipboard: 'Clipboard', sound: 'Sound' };
function siteCard(c) {
  const line = el('p', { className: c.secure ? '' : 'open' }, c.secure ? 'Connection is secure' : 'Connection isn’t encrypted');
  line.insertAdjacentHTML('afterbegin', svg(c.secure ? 'lock' : 'open'));
  const reset = el('button', { type: 'button', className: 'item', disabled: c.perms.every((p) => p[1] === null), onclick: () => send('site-reset') }, el('span', { className: 'label', textContent: 'Reset permissions' }));
  reset.insertAdjacentHTML('afterbegin', svg('reload'));
  const rows = c.perms.map(([kind, allowed]) => {
    const now = allowed === null ? 'ask' : allowed ? 'allow' : 'block';
    const options = kind === 'sound' ? [['ask', 'Allow'], ['block', 'Mute']] : [['ask', 'Ask'], ['allow', 'Allow'], ['block', 'Block']];
    const seg = el('div', { className: 'seg', role: 'radiogroup', ariaLabel: KINDS[kind] }, ...options.map(([value, text]) =>
      el('label', {}, el('input', { type: 'radio', name: 'sc-' + kind, value, checked: value === now, onchange: () => { reset.disabled = false; send('site-set:' + kind + ',' + value); } }), el('span', { textContent: text }))));
    const row = el('div', { className: 'sc-row' }, el('span', { textContent: KINDS[kind] }), seg);
    row.insertAdjacentHTML('afterbegin', svg(kind));
    return row;
  });
  return el('div', { className: 'sc' }, line, ...rows, el('div', { className: 'sep', role: 'separator' }), reset);
}

// The Shields panel (menus.rs's shields_card): c is {site, up, blocked, count}. The switch puts Shields down on
// the site, or back up; Nook reopens the page and draws the panel again.
function shieldsCard(c) {
  const sw = el('input', { type: 'checkbox', className: 'switch', role: 'switch', id: 'sh-switch', checked: c.up, onchange: () => send('shields-toggle') });
  const top = el('label', { className: 'sh-top' + (c.up ? '' : ' down'), htmlFor: 'sh-switch' },
    el('div', {}, el('b', { textContent: c.site }), el('span', { textContent: c.up ? 'Shields are up' : 'Shields are down' })), sw);
  top.insertAdjacentHTML('afterbegin', '<svg viewBox="0 0 16 16"><path d="' + (c.up ? SHIELD : SHIELD + 'M3 3l10 10') + '"/></svg>');
  const body = el('div', { className: 'sh-body' });
  if (!c.up) body.append(el('p', { textContent: 'Ads, trackers, fingerprinting protection and script blocking are off on this site.' }));
  else if (c.count) body.append(el('strong', { textContent: c.blocked }), el('p', { textContent: c.blocked === 1 ? 'tracker or ad blocked on this page' : 'trackers and ads blocked on this page' }));
  else body.append(el('p', { textContent: 'Blocking trackers and ads on this site, as set in Shields settings.' }));
  const more = el('button', { type: 'button', className: 'item', onclick: () => send('shields-settings') }, el('span', { className: 'label', textContent: 'Shields settings' }));
  more.insertAdjacentHTML('afterbegin', svg('settings'));
  return el('div', { className: 'sh' }, top, body, more);
}
// The "Hide my IP" panel (menus.rs's hide_ip_card): c is {state, percent, ip, error, have, running} (tor.rs).
function ipCard(c) {
  const on = c.state === 'on', busy = c.state === 'getting' || c.state === 'connecting';
  const [head, sub, text] = {
    '': ['Sites see your IP address', 'Which shows roughly where you are', c.error || 'Nook can go through Tor, a free network, so sites see another one. It’s slower, and some sites turn it away. Nook restarts for it: your tabs come back, but private windows close.'],
    getting: ['Downloading Tor', c.percent + '% of about 24 MB', 'From the Tor Project. It’s only needed once.'],
    connecting: ['Connecting to Tor', c.percent + '%', c.error || 'Pages wait until it’s done, usually well under a minute. If it gets stuck, your network may block Tor.'],
    on: ['Your IP address is hidden', c.ip ? 'Sites see others, like ' + c.ip : 'Sites see another one', 'If a site turns you away, a new address often helps. Sites you’re signed in to still know it’s you.'],
  }[c.state];
  const top = el('div', { className: 'sh-top' + (on ? '' : ' down') }, el('div', {}, el('b', { textContent: head }), el('span', { textContent: sub })));
  top.insertAdjacentHTML('afterbegin', $('hide-ip').innerHTML);
  const act = (textContent, cmd, className = '') => el('button', { type: 'button', textContent, className, onclick: () => send('tor:' + cmd) });
  const acts = c.state === 'getting' && !c.running ? [act('Cancel', 'cancel')] : on ? [act('New address', 'new'), act('Stop and restart', 'off')] : busy ? [act('Stop and restart', 'off')]
    : [act(c.have ? 'Hide it and restart' : 'Get Tor and restart', 'on', 'primary')];
  return el('div', { className: 'sh ip', role: 'status' }, top, el('div', { className: 'sh-body' }, el('p', { textContent: text })), el('div', { className: 'bm-act' }, ...acts));
}
// Tab search (menus.rs's tab_search): c is {open, closed, h}, menu items each; typing filters them here. The
// query survives the redraw after a tab is closed from the list (keep).
let tsQuery = '';
function tabSearchCard(c, keep) {
  if (!keep) tsQuery = '';
  const list = el('div', { className: 'ts-list' });
  const q = el('input', { id: 'ts-q', type: 'search', placeholder: 'Search tabs', ariaLabel: 'Search tabs', spellcheck: false, autocomplete: 'off', value: tsQuery });
  let first = null;
  const draw = () => {
    tsQuery = q.value;
    const words = q.value.toLowerCase().split(/\s+/).filter(Boolean);
    const hit = (it) => words.every((w) => (it.label + ' ' + it.detail).toLowerCase().includes(w));
    const open = c.open.filter(hit), closed = c.closed.filter(hit);
    first = open[0] || closed[0];
    const items = [];
    if (open.length) items.push({ heading: 'Open tabs' }, ...open);
    if (closed.length) items.push({ heading: 'Recently closed' }, ...closed);
    const rows = menuRows(items);
    rows.forEach((row, k) => row.classList.toggle('on', !!items[k].active)); // one row per item
    list.replaceChildren(...(rows.length ? rows : [el('p', { className: 'empty', textContent: 'No tabs match' })]));
  };
  q.addEventListener('input', draw);
  q.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowDown') { e.preventDefault(); list.querySelector('.item')?.focus(); }
    else if (e.key === 'Enter' && first) { e.preventDefault(); send(first.cmd); }
  });
  draw();
  const field = el('label', { className: 'ts-q' }, q);
  field.insertAdjacentHTML('afterbegin', svg('search'));
  return el('div', { className: 'ts', style: 'height: ' + c.h + 'px' }, field, list);
}
const SHIELD = 'M8 1.8 3.2 3.8v3.4c0 3 2 5.6 4.8 6.8 2.8-1.2 4.8-3.8 4.8-6.8V3.8z';

// Overlay only: a menu opened over the peek sidebar closed. Back to the sidebar, which closes as well if the
// pointer left while the menu was up (its mouseleave was ignored then).
function unmenu() {
  document.body.classList.remove('menu', 'peeking');
  if (!document.documentElement.matches(':hover')) drawer(RAIL, () => send('peek:0'));
}
function pick(i) {
  $('menu').querySelectorAll('.item').forEach((item, j) => item.classList.toggle('sel', j === i));
}
if (flyout) {
  addEventListener('keydown', (e) => {
    if (!document.body.classList.contains('menu')) return;
    if (asking) { if (e.key === 'Escape') asking(false); return; }
    const owner = $('menu').querySelector('[data-submenu]'), inSub = $('sub').contains(document.activeElement);
    if (over && (e.key === 'Escape' || e.key === 'ArrowLeft')) return closeOver();
    // Escape or an arrow back toward the menu leaves the submenu; either arrow on its item opens it.
    if (inSub && subSpec && (e.key === 'Escape' || e.key === 'ArrowLeft' || e.key === 'ArrowRight')) { setSub(false); return owner?.focus(); }
    if (e.key === 'Escape') send('menu-close:here');
    if (document.activeElement === owner && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) return setSub(true, true);
    if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && !e.target.matches('input')) {
      e.preventDefault();
      const items = [...$(inSub ? 'sub' : 'menu').querySelectorAll('.item:not(:disabled)')];
      const at = items.indexOf(document.activeElement); // -1 on the list itself: Down goes to the first, Up to the last
      if (at < 0) return items[e.key === 'ArrowDown' ? 0 : items.length - 1]?.focus();
      items[(at + (e.key === 'ArrowDown' ? 1 : -1) + items.length) % items.length]?.focus();
    }
  });
  // The overlay's see-through room around the panels (the submenu's, while closed) isn't the menu either.
  addEventListener('mousedown', (e) => {
    if (document.body.classList.contains('menu') && !isSuggest && !asking && (e.target === document.body || e.target === document.documentElement)) send('menu-close');
  });
  // Clicking anywhere else closes a menu. Checked a moment later: Nook may have just shown another one.
  addEventListener('blur', () => setTimeout(() => {
    if (!isSuggest && !asking && document.body.classList.contains('menu') && !document.hasFocus()) send('menu-close');
  }, 50));
}

// Called from Nook (every few days): downloads the ad blocking lists and hands their text over. Nook has no HTTP
// client; their servers allow fetch() from any page. Any failure: nothing is sent, Nook tries again later.
async function fetchLists(urls) {
  try {
    const texts = await Promise.all(urls.map(async (u) => {
      const r = await fetch(u, { cache: 'no-cache', credentials: 'omit' });
      if (!r.ok) throw new Error(u + ': ' + r.status);
      return r.text();
    }));
    send('adlists:' + JSON.stringify(texts));
  } catch (e) { console.warn('nook: ad blocking lists', e); }
}

// Nook's update check (update.rs): the latest release's version and downloads, "{}" if there's none yet.
async function checkUpdate(url) {
  try {
    const r = await fetch(url, { cache: 'no-cache', credentials: 'omit' });
    if (r.status === 404) return send('update-info:{}');
    if (!r.ok) throw new Error(r.status);
    const j = await r.json();
    send('update-info:' + JSON.stringify({ tag: j.tag_name, page: j.html_url, assets: (j.assets || []).map((a) => [a.name, a.browser_download_url]) }));
  } catch (e) { console.warn('nook: update check', e); send('update-info:'); }
}

// Overlay only: the window's size, so the background gradient lines up with the window's.
function fit(w, h) {
  document.body.style.setProperty('--w', w + 'px');
  document.body.style.setProperty('--h', h + 'px');
}

// Called from Nook on every window resize, so it stays cheap.
function setMaximized(on) {
  const max = $('max');
  max.classList.toggle('on', on);
  max.title = max.ariaLabel = on ? 'Restore' : 'Maximize';
}

// Called from Nook when the window is closing.
function leave() { document.body.classList.add('out'); }

function el(tag, props, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}

function host(u) {
  try { return new URL(u).hostname.replace(/^www\./, ''); } catch { return ''; }
}

function badge(u) {
  return el('span', { className: 'badge', ariaHidden: 'true', textContent: (host(u) || '?')[0] });
}

// The site's favicon, a spinner while loading, or a letter badge until it reports one or if it fails to load.
function icon(t) {
  if (t.loading) return el('span', { className: 'spinner', ariaHidden: 'true' });
  if (!t.icon) return badge(t.url);
  const img = el('img', { className: 'favicon', alt: '', src: t.icon });
  img.onerror = () => img.replaceWith(badge(t.url));
  return img;
}

const SVG = {
  moon: '<path d="M13 9.5A5.5 5.5 0 0 1 6.5 3 5.5 5.5 0 1 0 13 9.5z"/>',
  sun: '<circle cx="8" cy="8" r="2.7"/><path d="M8 1.8v1.4M8 12.8v1.4M1.8 8h1.4M12.8 8h1.4M3.6 3.6l1 1M11.4 11.4l1 1M12.4 3.6l-1 1M4.6 11.4l-1 1"/>',
  theme: '<circle cx="8" cy="8" r="5.5"/><path d="M8 2.5a5.5 5.5 0 0 1 0 11z" fill="currentColor"/>',
  cut: '<circle cx="4.5" cy="11.5" r="1.8"/><circle cx="11.5" cy="11.5" r="1.8"/><path d="M5.6 10 11 2.5M10.4 10 5 2.5"/>',
  select: '<path d="M3 5V3h2M11 3h2v2M13 11v2h-2M5 13H3v-2M5.5 6h5M5.5 8h5M5.5 10h3"/>',
  puzzle: '<path d="M6.2 4.2v-.6a1.5 1.5 0 0 1 3 0v.6h2.6v2.9h.6a1.5 1.5 0 0 1 0 3h-.6v3.2H3.4v-3.1h.5a1.5 1.5 0 0 0 0-3h-.5v-3z"/>',
  search: '<circle cx="7" cy="7" r="4.5"/><path d="m10.5 10.5 3 3"/>',
  lock: '<rect x="3.5" y="7" width="9" height="6.5" rx="1.5"/><path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2"/>',
  open: '<rect x="3.5" y="7" width="9" height="6.5" rx="1.5"/><path d="M5.5 7V5a2.5 2.5 0 0 1 4.9-.7"/>',
  nook: '<path d="M8 2c.4 2.9 2.1 4.6 5 5-2.9.4-4.6 2.1-5 5-.4-2.9-2.1-4.6-5-5 2.9-.4 4.6-2.1 5-5z"/>',
  reload: '<path d="M13 8a5 5 0 1 1-1.5-3.5M13 2.5v3h-3"/>',
  stop: '<path d="m4.5 4.5 7 7m0-7-7 7"/>',
  // Menu items (menus.rs's main_menu and the tab menu).
  split: '<rect x="2" y="3" width="12" height="10" rx="2"/><path d="M8 3v10"/>',
  space: '<rect x="5" y="5" width="8.5" height="8.5" rx="2"/><path d="M10.5 2.5h-6a2 2 0 0 0-2 2v6"/>',
  plus: '<path d="M8 3v10M3 8h10"/>',
  window: '<rect x="2.5" y="3" width="11" height="10" rx="2"/><path d="M2.5 6h11"/>',
  private: '<circle cx="5" cy="10.5" r="2"/><circle cx="11" cy="10.5" r="2"/><path d="M7 10.5h2M2 7h12M4 7l1.2-3.5h5.6L12 7"/>',
  zoomin: '<circle cx="7" cy="7" r="4.5"/><path d="m10.5 10.5 3 3M5 7h4M7 5v4"/>',
  zoomout: '<circle cx="7" cy="7" r="4.5"/><path d="m10.5 10.5 3 3M5 7h4"/>',
  actual: '<path d="M3 6V3h3m4 0h3v3m0 4v3h-3m-4 0H3v-3"/>',
  history: '<circle cx="8" cy="8" r="5.5"/><path d="M8 5v3l2 1.5"/>',
  download: '<path d="M8 2.5v8M4.5 7 8 10.5 11.5 7M3 13.5h10"/>',
  update: '<circle cx="8" cy="8" r="6"/><path d="M8 11V5M5.5 7.5 8 5l2.5 2.5"/>',
  key: '<circle cx="5.5" cy="10.5" r="3"/><path d="m7.7 8.3 6-6m-2.5 2.5 2 2m-3.5-.5 1.5 1.5"/>',
  eye: '<path d="M1.5 8S4 3.5 8 3.5 14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8z"/><circle cx="8" cy="8" r="2"/>',
  noeye: '<path d="M7 3.6A6 6 0 0 1 8 3.5C12 3.5 14.5 8 14.5 8a11 11 0 0 1-1.7 2.3M4.3 4.3A11 11 0 0 0 1.5 8S4 12.5 8 12.5a6.3 6.3 0 0 0 3.6-1.1M2 2l12 12M6.6 6.6a2 2 0 0 0 2.8 2.8"/>',
  bookmarks: '<path d="M4 2h8v12l-4-3-4 3z"/>',
  folder: '<path d="M2 4.5a1 1 0 0 1 1-1h3.2l1.5 1.5H13a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1z"/>',
  file: '<path d="M4 1.5h5.5l3 3v10h-8.5z"/><path d="M9.5 1.5v3h3"/>',
  settings: '<path d="M2.5 5h6m3 0h2m-11 6h2m3 0h6"/><circle cx="10" cy="5" r="1.5"/><circle cx="6" cy="11" r="1.5"/>',
  fullscreen: '<path d="M9.5 3H13v3.5M13 3 9 7M6.5 13H3V9.5M3 13l4-4"/>',
  devtools: '<path d="m5.5 5-3 3 3 3m5-6 3 3-3 3"/>',
  pin: '<path d="M6 2.5h4M7 2.5v4L4.5 9.5h7L9 6.5v-4M8 9.5V14"/>',
  globe: '<circle cx="8" cy="8" r="5.5"/><path d="M2.5 8h11M8 2.5c1.6 1.6 2.3 3.5 2.3 5.5S9.6 11.9 8 13.5C6.4 11.9 5.7 10 5.7 8S6.4 4.1 8 2.5z"/>',
  copy: '<rect x="5.5" y="5.5" width="8" height="8" rx="1.5"/><path d="M10.5 5.5V4A1.5 1.5 0 0 0 9 2.5H4A1.5 1.5 0 0 0 2.5 4v5A1.5 1.5 0 0 0 4 10.5h1.5"/>',
  back: '<path d="M10 3 5 8l5 5"/>',
  forward: '<path d="m6 3 5 5-5 5"/>',
  peek: '<rect x="2" y="2.5" width="12" height="11" rx="2"/><rect x="5" y="5.5" width="6" height="5" rx="1"/>',
  external: '<path d="M9 2.5h4.5V7m0-4.5L8 8m3.5 1.5v3a1 1 0 0 1-1 1h-7a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1h3"/>',
  image: '<rect x="2.5" y="3" width="11" height="10" rx="2"/><circle cx="6" cy="6.5" r="1.2"/><path d="m3 12 3.5-3.5 2.5 2.5 2-2 2.5 2.5"/>',
  qr: '<rect x="2.5" y="2.5" width="4" height="4" rx=".5"/><rect x="9.5" y="2.5" width="4" height="4" rx=".5"/><rect x="2.5" y="9.5" width="4" height="4" rx=".5"/><path d="M9.5 9.5h1.5v1.5M13.5 9.5v4h-4M11 13.5"/>',
  source: '<path d="m5.5 5-3 3 3 3m5-6 3 3-3 3M9 3.5 7 12.5"/>',
  print: '<path d="M4.5 6V2.5h7V6m-7 5.5h-2v-5h11v5h-2m-7-2h7v4h-7z"/>',
  group: '<rect x="2.5" y="5" width="11" height="8.5" rx="2"/><path d="M4.5 2.5h7"/>',
  ungroup: '<path d="M2.5 7V5a2 2 0 0 1 2-2h2m3 0h2a2 2 0 0 1 2 2v2m0 3v1.5a2 2 0 0 1-2 2h-2m-3 0h-2a2 2 0 0 1-2-2V10"/>',
  edit: '<path d="M10.5 3 13 5.5 6 12.5H3.5V10z"/>',
  chev: '<path d="m4.5 6 3.5 3.5L11.5 6"/>',
  check: '<path d="m3.5 8.5 3 3 6-7"/>',
  up: '<path d="M8 13V3M4 7l4-4 4 4"/>',
  down: '<path d="M8 3v10M4 9l4 4 4-4"/>',
  unload: '<path d="M13 9.5A5.5 5.5 0 1 1 6.5 3a4.5 4.5 0 0 0 6.5 6.5z"/>',
  duplicate: '<rect x="5.5" y="5.5" width="8" height="8" rx="1.5"/><path d="M10.5 5.5V4A1.5 1.5 0 0 0 9 2.5H4A1.5 1.5 0 0 0 2.5 4v5A1.5 1.5 0 0 0 4 10.5h1.5"/>',
  trash: '<path d="M2.5 4.5h11M6.5 7.5v4M9.5 7.5v4M3.8 4.5l.7 9h7l.7-9M6 4.5v-2h4v2"/>',
  close: '<path d="m4.5 4.5 7 7m0-7-7 7"/>',
  sidebar: '<rect x="2" y="3" width="12" height="10" rx="2"/><path d="M6 3v10"/>',
  sound: '<path d="M2 6.2v3.6h2.3L7.8 13V3L4.3 6.2z"/><path d="M10.3 6a2.8 2.8 0 0 1 0 4M12.4 3.9a5.8 5.8 0 0 1 0 8.2"/>',
  muted: '<path d="M2 6.2v3.6h2.3L7.8 13V3L4.3 6.2z"/><path d="m10.5 6.2 3.6 3.6m0-3.6-3.6 3.6"/>',
  // The site card's permissions.
  location: '<path d="M8 14s4.5-4.2 4.5-7.5a4.5 4.5 0 0 0-9 0C3.5 9.8 8 14 8 14z"/><circle cx="8" cy="6.5" r="1.5"/>',
  camera: '<rect x="1.8" y="4" width="8.7" height="8" rx="1.8"/><path d="m10.5 7.2 3.7-2v5.6l-3.7-2"/>',
  microphone: '<rect x="5.8" y="1.8" width="4.4" height="7.4" rx="2.2"/><path d="M3.3 7.5a4.7 4.7 0 0 0 9.4 0M8 12.2v2"/>',
  notifications: '<path d="M4 7a4 4 0 0 1 8 0c0 3 1.3 4 1.3 4H2.7S4 10 4 7zM6.7 13.3a1.5 1.5 0 0 0 2.6 0"/>',
  clipboard: '<rect x="3" y="3" width="10" height="11" rx="1.6"/><path d="M6 3V1.8h4V3a.7.7 0 0 1-.7.7H6.7A.7.7 0 0 1 6 3z"/>',
};
// A toolbar button's id gives that button's own icon.
const svg = (name) => '<svg viewBox="0 0 16 16" aria-hidden="true">' + (SVG[name] ?? $(name).querySelector('svg').innerHTML) + '</svg>';

// Tab open/close animations. render() rebuilds the list, which restarts CSS animations, so each one remembers
// when it started and resumes there (a negative delay). Ids are Nook's tab ids.
const TAB_ANIM = 220; // the longer of tab-in and tab-out
let lastIds = null, rowById = new Map();
const entering = new Map(); // id -> start time
let leaving = []; // { el, before: id of the row it sits above, start }
function animateTabs(ids, now) {
  if (lastIds && !reduce.matches) {
    for (const id of ids) if (!lastIds.includes(id)) entering.set(id, now);
    lastIds.forEach((id, k) => {
      const old = rowById.get(id);
      if (ids.includes(id) || !old) return;
      const ghost = old.cloneNode(true);
      ghost.classList.remove('enter');
      ghost.classList.add('leave');
      if (state.slide) ghost.querySelector('.pill')?.remove(); // it moves on to the next tab
      ghost.inert = true;
      const entry = { el: ghost, before: lastIds.slice(k + 1).find((x) => ids.includes(x)), start: now };
      leaving.push(entry);
      setTimeout(() => { ghost.remove(); leaving = leaving.filter((g) => g !== entry); }, TAB_ANIM);
    });
  }
  lastIds = ids;
}
const SLIDE_MS = 280; // pill-in
let slide = null; // the highlight's way over from the last active tab: { x, y, w, wide, start }
const resume = (node, start, now) => { node.style.animationDelay = (start - now) + 'ms'; };
// Done: else moving the row (a drag) would play it again.
$('tabs').addEventListener('animationend', (e) => e.target.classList.remove('enter', 'fold-in', 'slide', 'turn'));

// A section header: the Pinned tabs (g = { pinned, collapsed }) or a tab group from Rust. Clicking folds it;
// a group's name can be edited in place (renaming), which survives the re-renders that come while typing.
let renaming = null; // { id, value, start, end, fresh }
function renameGroup(id) {
  const g = (state.groups || []).find((g) => g.id === id);
  if (!g || document.body.classList.contains('rail')) return;
  renaming = { id, value: g.name, fresh: true };
  shape = '';
  render(state);
}
let rebuilding = false;
// What the open menu is for (menus.rs's hold) stays lit, also when the list is rebuilt meanwhile.
let held = '';
function hold(key = held) {
  held = key;
  for (const node of document.querySelectorAll('[data-menu]')) node.classList.toggle('held', node.dataset.menu === key);
}

// Several tabs at once: Ctrl+click picks one more or lets it go, Shift+click all the ones up to it, without going there.
// The tab you're on is always one of them. A menu or a drag of any is for all (picks.rs); a plain click or Esc ends it.
const extra = new Set(); // the ids of the others
const picks = () => extra.size ? state.tabs.filter((t, i) => i === state.active || extra.has(t.id)).map((t) => t.id) : [];
function showPicks() {
  for (const [id, row] of rowById) {
    row.classList.toggle('picked', extra.has(id));
    row.querySelector('.name').ariaPressed = extra.has(id) ? 'true' : null;
  }
}
function unpick() {
  if (!extra.size) return;
  extra.clear();
  showPicks();
}
function clickTab(e, id) {
  const on = state.tabs[state.active].id;
  if (!e.shiftKey && !(mac ? e.metaKey : e.ctrlKey)) {
    unpick();
    return send('switch:' + state.tabs.findIndex((t) => t.id === id));
  }
  if (e.shiftKey) {
    const seen = state.tabs.map((t) => t.id).filter((x) => rowById.has(x)), [a, b] = [seen.indexOf(on), seen.indexOf(id)].sort((x, y) => x - y);
    extra.clear();
    seen.slice(a, b + 1).forEach((x) => extra.add(x));
  } else if (!extra.delete(id)) extra.add(id);
  extra.delete(on);
  showPicks();
}
addEventListener('keydown', (e) => { if (e.key === 'Escape' && !dragging && !e.target.matches?.('input')) unpick(); });

// Dragging a tab, or a group by its header. With several tabs picked, they come along: their rows gather in the copy,
// and fan out from it again where it's let go. The list really is reordered on the way: what's dragged stays in it as an
// empty slot that moves past its neighbours, which glide aside, while a copy of it follows the pointer. Nook hears
// where it ended up; what it wants drawn meanwhile waits (render()).
const GLIDE = { duration: 220, easing: 'cubic-bezier(.2, .8, .2, 1)' };
let dragging = null, landing = null; // landing: the next render is Nook's answer to a drop, and its tabs come from here (glide())
// dragging.out: it has left for another window. dragging.guest: it's another window's, held over these.
let glides = [];
const glideKey = (n) => n.matches('.gbox') ? 'b' + n.dataset.group : n.dataset.menu || n.id || n.className;
// Makes a change to the list, then moves everything from where it was seen to where it is now. `from`: where rows that
// weren't there come from (key -> place).
function glide(change, from = []) {
  if (reduce.matches) return change();
  const list = () => [...$('tabs').querySelectorAll('.tab, .section, .divider, .gbox, #new')].filter((n) => !n.inert && !dragging?.node.contains(n) && !n.closest('.tab.out, .gbox.out') && !(state.top && n.matches('.gbox')));
  const seen = (n) => { // a group's box: its tint, which may be on its way (below)
    const r = n.getBoundingClientRect(), tint = n.matches('.gbox') && getComputedStyle(n, '::before');
    return tint ? { left: r.left, top: r.top + parseFloat(tint.top), bottom: r.bottom - parseFloat(tint.bottom) } : r;
  };
  const was = new Map([...from, ...list().map((n) => [glideKey(n), seen(n)])]);
  glides.forEach((a) => a.cancel());
  change();
  const now = list().map((n) => [n, was.get(glideKey(n)), n.getBoundingClientRect()]).filter(([, from]) => from);
  glides = now.map(([n, from, to]) => n.matches('.gbox')
    ? n.animate([{ top: from.top - to.top + 'px', bottom: to.bottom - from.bottom + 'px' }, { top: '0px', bottom: '0px' }], { ...GLIDE, pseudoElement: '::before' })
    : (from.left !== to.left || from.top !== to.top) && n.animate([{ transform: `translate(${from.left - to.left}px, ${from.top - to.top}px)` }, { transform: 'none' }], GLIDE)).filter(Boolean);
}
function grabbable(handle, node) {
  handle.addEventListener('pointerdown', (e) => {
    if (e.button || e.pointerType === 'touch' || dragging || e.target.closest('input, .close, .speaker')) return;
    const stop = () => { for (const [type, f] of [['pointermove', move], ['pointerup', stop], ['pointercancel', stop]]) removeEventListener(type, f); };
    const move = (m) => {
      if (Math.hypot(m.clientX - e.clientX, m.clientY - e.clientY) < 5) return;
      stop();
      const key = glideKey(node); // the list may have been drawn anew since
      const at = node.isConnected ? node : [...$('tabs').querySelectorAll('.tab, .gbox')].find((n) => !n.inert && glideKey(n) === key);
      if (at && !dragging) lift(at, e, m);
    };
    for (const [type, f] of [['pointermove', move], ['pointerup', stop], ['pointercancel', stop]]) addEventListener(type, f);
  });
}
// For glide(): these tabs start where `node` is.
function fan(ids, node) {
  const r = (state.top && node.matches('.gbox') ? node.firstElementChild : node).getBoundingClientRect();
  return ids.map((id) => ['t' + id, r]);
}
// The rows of the other tabs you picked fly to the one you drag.
function gather(rows, to) {
  if (!reduce.matches) for (const row of rows) {
    const r = row.getBoundingClientRect(), c = row.cloneNode(true);
    c.classList.add('gather');
    c.inert = true;
    c.style.cssText = `left: ${r.left}px; top: ${r.top}px; width: ${r.width}px`;
    document.body.append(c);
    c.animate([{ opacity: 1 }, { transform: `translate(${to.left - r.left}px, ${to.top - r.top}px)`, opacity: 0 }], GLIDE).onfinish = () => c.remove();
  }
  glide(() => rows.forEach((row) => row.classList.add('out')));
}
// Along the list: down the sidebar, or across the title row.
const axis = () => state.top ? { at: 'clientX', off: 'offsetLeft', size: 'offsetWidth', scroll: 'scrollLeft', lo: 'left', hi: 'right' }
  : { at: 'clientY', off: 'offsetTop', size: 'offsetHeight', scroll: 'scrollTop', lo: 'top', hi: 'bottom' };
function lift(node, down, now) {
  shape = ''; // the list is about to be reordered here
  hidePreview();
  const a = axis();
  const group = node.matches('.gbox');
  let ids = group ? state.tabs.filter((t) => t.group === +node.dataset.group).map((t) => t.id) : [+node.dataset.menu.slice(1)];
  if (!group && picks().includes(ids[0])) ids = [...new Set([ids[0], ...picks()])]; else unpick();
  const others = group ? [] : ids.slice(1).map((id) => rowById.get(id)).filter((n) => n?.isConnected); // those not in a folded section
  node.classList.remove('enter', 'fold-in');
  const { copy, r, size } = copyOf(node, ids.length);
  dragging = { node, ids, others, group, a, copy, size, from: r[a.lo], grab: down[a.at] - r[a.lo], across: down.clientX - r.left, pointer: now[a.at], home: [node.parentNode, near(node, 1)], next: null, done: false };
  node.classList.add('lifted');
  document.body.classList.add('dragging');
  document.body.append(copy);
  if (others.length) gather(others, r);
  colourLift();
  $('tabs').setPointerCapture(now.pointerId);
  dragFrame();
}
// The copy of a row or a group (of `count` tabs) that follows the pointer, where that is now and how long along the list.
function copyOf(node, count) {
  const a = axis(), group = node.matches('.gbox');
  // On top a group has no box of its own (display: contents), only its chip and tabs.
  const parts = group && state.top ? [...node.children].filter((n) => !n.inert) : [node];
  const rects = parts.map((n) => n.getBoundingClientRect()), r = rects[0], size = rects.at(-1)[a.hi] - r[a.lo];
  const copy = el('div', { className: 'lift', inert: true }, ...parts.map((n, k) => {
    const c = n.cloneNode(true);
    for (const x of [c, ...c.querySelectorAll('.enter, .fold-in, .held')]) x.classList.remove('enter', 'fold-in', 'held');
    c.style.cssText = `flex: none; min-width: 0; max-width: none; width: ${rects[k].width}px`;
    return c;
  }));
  Object.assign(copy.style, { left: r.left + 'px', top: r.top + 'px', width: (state.top ? size : r.width) + 'px', height: r.height + 'px' });
  if (state.top && !group) node.style.cssText = `flex: none; min-width: 0; max-width: none; width: ${size}px`; // the same slot anywhere in the row
  if (count > 1 && !group) copy.append(el('span', { className: 'many', textContent: count }));
  return { copy, r, size };
}
// The row, header, box or line next to one in the list, if any.
function near(n, by) {
  do n = by > 0 ? n.nextElementSibling : n.previousElementSibling; while (n?.inert || n?.matches('.out'));
  return n && n.id !== 'new' ? n : null;
}
// Where one starts and ends along the list, in the window, wherever it's gliding right now.
function span(n) {
  const { a } = dragging;
  if (n.matches('.gbox')) return [span(n.firstElementChild)[0], span([...n.children].findLast((c) => !c.inert && !c.matches('.out')))[1]];
  let at = -$('tabs')[a.scroll];
  for (let p = n; p; p = p.offsetParent) at += p[a.off];
  return [at, at + n[a.size]];
}
const middle = (n) => { const [from, to] = span(n); return (from + to) / 2; };
// The next step for the slot, once an edge of the copy is past the middle of a neighbour; null: it's where it belongs.
// A tab goes into a group past its header, or past its end. Groups don't go into groups, nor among the pinned tabs.
function step() {
  const { node, group, at, size } = dragging, end = at + size;
  const box = group ? null : node.parentNode.closest('.gbox'), next = near(node, 1), prev = near(node, -1);
  if (next) {
    const into = !group && next.matches('.gbox') ? next.firstElementChild : next;
    if (end > middle(into)) return () => into.after(node);
  } else if (box && end > span(node)[1] + 8) return () => box.after(node);
  if (!prev || prev.matches('.pins') || (group && (prev.matches('.divider') || prev.matches('.pinned')))) return null;
  if (!group && prev.matches('.gbox')) return at < span(prev)[1] - 6 ? () => prev.append(node) : null;
  if (box && prev.matches('.section')) return at < span(prev)[0] ? () => box.before(node) : null; // a folded group has only this to aim at
  if (at < middle(prev)) return () => prev.before(node);
  return null;
}
function dragFrame() {
  const d = dragging;
  if (!d || d.done || d.out) return;
  const { a, size, copy } = d, tabs = $('tabs'), r = tabs.getBoundingClientRect(), lo = r[a.lo], hi = r[a.hi], fits = size <= hi - lo;
  if (d.pointer < lo + 24) tabs[a.scroll] -= 8; else if (d.pointer > hi - 24) tabs[a.scroll] += 8;
  d.at = Math.max(fits ? lo : lo - size, Math.min(fits ? hi - size : hi, d.pointer - d.grab));
  if (step()) {
    glide(() => { for (let k = 0, go; k < 500 && (go = step()); k++) go(); });
    colourLift();
  }
  copy.style.translate = state.top ? d.at - d.from + 'px 0px' : '0px ' + (d.at - d.from) + 'px';
  requestAnimationFrame(dragFrame);
}
// The copy wears the colour of the group it would land in.
function colourLift() {
  const { node, group, copy } = dragging, box = node.closest('.gbox');
  copy.className = 'lift ' + ([...box?.classList || []].find((c) => c.startsWith('g-')) || '');
  if (!group) for (const n of [node, copy.firstChild]) n.classList.toggle('grouped', !!box);
}
// The list as it was, without the copy and the slot.
function clearLift({ node, copy }) {
  copy.remove();
  node.classList.remove('lifted');
  node.style.cssText = '';
  dragging = null;
}
// A tab pulled this far off the list, or past the window's edge along it, leaves the window: its row closes up, and a
// copy of it follows the pointer (tear.rs). Nook looks where that is; the mouse stays with this page until it's let go.
const FAR = 40;
function strayed({ clientX: x, clientY: y }) {
  const r = $('tabs').getBoundingClientRect(), above = -FAR - (flyout ? TOP : 0);
  if (state.top) return y > r.bottom + FAR || y < above || x < -FAR || x > innerWidth + FAR;
  return x > r.right + FAR || x < r.left - FAR || y < above || y > innerHeight + FAR;
}
function tear() {
  const d = dragging, r = d.copy.getBoundingClientRect(), y = d.copy.offsetHeight / 2;
  d.out = true;
  glide(() => d.node.classList.add('out'));
  d.copy.hidden = true;
  send('tear:' + [state.top ? d.grab : d.across, state.top ? y : d.grab, r.width, d.group ? d.node.dataset.group : '', ...d.ids]);
}
// From Nook: it's back over these tabs, so it's dragged among them again.
function tearBack() {
  const d = dragging;
  if (!d?.out || d.done) return;
  d.out = d.copy.hidden = false;
  glide(() => d.node.classList.remove('out'));
  dragFrame();
}
// It was let go, or (Escape) it stays after all. settle() is Nook's answer, once the tab is where it goes.
function untear(keep) {
  if (dragging.done) return;
  dragging.done = true;
  if (keep) return send('tear-end');
  send('tear-cancel');
  settle();
}
function settle() {
  const d = dragging;
  if (!d?.out) return;
  const s = d.next || state, now = performance.now();
  clearLift(d);
  document.body.classList.remove('dragging');
  shape = ''; // the list was reordered here
  // Their rows have closed up already: those that stay grow in again.
  lastIds = lastIds?.filter((x) => !d.ids.includes(x) || s.tabs.some((t) => t.id === x));
  d.ids.forEach((id) => entering.set(id, now));
  glide(() => render(s));
  if (flyout && !document.documentElement.matches(':hover')) drawer(RAIL, () => send('peek:0'));
}
// From Nook: another window's tab is held here, at (x, y) (nothing: it left). It's dragged like one of these: a copy slides
// along the list, and its slot goes where it would. `look`, when it comes in: its title, icon and url, how many tabs it is
// and where on it the pointer is (grab); with a colour, it's a whole group, which shows folded. The title and icon are a
// page's, so they only go into text and an image.
function dropHere(x, y, look) {
  if (x === undefined) {
    if (!dragging?.guest) return;
    const { node, copy, next } = dragging;
    copy.remove();
    glide(() => node.remove());
    dragging = null;
    if (next) render(next);
    return;
  }
  if (!dragging && look) {
    shape = '';
    hidePreview();
    const { title, color, count, grab: [across, down] } = look, a = axis();
    const node = color ? el('div', { className: 'gbox g-' + color }, section({ id: 'guest', name: title, color, collapsed: true }, count))
      : el('div', { className: 'tab' }, el('button', { className: 'name' }, icon(look), el('span', { className: 'label', textContent: title })));
    if (color) node.dataset.group = 'guest'; else node.dataset.menu = 'guest';
    glide(() => $('new').before(node));
    const { copy, r, size } = copyOf(node, count);
    copy.querySelector('.favicon')?.replaceWith(icon(look)); // a clone wouldn't turn into the letter when it fails to load
    dragging = { node, group: !!color, a, copy, size, from: r[a.lo], grab: Math.min(state.top ? across : down, size), pointer: state.top ? x : y, next: null, done: false, guest: true };
    node.classList.add('lifted');
    document.body.append(copy);
    colourLift();
    dragFrame();
    // From the pointer onto the list.
    if (!reduce.matches) copy.animate([{ transform: state.top ? `translateY(${y - down - r.top}px)` : `translateX(${x - across - r.left}px)` }, { transform: 'none' }], GLIDE);
  }
  if (dragging?.guest) dragging.pointer = state.top ? x : y;
}
// It was let go, and is one of these now (or several, or all of `group`): at the end, so on to its slot.
function landTabs(ids, group) {
  const d = dragging;
  if (!d?.guest) return;
  const { node } = d, place = placeOf(node);
  d.done = true;
  putDown(d, () => {
    landing = fan(ids, node);
    clearLift(d);
    lastIds?.push(...ids); // no need to grow in: there's room for it
    send(group ? 'group-move:' + [group, place[0]] : 'tab-drop:' + [...place, ...ids]);
  });
}
// The copy glides into its slot.
function putDown({ node, group, copy }, end) {
  if (reduce.matches) return end();
  const to = (group && state.top ? node.firstElementChild : node).getBoundingClientRect(), left = parseFloat(copy.style.left), top = parseFloat(copy.style.top);
  copy.classList.add('down');
  copy.animate([{ translate: copy.style.translate }, { translate: `${to.left - left}px ${to.top - top}px` }], { ...GLIDE, fill: 'forwards' }).onfinish = end;
}
// Where a row is, as "tab-drop" takes it: the tab it's in front of, by id (none: it's the last one there), and its section.
function placeOf(node) {
  const after = near(node, 1), box = node.parentNode.closest('.gbox'), line = $('tabs').querySelector('.divider');
  const pinned = !box && (line ? !!(node.compareDocumentPosition(line) & 4) : node.matches('.pinned')); // 4: the line follows
  return [idOf(after), pinned ? 'pinned' : box?.dataset.group ?? ''];
}
const idOf = (n) => n?.matches('.gbox') ? state.tabs.find((t) => t.group === +n.dataset.group)?.id : n?.matches('.tab') ? n.dataset.menu.slice(1) : '';
// Lets go: the copy glides into its slot, then Nook is told (keep), or everything goes back.
function drop(keep) {
  const d = dragging;
  if (!d || d.done || d.guest) return;
  if (d.out) return untear(keep);
  d.done = true;
  const { node, group, ids, others, home: [parent, next] } = d;
  if (!keep) {
    glide(() => {
      if (next) next.before(node); else if (parent === $('tabs')) $('new').before(node); else parent.append(node);
      others.forEach((n) => n.classList.remove('out'));
    }, fan(ids, node));
    colourLift();
  }
  const after = near(node, 1), moved = keep && (others.length || node.parentNode !== parent || after !== next);
  const message = group ? 'group-move:' + [node.dataset.group, idOf(after)] : 'tab-drop:' + [...placeOf(node), ...ids];
  const click = (e) => { e.stopPropagation(); e.preventDefault(); }; // the one that ends the drag isn't one
  addEventListener('click', click, { capture: true, once: true });
  setTimeout(() => removeEventListener('click', click, true), 50);
  const end = () => {
    clearLift(d);
    document.body.classList.remove('dragging');
    if (moved) { landing = others.length ? fan(ids, node) : []; send(message); } else if (d.next) render(d.next);
    if (flyout && !document.documentElement.matches(':hover')) drawer(RAIL, () => send('peek:0')); // left meanwhile
  };
  putDown(d, end);
}
addEventListener('pointermove', (e) => {
  const d = dragging;
  if (!d || d.guest || d.done) return;
  d.pointer = e[d.a.at];
  if (d.out) e.buttons ? send('tear-move') : drop(true);
  else if (strayed(e)) tear();
});
addEventListener('pointerup', () => drop(true));
for (const type of ['pointercancel', 'lostpointercapture']) addEventListener(type, () => drop(false));
addEventListener('keydown', (e) => { if (dragging && e.key === 'Escape') { e.stopImmediatePropagation(); drop(false); } }, true);
$('tabs').addEventListener('dragstart', (e) => e.preventDefault()); // the browser's own, of a tab's icon

// Where a tab's or group's menu goes: level with the pointer (the overlay sits --top lower), or on top, under it.
function menuAt(e, node) {
  const r = node.getBoundingClientRect();
  return state.top ? Math.round(Math.max(0, r.left)) + ',' + Math.round(r.bottom + 2) : e.clientX + ',' + (e.clientY + (flyout ? TOP : 0));
}
function section(g, count) {
  const mark = el('span', { className: 'mark' });
  if (g.pinned) mark.innerHTML = svg('pin'); else mark.append(el('span', { className: 'dot' })); // shown while renaming
  const head = el('div', { className: 'section ' + (g.pinned ? 'pins' : 'group g-' + g.color), role: 'listitem' });
  if (g.collapsed) head.dataset.folded = '';
  if (!g.pinned && renaming?.id === g.id) {
    const input = el('input', { value: renaming.value, ariaLabel: 'Group name', spellcheck: false, maxLength: 40 });
    const done = (keep) => {
      if (renaming?.id !== g.id) return;
      const value = renaming.value.trim();
      renaming = null;
      if (keep && value) send('group-name:' + g.id + ',' + value);
      shape = '';
      render(state);
    };
    const keep = () => { if (renaming) Object.assign(renaming, { value: input.value, start: input.selectionStart, end: input.selectionEnd }); };
    for (const type of ['input', 'keyup', 'mouseup', 'select']) input.addEventListener(type, keep);
    input.addEventListener('keydown', (e) => { e.stopPropagation(); if (e.key === 'Enter') done(true); else if (e.key === 'Escape') done(false); });
    input.addEventListener('blur', () => { if (!rebuilding && input.isConnected) done(true); });
    head.append(mark, input);
    return head;
  }
  const name = g.pinned ? 'Pinned' : g.name;
  const fold = el('button', { className: 'fold', title: (g.collapsed ? 'Show ' : 'Hide ') + name, ariaLabel: name + ', ' + count + (count === 1 ? ' tab' : ' tabs'), ariaExpanded: String(!g.collapsed),
    onclick: () => send(g.pinned ? 'pins-toggle' : 'group-toggle:' + g.id) },
    ...(g.pinned ? [mark, el('span', { className: 'label', textContent: name })] : [el('span', { className: 'chip' }, el('span', { className: 'label', textContent: name }))]));
  fold.append(el('span', { className: 'count', textContent: count, ariaHidden: 'true' })); // the label above says it
  fold.insertAdjacentHTML('beforeend', svg('chev').replace('<svg ', '<svg class="chev" '));
  head.append(fold);
  if (!g.pinned) head.dataset.menu = 'g' + g.id;
  if (!g.pinned) head.addEventListener('contextmenu', (e) => {
    e.preventDefault();
    send('groupmenu:' + g.id + ',' + menuAt(e, head));
  });
  return head;
}

// Tab previews. thumbs: tab id -> a small JPEG of the tab, made from the pictures Nook sends (thumb()). Nook
// takes one of the tab on screen when it opens or loads, when you leave it, and when the pointer comes into the
// tab list ('snap').
const thumbs = new Map();
function thumb(id, src) {
  // It takes a moment, and comes just as you leave a tab: not while the highlight slides.
  const left = slide ? slide.start + SLIDE_MS - performance.now() : 0;
  if (left > 0) return void setTimeout(() => { if (state.tabs.some((t) => t.id === id)) thumb(id, src); }, left);
  const img = new Image();
  img.onload = () => {
    if (glassy()) glow(id, img);
    if (!state.pictures && bm?.tab !== id) return; // the bookmark card asks for its own
    const c = el('canvas', { width: 448, height: 280 }), k = Math.max(448 / img.width, 280 / img.height);
    c.getContext('2d').drawImage(img, (448 - img.width * k) / 2, 0, img.width * k, img.height * k); // the page's top
    thumbs.set(id, c.toDataURL('image/jpeg', .82));
    if (preview.id === id) showPreview();
    if (bm?.tab === id) bm.pic.src = thumbs.get(id);
  };
  img.src = src;
}
let lastSnap = 0;
$('tabs').addEventListener('mouseenter', () => { if ((state.pictures || state.glass || state.barGlass) && performance.now() - lastSnap > 2000) { lastSnap = performance.now(); send('snap'); } });
// The tab hovered (by id, so it survives re-renders), the delay before its card shows, and when one last hid:
// moving from tab to tab shows the next card at once, like tooltips do. In the full sidebar the card is drawn by
// the overlay, right of the sidebar over the page (remote: what was last asked of Nook); in the peek sidebar,
// which is the overlay already, it floats inside the sidebar.
const preview = { id: null, timer: 0, hidAt: -1e9, remote: '' };
const previewing = () => document.body.classList.contains('previewing');
function hoverTab(id) {
  clearTimeout(preview.timer);
  preview.id = id;
  const warm = preview.remote || $('preview').classList.contains('on') || performance.now() - preview.hidAt < 400;
  preview.timer = setTimeout(showPreview, warm ? 0 : 550);
}
function hidePreview() {
  clearTimeout(preview.timer);
  preview.id = null;
  const card = $('preview');
  if (preview.remote || card.classList.contains('on')) preview.hidAt = performance.now();
  if (preview.remote) send('preview-off');
  if (previewing()) send('preview-off'); // a click on the card itself
  preview.remote = '';
  if (!previewing()) card.classList.remove('on');
}
function fillCard(t) {
  const card = $('preview'), pic = thumbs.get(t.id);
  const g = (state.groups || []).find((g) => g.id === t.group);
  card.classList.toggle('pic', !!pic);
  if (pic) card.querySelector('img').src = pic;
  card.querySelector('.t').textContent = t.title || host(t.url) || 'New tab';
  card.querySelector('.u').textContent = [t.url.startsWith('nook://') ? t.url : host(t.url) || t.url, t.pinned ? 'Pinned' : g?.name, t.asleep ? 'Sleeping' : ''].filter(Boolean).join(' · ');
  return card;
}
function showPreview() {
  if (previewing()) return;
  const i = state.tabs?.findIndex((t) => t.id === preview.id) ?? -1, row = rowById.get(preview.id);
  // Not for the tab on screen, a closed one, or while a menu, a drag or the rail is up.
  if (i < 0 || i === state.active || row?.classList.contains('beside') || !row?.isConnected || dragging || document.body.classList.contains('menu') || document.body.classList.contains('rail')) return hidePreview();
  const t = state.tabs[i], card = fillCard(t), r = row.getBoundingClientRect(), h = card.offsetHeight;
  if (!flyout) {
    // Measured here (same width and styles as the overlay's), drawn there; only asked again when it changes.
    const ask = 'preview:' + t.id + ',' + Math.round(state.top ? r.bottom + 4 : r.top) + ',' + h + ',' + Math.round(Math.max(0, r.left));
    const key = ask + '|' + card.textContent + '|' + card.classList.contains('pic');
    if (key !== preview.remote) { preview.remote = key; send(ask); }
    return;
  }
  const below = r.bottom + 6, above = r.top - 6 - h;
  card.style.top = Math.max(8, below + h <= innerHeight - 8 || above < 8 ? below : above) + 'px';
  card.classList.add('on');
}
// Overlay only, from Nook: show tab `id`'s card, the overlay being placed at x, y (to line the glass up).
function previewCard(id, x, y, seq, w, h) {
  const t = state.tabs?.find((t) => t.id === id);
  if (!t) return send('preview-off');
  document.body.classList.remove('menu', 'peeking');
  if (seq) { document.body.classList.remove('previewing'); void $('preview').offsetWidth; } // replay the entrance
  document.body.classList.add('previewing');
  document.body.style.setProperty('--ox', x);
  document.body.style.setProperty('--oy', y);
  const card = fillCard(t);
  card.style.top = '';
  card.classList.add('on');
  if (seq) { shot = null; send('frost:' + ++frostSeq); } // moving on to the next tab: the same page is behind it
  panels = [null, null, [x, y, w, h]];
  layFrost();
  layPage();
  if (seq) onGlass(() => send('shown:' + seq));
}
$('tabs').addEventListener('scroll', hidePreview, { passive: true });
$('tabs').addEventListener('wheel', (e) => { if (state.top) $('tabs').scrollLeft += e.deltaY; }, { passive: true });
addEventListener('mousedown', hidePreview, true);
addEventListener('keydown', hidePreview, true);
addEventListener('blur', hidePreview);
$('tabs').addEventListener('mouseleave', hidePreview);

// Section folding animations, by section ('pins' or a group id): when it started, whether it's opening, and
// for closing the copies of the rows that went (held at their spot until done, across re-renders).
const FOLD_MS = 200;
const folds = new Map();
let lastFolded = null; // section -> folded, as last rendered
function animateFolds(s, now) {
  const folded = new Map([['pins', !!s.pinsCollapsed], ...(s.groups || []).map((g) => [g.id, g.collapsed])]);
  if (lastFolded && !reduce.matches) {
    const active = s.tabs[s.active]?.id;
    for (const [key, shut] of folded) {
      if (!lastFolded.has(key) || lastFolded.get(key) === shut) continue;
      folds.get(key)?.ghosts.forEach((g) => g.remove());
      // Closing: copies of the rows on show now (before rowById is reset), but not the active tab, which stays.
      const mine = (state.tabs || []).filter((t) => (key === 'pins' ? t.pinned : t.group === key) && t.id !== active);
      const ghosts = shut ? mine.map((t) => rowById.get(t.id)).filter((r) => r?.isConnected).map((r) => {
        const g = r.cloneNode(true);
        g.classList.remove('enter', 'fold-in');
        g.classList.add('fold-out');
        g.inert = true;
        return g;
      }) : [];
      const fold = { start: now, open: !shut, ghosts };
      folds.set(key, fold);
      setTimeout(() => { if (folds.get(key) === fold) { folds.delete(key); ghosts.forEach((g) => g.remove()); } }, FOLD_MS);
    }
  }
  lastFolded = folded;
}

// Everything the drawn list shows but its tabs' names and icons: while that's the same, a page changing those (some chats
// blink their title) changes them in its row, instead of building the whole list anew. '': build it anew.
let shape = '';
const shapeOf = (s) => JSON.stringify([s.active, s.top, s.collapsed, s.pinsCollapsed, s.groups, s.split?.left, s.split?.right, s.space?.id,
  s.tabs.map((t) => [t.id, t.pinned, t.group, t.asleep, t.split, t.speaker, t.muted])]);
const labelOf = (t) => t.title || host(t.url) || (t.url.startsWith('nook://') ? t.url.slice(7) : 'New tab');
const tipOf = (t, g) => (t.pinned ? 'Pinned: ' : g ? g.name + ': ' : '') + labelOf(t) + (t.asleep ? ' (sleeping — reloads when opened)' : '') + (t.muted ? ' (muted)' : t.speaker ? ' (playing sound)' : '') + (t.split ? ' (in split view)' : '');
function renameRows(tabs, was, groups) {
  tabs.forEach((t, i) => {
    const old = was[i], row = rowById.get(t.id); // none in a folded section
    if (!row || (t.title === old.title && t.url === old.url && t.icon === old.icon && t.loading === old.loading)) return;
    const name = row.querySelector('.name');
    if (t.icon !== old.icon || t.loading !== old.loading || (!t.icon && t.url !== old.url)) name.firstElementChild.replaceWith(icon(t));
    name.querySelector('.label').textContent = labelOf(t);
    name.ariaLabel = tipOf(t, groups.get(t.group));
    const close = row.querySelector('.close');
    if (close) close.ariaLabel = 'Close ' + labelOf(t);
  });
}
const put = (node, html) => { if (node.html !== html) node.innerHTML = node.html = html; };

// The same tabs in another order or other groups (a menu's doing): they glide there.
const orderOf = (s) => s.tabs.map((t) => [t.id, t.pinned, t.group]).join();
const rearranged = (was, s) => was.tabs?.length === s.tabs.length && was.top === s.top && was.collapsed === s.collapsed
  && orderOf(was) !== orderOf(s) && s.tabs.every((t) => was.tabs.some((x) => x.id === t.id));

// Called from Rust. Titles and URLs come from web pages, so they only ever go into text, never HTML.
// `shown`: whether anyone sees the list. The overlay's is only drawn while the peek sidebar is out.
function render(s, shown = !flyout || document.body.classList.contains('open'), gliding = false) {
  if (dragging) { dragging.next = s; return; } // the list is in use: drop() comes back to it
  if (landing || (shown && !gliding && rearranged(state, s))) {
    const from = landing || [];
    landing = null;
    return glide(() => render(s, shown, true), from);
  }
  if (!shown) { lastIds = lastFolded = null; extra.clear(); } // what changes unseen doesn't move once it's drawn
  if (!resizing) setSide(s.side);
  document.documentElement.dataset.accent = s.accent;
  const toggled = 'collapsed' in state && state.collapsed !== s.collapsed && state.top === s.top;
  const changed = state.tabs?.[state.active]?.id !== s.tabs[s.active]?.id;
  // Where the highlight is now, even halfway: it leaves from there. No size: it's not on show (a hidden overlay).
  const pillWas = changed && s.slide && state.top === s.top && !reduce.matches && $('tabs').querySelector('.pill')?.getBoundingClientRect();
  if (!flyout && document.body.classList.contains('top') !== s.top) {
    document.body.classList.toggle('top', s.top);
    if (s.top) $('private-pill').before($('space'), $('tabs')); else $('sidebar').append($('tabs'), $('space'));
    hidePreview();
  }
  if (toggled) hidePreview();
  document.body.classList.toggle('bar', s.bar);
  TOP = (s.top ? 72 : 48) + (s.bar ? 34 : 0);
  document.documentElement.style.setProperty('--top', TOP + 'px');
  if (state.space?.id !== s.space?.id) lastIds = null; // another workspace: these tabs didn't just open
  if (changed) extra.clear();
  for (const id of extra) if (!s.tabs.some((t) => t.id === id)) extra.delete(id);
  const now = performance.now(), was = state.tabs;
  animateFolds(s, now); // before state and rowById change: it copies the rows a section's folding hides
  state = s;
  if (!s.pictures) thumbs.clear(); // Settings › Appearance: cards without pictures, so none are kept
  document.body.classList.toggle('glass', s.glass);
  document.body.classList.toggle('bar-glass', s.barGlass);
  if (!glassy()) { $('pane').replaceChildren(); $('glass').replaceChildren(); glows.clear(); pageCorners(); }
  else showGlow();
  animateTabs(s.tabs.map((t) => t.id), now); // before rowById is reset: it copies closing rows from it
  for (const kept of [thumbs, glows]) for (const id of kept.keys()) if (!s.tabs.some((t) => t.id === id)) kept.delete(id);
  if (!shown) { shape = ''; return; }
  const groups = new Map((s.groups || []).map((g) => [g.id, g]));
  const next = shapeOf(s);
  if (next === shape) renameRows(s.tabs, was, groups); else { shape = next; drawList(s, now, groups, changed, pillWas); }
  if (preview.remote || ($('preview').classList.contains('on') && !previewing())) showPreview(); // follows its tab, or hides if it's gone or now active
  const space = $('space');
  space.hidden = !s.space;
  if (s.space) {
    space.className = 'g-' + s.space.color;
    space.querySelector('.label').textContent = s.space.name;
    space.title = space.ariaLabel = 'Workspace: ' + s.space.name;
  }
  if (!flyout) drawToolbar(s, toggled);
}

function drawList(s, now, groups, changed, pillWas) {
  rowById = new Map();
  const rows = [];
  const count = (keep) => s.tabs.filter(keep).length;
  let box = null; // the group box being filled
  const heads = new Map(); // section -> its header, for the folding animations
  s.tabs.forEach((t, i) => {
    const prev = s.tabs[i - 1], g = groups.get(t.group);
    if (!g) box = null;
    if (t.pinned && !prev && !s.top) { // on top, pinned tabs are just icons
      heads.set('pins', section({ pinned: true, collapsed: s.pinsCollapsed }, count((t) => t.pinned)));
      rows.push(heads.get('pins'));
    }
    if (prev?.pinned && !t.pinned) rows.push(el('div', { className: 'divider', role: 'separator' }));
    if (g && prev?.group !== t.group) {
      heads.set(g.id, section(g, count((x) => x.group === g.id)));
      box = el('div', { className: 'gbox g-' + g.color, role: 'group', ariaLabel: g.name }, heads.get(g.id));
      box.dataset.group = g.id;
      grabbable(heads.get(g.id), box); // its header drags the whole group
      rows.push(box);
    }
    // A folded section still shows the active tab.
    if ((t.pinned ? s.pinsCollapsed && !s.top : g?.collapsed) && i !== s.active) return;
    const label = labelOf(t);
    // No title tooltip: the preview card says it all (and the rail opens the peek sidebar, where cards show).
    const name = el('button', { className: 'name', ariaLabel: tipOf(t, g), onclick: (e) => clickTab(e, t.id) },
      icon(t), el('span', { className: 'label', textContent: label }));
    if (i === s.active) name.setAttribute('aria-current', 'page');
    const row = el('div', { className: 'tab' + (i === s.active ? ' on' : '') + (t.asleep ? ' asleep' : ''), role: 'listitem' }, name);
    grabbable(row, row);
    row.dataset.menu = 't' + t.id;
    if (i === s.active) row.prepend(el('i', { className: 'pill' }));
    if (g) row.classList.add('grouped');
    if (t.pinned) row.classList.add('pinned');
    if (s.split && i !== s.active && (i === s.split.left || i === s.split.right)) row.classList.add('beside'); // on screen too
    if (t.split) name.insertAdjacentHTML('beforeend', svg('split').replace('<svg ', '<svg class="pair" '));
    const fold = folds.get(t.pinned ? 'pins' : t.group);
    if (fold?.open && i !== s.active) { row.classList.add('fold-in'); resume(row, fold.start, now); }
    rowById.set(t.id, row);
    const opened = entering.get(t.id);
    if (opened !== undefined && now - opened < TAB_ANIM) { row.classList.add('enter'); resume(row, opened, now); }
    else entering.delete(t.id);
    if (t.speaker || t.muted) {
      const what = (t.muted ? 'Unmute' : 'Mute') + ' tab';
      const speaker = el('button', { className: 'speaker icon', title: what, ariaLabel: what, onclick: () => send('mute-tab:' + i) });
      speaker.innerHTML = svg(t.muted ? 'muted' : 'sound');
      row.append(speaker);
    }
    if (!t.pinned) {
      const close = el('button', { className: 'close icon', title: tip('Close tab', 'close'), ariaLabel: 'Close ' + label, onclick: () => send('close:' + i) });
      close.innerHTML = svg('stop');
      row.append(close);
    }
    // Middle-click closes, right-click opens the tab's menu (pin, duplicate, close).
    row.addEventListener('mousedown', (e) => { if (e.button === 1) e.preventDefault(); });
    row.addEventListener('auxclick', (e) => { if (e.button === 1) send('close:' + i); });
    row.addEventListener('contextmenu', (e) => {
      e.preventDefault();
      const all = picks();
      if (!all.includes(t.id)) unpick();
      send('tabmenu:' + [i, menuAt(e, row), ...(all.includes(t.id) ? all : [])]);
    });
    row.addEventListener('mouseenter', () => hoverTab(t.id));
    row.addEventListener('mouseleave', (e) => { if (!e.relatedTarget?.closest?.('.tab')) hidePreview(); });
    (box ? box.append(row) : rows.push(row));
  });
  const add = el('button', { id: 'new', title: tip('New tab', 'new'), ariaLabel: 'New tab', onclick: () => send('new') },
    el('span', { className: 'label', textContent: 'New tab' }), el('kbd', { textContent: KEYS.new || '' }));
  add.insertAdjacentHTML('afterbegin', '<svg viewBox="0 0 16 16"><path d="M8 3v10M3 8h10"/></svg>');
  rebuilding = true; // removing a focused name field can blur it: that's not the user leaving it
  $('tabs').replaceChildren(...rows, add);
  showPicks();
  hold();
  rebuilding = false;
  if (s.top && changed) setTimeout(() => rowById.get(s.tabs[s.active].id)?.scrollIntoView({ inline: 'nearest', block: 'nearest' }), TAB_ANIM); // once it's its full width
  const field = $('tabs').querySelector('.section input');
  if (field && renaming) {
    field.focus();
    if (renaming.fresh) { field.select(); renaming.fresh = false; }
    else field.setSelectionRange(renaming.start ?? field.value.length, renaming.end ?? field.value.length);
  }
  for (const [key, fold] of folds) {
    const head = heads.get(key);
    if (!head) continue;
    const chev = head.querySelector('.chev');
    if (chev) { chev.classList.add('turn'); chev.style.setProperty('--from', fold.open ? '-90deg' : '0deg'); resume(chev, fold.start, now); }
    fold.ghosts.forEach((g) => resume(g, fold.start, now));
    head.after(...fold.ghosts);
  }
  for (const g of leaving) { // next to the row it sat above, which may be in a group's box
    resume(g.el, g.start, now);
    const next = rowById.get(g.before);
    (next ? next.parentNode : $('tabs')).insertBefore(g.el, next || add);
  }
  const pill = $('tabs').querySelector('.pill');
  if (changed) slide = null;
  if (pill && pillWas?.width) {
    const r = pill.getBoundingClientRect();
    slide = { x: pillWas.left - r.left, y: pillWas.top - r.top, w: pillWas.width, wide: Math.abs(pillWas.width - r.width) > 8, start: now }; // 8: in a group's box or not
  }
  if (pill && slide && now - slide.start < SLIDE_MS) {
    for (const [k, v] of [['--dx', slide.x], ['--dy', slide.y], ['--from-w', slide.w]]) pill.style.setProperty(k, v + 'px');
    pill.classList.add('slide');
    pill.classList.toggle('wide', slide.wide);
    resume(pill, slide.start, now);
  }
}

// The buttons of browser extensions (extensions.rs): [{ id, name, icon, popup }]. Without a pop-up, a click does what it does.
function extensions(list) {
  $('exts').replaceChildren(...list.map((e) => {
    const right = () => Math.round(b.getBoundingClientRect().right);
    const b = el('button', { className: 'icon', id: 'ext:' + e.id, title: e.name, ariaLabel: e.name, ariaHasPopup: e.popup ? 'dialog' : 'false', onclick: () => send((e.popup ? 'ext:' : 'ext-click:') + right() + ':' + e.id) });
    if (e.icon) b.append(el('img', { src: e.icon, alt: '' })); else b.innerHTML = svg('puzzle');
    b.oncontextmenu = (ev) => { ev.preventDefault(); ev.stopPropagation(); send('ext-menu:' + right() + ':' + e.id); };
    return b;
  }));
}

function drawToolbar(s, toggled) {
  document.body.classList.toggle('rail', s.collapsed);
  if (toggled) followSidebar();
  const collapse = $('collapse');
  collapse.classList.toggle('on', !s.collapsed);
  collapse.title = collapse.ariaLabel = s.collapsed ? 'Expand sidebar' : 'Collapse sidebar';
  const reload = $('reload');
  put(reload, svg(s.loading ? 'stop' : 'reload'));
  reload.title = reload.ariaLabel = s.loading ? 'Stop loading' : tip('Reload', 'reload');
  $('progress').hidden = !s.loading;
  const site = $('site');
  const kind = { https: ['lock', 'Connection is secure'], http: ['open', 'Not secure: this page isn’t encrypted'], internal: ['nook', 'Nook page'] }[s.secure] || ['search', ''];
  put(site, s.secure === 'internal' ? LOGO + '<span class="name">Nook</span>' : svg(kind[0]));
  site.className = s.secure;
  site.disabled = s.secure !== 'https' && s.secure !== 'http'; // the card is for websites
  site.title = site.disabled ? kind[1] : kind[1] + ' — permissions for this site';
  site.ariaLabel = site.title || null;
  document.body.classList.toggle('split', !!s.split);
  if (s.split) {
    document.body.classList.toggle('on-left', s.active === s.split.left);
    if (!dividing) document.documentElement.style.setProperty('--at', s.split.at);
  }
  $('store').hidden = !s.store; // an extension's page in Google's store
  $('store').textContent = { add: 'Add to Nook', busy: 'Getting it…', added: 'Added to Nook' }[s.store] || '';
  $('store').classList.toggle('on', s.store === 'add');
  $('reader').hidden = !s.reader;
  $('reader').classList.toggle('on', s.reader === 2);
  $('reader').ariaPressed = String(s.reader === 2);
  $('pip').hidden = !s.pip;
  const heavy = $('heavy');
  heavy.hidden = !s.heavy;
  heavy.title = heavy.ariaLabel = s.heavy === 1 ? 'A background tab is using a lot of your computer' : s.heavy + ' background tabs are using a lot of your computer';
  const zoom = $('zoom');
  zoom.hidden = Math.abs(s.zoom - s.zoomDefault) < 0.001; // Settings › Appearance › Page zoom
  zoom.textContent = Math.round(s.zoom * 100) + '%';
  zoom.title = zoom.ariaLabel = 'Zoom ' + zoom.textContent + ' — reset to ' + Math.round(s.zoomDefault * 100) + '%';
  const off = (id) => s.hiddenButtons.includes(id); // from the toolbar's right-click menu
  for (const id of ['collapse', 'back', 'forward', 'reload', 'star', 'all-marks']) $(id).hidden = off(id);
  $('all-exts').hidden = !document.body.classList.contains('windows') || window.__nookPrivate === true || off('all-exts'); // as extensions themselves
  const ip = $('hide-ip');
  ip.hidden = typeof s.tor !== 'string' || off('hide-ip');
  ip.classList.toggle('on', s.tor === 'on');
  ip.classList.toggle('busy', s.tor === 'getting' || s.tor === 'connecting');
  ip.title = ip.ariaLabel = { on: 'Your IP is hidden', getting: 'Downloading Tor', connecting: 'Connecting to Tor' }[s.tor] || 'Hide my IP';
  $('back').disabled = !s.back;
  $('forward').disabled = !s.forward;
  $('home').hidden = !s.home;
  const ts = $('tabsearch');
  ts.hidden = !s.tabSearch;
  ts.title = ts.ariaLabel = tip('Search tabs', 'tabsearch');
  // Web pages only, like Brave.
  const star = $('star');
  star.disabled = s.secure !== 'https' && s.secure !== 'http';
  star.classList.toggle('on', s.bookmarked);
  star.ariaPressed = String(!!s.bookmarked);
  star.title = star.ariaLabel = s.bookmarked ? 'Edit bookmark' : tip('Bookmark this tab', 'bookmark');
  const tr = $('translate'), to = s.translate;
  tr.hidden = !to;
  if (to) {
    tr.classList.toggle('on', to.on && !to.failed);
    tr.classList.toggle('failed', to.failed);
    tr.classList.toggle('busy', !!to.waits);
    tr.title = tr.ariaLabel = to.waits ? 'Downloading ' + to.waits : to.failed ? 'Couldn’t translate this page' : to.on ? 'Translated to ' + to.to : 'Translate to ' + to.to;
  }
  // Shields, on websites: down shows grey; the count of blocked items when there's one to show.
  const shields = $('shields'), info = s.shields, n = info && info.up && info.count ? info.blocked : 0;
  shields.hidden = !info || off('shields');
  if (info) {
    shields.classList.toggle('down', !info.up);
    shields.lastChild.hidden = !n;
    shields.lastChild.textContent = n > 99 ? '99+' : n;
    shields.title = shields.ariaLabel = info.up ? 'Shields are up' + (n ? ' — ' + n + ' blocked' : '') : 'Shields are down on ' + info.site;
  }
  $('dl').hidden = !s.downloads || off('dl');
  $('dl').classList.toggle('busy', s.downloading);
  setMaximized(s.maximized);
  current = s.url;
  if (document.activeElement !== url || !document.hasFocus()) url.value = s.url; // not while typing there
}

// The buttons: most just send their command (data-send); some say where they are, for a card to hang from.
for (const b of document.querySelectorAll('[data-send]')) b.onclick = () => send(b.dataset.send);
// Ctrl+D works with the bookmark button hidden too: from the address bar then.
const edge = (id, side) => Math.round($($(id).hidden ? 'field' : id).getBoundingClientRect()[side]);
// The second click of a double-click doesn't stop what the first one started.
$('reload').onclick = (e) => { if (!state.loading) send('reload'); else if (e.detail < 2) send('stop'); };
$('star').onclick = () => send('bookmark:' + edge('star', 'left'));
$('site').onclick = () => send('site:' + edge('site', 'left'));
$('shields').onclick = () => send('shields:' + edge('shields', 'right'));
$('hide-ip').onclick = () => send('hide-ip:' + edge('hide-ip', 'right'));
$('translate').onclick = () => send('translate-menu:' + edge('translate', 'right'));
$('all-marks').onclick = () => sendJson('marks-card', { right: edge('all-marks', 'right') });
$('all-exts').onclick = () => send('ext-all:' + edge('all-exts', 'right'));
$('heavy').onclick = () => send('heavy:' + edge('heavy', 'right'));
// Level with the button (the overlay sits --top lower), or under it with the tabs on top.
$('space').onclick = () => {
  const r = $('space').getBoundingClientRect();
  send('space-menu:' + menuAt({ clientX: r.left, clientY: r.top }, $('space')));
};
$('space').oncontextmenu = $('space').onclick;
// Split view: the line between the two pages, dragged (split.rs).
let dividing = false;
const divide = $('divide');
const splitAt = (at) => { document.documentElement.style.setProperty('--at', at); send('split-at:' + at.toFixed(4)); };
divide.onpointerdown = (e) => { if (e.button === 0) { dividing = true; divide.setPointerCapture(e.pointerId); } };
divide.onpointermove = (e) => {
  if (!dividing) return;
  const left = state.top ? GAP : state.collapsed ? RAIL : SIDE, room = innerWidth - left - 2 * GAP;
  splitAt(Math.min(.8, Math.max(.2, (e.clientX - GAP / 2 - left) / room))); // LEAST in split.rs
};
divide.onlostpointercapture = () => { if (dividing) { dividing = false; send('split-done'); } };
divide.ondblclick = () => { splitAt(.5); send('split-done'); };
// The sidebar's edge, dragged: the page follows live, and the new width is saved once it's let go.
let resizing = false;
const grip = $('grip');
const sideAt = (px) => {
  setSide(Math.round(Math.min(400, Math.max(180, px)))); // SIDEBAR in store.rs
  grip.ariaValueNow = SIDE;
  send('side-at:' + SIDE);
};
const sideDone = () => { resizing = false; document.body.classList.remove('resizing'); grip.classList.remove('on'); send('side-done'); };
const sideStart = () => { resizing = true; document.body.classList.add('resizing'); grip.classList.add('on'); hidePreview(); };
[grip.ariaValueMin, grip.ariaValueMax] = [180, 400];
grip.onpointerdown = (e) => { if (e.button === 0) { sideStart(); grip.setPointerCapture(e.pointerId); } };
grip.onpointermove = (e) => { if (resizing) sideAt(e.clientX + 3); }; // the grip's middle
grip.onlostpointercapture = () => { if (resizing) sideDone(); };
grip.ondblclick = () => { sideStart(); sideAt(240); sideDone(); };
grip.onkeydown = (e) => {
  const by = { ArrowLeft: -10, ArrowRight: 10 }[e.key];
  if (!by) return;
  e.preventDefault();
  sideStart(); sideAt(SIDE + by); sideDone();
};
$('find-prev').onclick = () => findStep(true);
$('find-next').onclick = () => findStep(false);
$('find-close').onclick = closeFind;

if (!flyout) send('locale:' + navigator.language);
send('ready:' + (reduce.matches ? 'reduce' : 'motion') + (flyout ? '' : ',bar'));

// Filled in by pages.rs: { tiles: [{ url, name, icon, pinned }], background, most, picture: the end of yours’ address, or null }.
const STATE = /*STATE*/{};
const send = (m) => window.ipc.postMessage(m);
const $ = (id) => document.getElementById(id);
const still = matchMedia('(prefers-reduced-motion: reduce)');

const host = (u) => { try { return new URL(u).hostname.replace(/^www\./, ''); } catch { return ''; } };
function el(tag, props, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}
const nameOf = (site) => site.name || host(site.url);

// The sites, pinned ones first. What you pinned, its order and the background are kept by Nook (start.rs).
let tiles = STATE.tiles || [];
const MAX_PINS = 24; // start.rs
const pins = () => tiles.filter((t) => t.pinned);
const save = () => send('start:' + JSON.stringify({ pins: pins().map(({ url, name }) => ({ url, name })), background: STATE.background, most: STATE.most }));

// Site data comes from web pages: it only goes into text and attributes, never HTML.
function tile(site) {
  const name = nameOf(site);
  const badge = () => el('span', { className: 'badge', ariaHidden: 'true', textContent: name[0] || '?' });
  const icon = site.icon ? el('img', { src: site.icon, alt: '', draggable: false }) : badge();
  if (site.icon) icon.onerror = () => icon.replaceWith(badge());
  const link = el('a', { className: 'tile', href: site.url, title: site.url, draggable: false },
    el('span', { className: 'chip' }, icon), el('span', { className: 'name', textContent: name }));
  const more = el('button', { className: 'more', type: 'button', title: 'More', ariaLabel: 'More for ' + name });
  more.setAttribute('aria-haspopup', 'menu');
  more.innerHTML = '<svg viewBox="0 0 16 16"><path d="M8 3.5v.01M8 8v.01M8 12.5v.01"/></svg>';
  const item = el('div', { className: 'site' }, link, more);
  item.site = site;
  more.onclick = () => openMenu(more, site);
  item.onpointerdown = (e) => grab(e, item);
  // Letting go of a tile you dragged isn't a click on it.
  link.addEventListener('click', (e) => { if (item.dragged) e.preventDefault(); });
  return item;
}
const sites = $('sites');
const items = () => [...sites.querySelectorAll('.site')];
const itemOf = (site) => items().find((i) => i.site === site);
const add = el('button', { id: 'add', type: 'button', className: 'tile' }, el('span', { className: 'chip' }), el('span', { className: 'name', textContent: 'Add site' }));
add.firstChild.innerHTML = '<svg viewBox="0 0 16 16"><path d="M8 3v10M3 8h10"/></svg>';
add.onclick = () => openEdit(null);
const showEmpty = () => { $('empty').hidden = tiles.length > 0 || !STATE.most; };

// Where the tiles are, and then: the ones that moved since glide over. Not `held`, which follows the pointer.
const places = () => { sites.classList.add('settled'); return new Map(items().map((i) => [i, [i.offsetLeft, i.offsetTop]])); };
function glide(was, held) {
  for (const [i, [x, y]] of was) {
    if (i === held || !i.isConnected || still.matches || (x === i.offsetLeft && y === i.offsetTop)) continue;
    i.animate([{ translate: `${x - i.offsetLeft}px ${y - i.offsetTop}px` }, { translate: '0 0' }], { duration: 220, easing: 'cubic-bezier(.2, .8, .2, 1)' });
  }
}
// Puts the tiles in their order.
function arrange() {
  const was = items().length ? places() : new Map();
  const now = tiles.map((t) => itemOf(t) || tile(t));
  sites.replaceChildren(...now, add);
  add.hidden = pins().length >= MAX_PINS;
  showEmpty();
  glide(was);
}
function remove(site) {
  // A whole site would come back as one you visit often; a page of it wouldn't.
  if (!site.pinned || new URL(site.url).pathname === '/') send('forget:' + new URL(site.url).origin + '/');
  tiles = tiles.filter((t) => t !== site);
  save();
  const gone = itemOf(site);
  gone.classList.add('gone');
  // After the shrink (.18s) and gap close (.08s delay + .24s); immediate when motion is reduced.
  setTimeout(() => { gone.remove(); arrange(); }, still.matches ? 0 : 340);
}
// To place `to`. What's before it is pinned too, or the sites you visit most would push it elsewhere tomorrow.
function move(site, to) {
  tiles.splice(tiles.indexOf(site), 1);
  tiles.splice(to, 0, site);
  for (const t of tiles.slice(0, to + 1)) t.pinned = true;
}

// Dragging a tile: it follows the pointer, and the others make room.
function grab(down, item) {
  if (down.button !== 0 || down.target.closest('.more')) return;
  item.dragged = false;
  const [x, y] = [item.offsetLeft, item.offsetTop], [w, h] = [item.offsetWidth / 2, item.offsetHeight / 2];
  const at = tiles.indexOf(item.site);
  const follow = (e) => {
    const [dx, dy] = [e.clientX - down.clientX, e.clientY - down.clientY];
    if (!item.dragged) {
      if (Math.hypot(dx, dy) < 6) return;
      item.dragged = true;
      item.setPointerCapture(down.pointerId);
      item.classList.add('held');
      closeAll();
    }
    const far = (i) => Math.hypot(i.offsetLeft + w - (x + w + dx), i.offsetTop + h - (y + h + dy));
    const near = items().reduce((a, b) => far(b) < far(a) ? b : a);
    if (near !== item) {
      tiles.splice(tiles.indexOf(item.site), 1);
      tiles.splice(items().indexOf(near), 0, item.site);
      // The others around it, not itself: taking it out of the page would lose the pointer.
      const order = tiles.map(itemOf), k = order.indexOf(item), was = places();
      item.before(...order.slice(0, k));
      item.after(...order.slice(k + 1), add);
      glide(was, item);
    }
    item.style.translate = `${x + dx - item.offsetLeft}px ${y + dy - item.offsetTop}px`;
  };
  const end = () => {
    for (const [type, f] of [['pointermove', follow], ['pointerup', end], ['pointercancel', end]]) removeEventListener(type, f);
    if (!item.dragged) return;
    const from = item.style.translate, to = tiles.indexOf(item.site);
    item.style.translate = '';
    item.classList.remove('held');
    if (!still.matches) item.animate([{ translate: from }, { translate: '0 0' }], { duration: 180, easing: 'ease-out' });
    if (to !== at) { move(item.site, to); save(); }
  };
  for (const [type, f] of [['pointermove', follow], ['pointerup', end], ['pointercancel', end]]) addEventListener(type, f);
}

// A tile's ⋮ menu. Right-click stays the one every link has (open in a new tab, in split view, copy).
let opener = null;
function closeAll() {
  $('menu').hidden = $('panel').hidden = true;
  $('customize').ariaExpanded = 'false';
  opener?.classList.remove('open');
  opener = null;
}
function openMenu(button, site) {
  const again = opener === button;
  closeAll();
  if (again) return;
  opener = button;
  button.classList.add('open'); // stays in view while its menu is
  const at = tiles.indexOf(site);
  const row = (textContent, run, disabled = false) => el('button', { type: 'button', role: 'menuitem', textContent, disabled, onclick: () => { closeAll(); run(); } });
  const shift = (by) => () => { move(site, at + by); save(); arrange(); itemOf(site).querySelector('.more').focus(); };
  $('menu').replaceChildren(
    site.pinned
      ? row('Unpin', () => { site.pinned = false; tiles = [...pins(), ...tiles.filter((t) => !t.pinned)]; save(); arrange(); })
      : row('Pin', () => { move(site, pins().length); save(); arrange(); }, pins().length >= MAX_PINS),
    row('Edit…', () => openEdit(site)),
    row('Move left', shift(-1), at === 0),
    row('Move right', shift(1), at === tiles.length - 1),
    row('Remove', () => remove(site)));
  const r = button.getBoundingClientRect(), menu = $('menu');
  menu.hidden = false;
  menu.style.left = Math.max(8, Math.min(r.left, innerWidth - menu.offsetWidth - 8)) + 'px';
  menu.style.top = Math.max(8, Math.min(r.bottom + 4, innerHeight - menu.offsetHeight - 8)) + 'px';
  menu.querySelector('button').focus();
}
$('menu').addEventListener('keydown', (e) => {
  if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
  e.preventDefault();
  const rows = [...$('menu').querySelectorAll('button:enabled')], at = rows.indexOf(document.activeElement);
  rows[(at + (e.key === 'ArrowDown' ? 1 : -1) + rows.length) % rows.length].focus();
});
addEventListener('keydown', (e) => {
  if (e.key !== 'Escape' || ($('menu').hidden && $('panel').hidden)) return;
  const back = opener || $('customize');
  closeAll();
  back.focus();
});
addEventListener('pointerdown', (e) => { if (!e.target.closest('#menu, #panel, #customize, .more')) closeAll(); });

// Adding a site, or changing one: its address and what it's called.
let editing = null;
function openEdit(site) {
  editing = site;
  $('edit-title').textContent = site ? 'Edit site' : 'Add a site';
  $('edit-url').value = site?.url || '';
  $('edit-name').value = site?.name || '';
  $('edit-bad').hidden = true;
  $('edit').showModal();
  $(site ? 'edit-name' : 'edit-url').select();
}
function address(typed) {
  try {
    const url = new URL(/^https?:\/\//i.test(typed) ? typed : 'https://' + typed);
    return /\s/.test(typed) || !(url.hostname.includes('.') || url.hostname === 'localhost') ? null : url.href;
  } catch { return null; }
}
$('edit-cancel').onclick = () => $('edit').close();
$('edit').querySelector('form').addEventListener('submit', (e) => {
  const url = address($('edit-url').value.trim()), name = $('edit-name').value.trim();
  const bad = !url ? 'Enter a full address, like example.com' : tiles.some((t) => t !== editing && t.url.replace(/\/$/, '') === url.replace(/\/$/, '')) ? 'That site is here already.'
    : !editing?.pinned && pins().length >= MAX_PINS ? 'That’s the most there can be: ' + MAX_PINS + '.' : '';
  $('edit-bad').textContent = bad;
  $('edit-bad').hidden = !bad;
  if (bad) { e.preventDefault(); return $('edit-url').focus(); }
  // The icon stays for the same site; a new one has its letter until you've been there.
  const made = { url, name, icon: editing && host(editing.url) === host(url) ? editing.icon : null, pinned: true };
  if (editing) tiles[tiles.indexOf(editing)] = made; else tiles.push(made);
  move(made, editing?.pinned ? tiles.indexOf(made) : pins().length - 1);
  save();
  arrange();
});

// The background, and the panel to choose it.
const BACKGROUNDS = { nook: 'Nook', plain: 'Plain', ocean: 'Ocean', forest: 'Forest', sunset: 'Sunset', night: 'Night', picture: 'Your picture' };
function paint() {
  const root = document.documentElement;
  if (STATE.background === 'picture' && !STATE.picture) STATE.background = 'nook'; // its file is gone
  root.dataset.bg = STATE.background;
  if (STATE.picture) root.style.setProperty('--picture', `url(nook://newtab/picture?${STATE.picture})`);
  for (const b of $('backgrounds').children) {
    b.hidden = b.value === 'picture' && !STATE.picture;
    b.checked = b.value === STATE.background;
  }
  $('picture').textContent = STATE.picture ? 'Choose another picture…' : 'Choose a picture…';
}
for (const [value, title] of Object.entries(BACKGROUNDS)) {
  const b = el('input', { type: 'radio', name: 'bg', value, title, ariaLabel: title, onchange: () => { STATE.background = value; paint(); save(); } });
  b.dataset.bg = value;
  $('backgrounds').append(b);
}
$('customize').onclick = () => {
  const open = $('panel').hidden;
  closeAll();
  $('panel').hidden = !open;
  $('customize').ariaExpanded = String(open);
  if (open) $('backgrounds').querySelector(':checked')?.focus();
};
$('picture').onclick = () => $('file').click();
const complain = (text) => { $('bad').textContent = text; $('bad').hidden = !text; };
// As large as a big screen and no larger, so the start page stays quick: Nook keeps this copy, not your file.
$('file').onchange = async () => {
  const [file] = $('file').files;
  $('file').value = '';
  if (!file) return;
  complain('');
  try {
    const image = await createImageBitmap(file), by = Math.min(1, 2560 / Math.max(image.width, image.height));
    const canvas = el('canvas', { width: Math.max(1, Math.round(image.width * by)), height: Math.max(1, Math.round(image.height * by)) });
    canvas.getContext('2d').drawImage(image, 0, 0, canvas.width, canvas.height);
    send('start-picture:' + canvas.toDataURL('image/jpeg', .85));
  } catch { complain('Nook can’t read that picture. Try a JPEG or PNG.'); }
};
window.__nookPicture = (picture) => {
  if (!picture) return complain('The picture couldn’t be saved.');
  STATE.picture = picture;
  if (!$('panel').hidden) { STATE.background = 'picture'; save(); } // the tab you chose it in
  paint();
};
$('most').checked = STATE.most;
$('most').onchange = () => {
  STATE.most = $('most').checked;
  save();
  if (STATE.most) return location.reload(); // Nook knows which
  tiles = pins();
  arrange();
};

// The logo is the page's own icon (one copy, in the <link> above).
document.querySelector('#brand img').src = document.querySelector('link[rel="icon"]').href;
if (window.__nookPrivate) { // set by Nook in private windows
  $('private').hidden = false;
  document.body.classList.add('private');
  document.title = 'New private tab';
} else {
  tiles = tiles.filter((s) => /^https?:\/\//.test(s.url));
  arrange();
  [...sites.children].forEach((t, i) => t.style.setProperty('--i', i));
  document.body.style.setProperty('--n', sites.children.length);
  $('customize').hidden = false;
  paint();
}

$('search').addEventListener('submit', (e) => {
  e.preventDefault();
  const q = $('q').value.trim();
  if (q) send('go:' + q);
});

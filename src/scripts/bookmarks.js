// Filled in by pages.rs: bookmarks.rs's list (folders { folder } in tree order, then bookmarks { url, title, folder,
// time, icon }), and { origin: icon } from sites.json for those without one. Changes go to Nook ("bookmark-edit"), which sends the new list back
// (__nookBookmarks), as it does when a bookmark changes anywhere else.
const BOOKMARKS = /*BOOKMARKS*/[];
const ICONS = /*ICONS*/{};
const send = (m) => window.ipc.postMessage(m);
const $ = (id) => document.getElementById(id);
function el(tag, props, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}
const svg = (html) => Object.assign(document.createElement('span'), { innerHTML: html }).firstChild;
const GLOBE = '<svg class="fav" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6.5"/><path d="M1.5 8h13M8 1.5c-2 2-2 11 0 13M8 1.5c2 2 2 11 0 13"/></svg>';
const FOLDER = '<svg viewBox="0 0 24 24"><path d="M3 6.5A1.5 1.5 0 0 1 4.5 5H9l2 2h8.5A1.5 1.5 0 0 1 21 8.5v9a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5z"/></svg>';
const OPEN = '<svg viewBox="0 0 24 24"><path d="M3 17.5v-11A1.5 1.5 0 0 1 4.5 5H9l2 2h7.5A1.5 1.5 0 0 1 20 8.5V10M3.4 18.6 6 11.2a1.5 1.5 0 0 1 1.4-1h13.2a1 1 0 0 1 1 1.3l-2 6.5a1.5 1.5 0 0 1-1.4 1H4.5a1.5 1.5 0 0 1-1.1-.4z"/></svg>';
const ARROW = '<svg viewBox="0 0 16 16"><path d="m6 3.5 4.5 4.5L6 12.5"/></svg>';
const DOTS = '<svg viewBox="0 0 16 16"><circle cx="8" cy="3.5" r=".8"/><circle cx="8" cy="8" r=".8"/><circle cx="8" cy="12.5" r=".8"/></svg>';
const host = (u) => { try { return new URL(u).hostname.replace(/^www\./, ''); } catch { return ''; } };
const origin = (u) => { try { return new URL(u).origin + '/'; } catch { return ''; } };
$('import').href = location.href.replace(/bookmarks\/?.*$/, 'welcome/#import');
$('more').append(svg(DOTS));
$('export').onclick = (e) => {
  e.preventDefault();
  if (marks.length) send('bookmark-export');
  else toast('There are no bookmarks to export yet.');
};
window.__nookExported = (r) => toast(r.path ? 'Exported to ' + r.path : 'Couldn’t export: ' + r.error);

// Folders are paths: "Bookmarks bar/Work", '' for the top one.
const parent = (f) => f.slice(0, Math.max(0, f.lastIndexOf('/')));
// A "/" in a folder's name is kept as "∕" (bookmarks.rs), and shown as typed.
const last = (f) => f.split('/').pop();
const nameOf = (f) => last(f).replaceAll('∕', '/') || 'Bookmarks';
const shownPath = (f) => f ? f.split('/').map(nameOf).join(' › ') : 'Bookmarks';
const depth = (f) => f ? f.split('/').length : 0;
const within = (f, top) => f === top || !top || f.startsWith(top + '/');
const chain = (f) => f ? [...chain(parent(f)), f] : ['']; // from the top down to it
let folders, marks, here = '';
const inFolder = (f) => folders.filter((x) => x && parent(x) === f);
function take(list) {
  folders = ['', ...list.filter((b) => !b.url).map((b) => b.folder)];
  marks = list.filter((b) => /^https?:\/\//.test(b.url));
}
// The address says which folder is open, so Back, Forward and reload work.
const link = (f) => '#' + encodeURIComponent(f);
function fromAddress() {
  try { here = decodeURIComponent(location.hash.slice(1)); } catch { here = ''; }
  while (!folders.includes(here)) here = parent(here); // renamed or gone: the nearest one that's there
}

// Which folders are open in the tree, kept between visits. Until you choose: the first two levels, as in Chrome.
let opened = {};
try { opened = JSON.parse(localStorage.getItem('folders')) || {}; } catch { /* starts afresh */ }
const isOpen = (f) => !f || (Object.hasOwn(opened, f) ? opened[f] : depth(f) < 2);
function setOpen(f, on) {
  opened[f] = on;
  try { localStorage.setItem('folders', JSON.stringify(opened)); } catch { /* until the page closes */ }
}

function show() {
  showTree();
  showList();
}
// Rebuilds a list of rows, keeping the keyboard where it was: on the same row, or the one now in its place.
function refill(box, rows) {
  const old = [...box.children], at = old.findIndex((r) => r.contains(document.activeElement));
  const button = at >= 0 && document.activeElement.matches('button');
  box.replaceChildren(...rows);
  if (at < 0) return;
  const row = rows.find((r) => r.dataset.key === old[at].dataset.key) || rows[Math.min(at, rows.length - 1)];
  (row ? (row.matches('a') ? row : row.querySelector(button ? 'button' : 'a')) : $('q')).focus();
}

// Names and addresses come from web pages and other browsers: text and attributes only, never HTML.
function showTree() {
  const seen = folders.filter((f) => !f || chain(parent(f)).every(isOpen));
  const focused = seen.includes(here) ? here : '';
  refill($('tree'), seen.map((f) => {
    const inner = inFolder(f).length > 0;
    const a = el('a', { href: link(f), title: shownPath(f), role: 'treeitem', tabIndex: f === focused ? 0 : -1, ariaLevel: depth(f) + 1, ariaSelected: String(f === here) });
    if (inner && f) a.ariaExpanded = String(isOpen(f));
    a.style.setProperty('--depth', depth(f));
    const arrow = el('i', { className: inner && f ? 'arrow' : '' });
    if (f) arrow.style.width = '22px';
    if (inner && f) {
      arrow.append(svg(ARROW));
      arrow.onclick = (e) => { e.preventDefault(); e.stopPropagation(); setOpen(f, !isOpen(f)); showTree(); };
    }
    a.append(arrow, svg(f === here ? OPEN : FOLDER), el('span', { textContent: nameOf(f) }));
    a.dataset.key = 'f' + f;
    a.onclick = (e) => { if (!e.ctrlKey && !e.metaKey && !e.shiftKey) endSearch(); };
    return dragged(a, { folder: f }, true);
  }));
}
function endSearch() {
  if (!$('q').value) return;
  $('q').value = '';
  showList();
}
function go(f) {
  endSearch();
  location.hash = link(f);
}

function showList() {
  const words = $('q').value.toLowerCase().split(/\s+/).filter(Boolean);
  const found = (text) => words.every((w) => text.toLowerCase().includes(w));
  const dirs = words.length ? folders.filter((f) => f && found(nameOf(f))) : inFolder(here);
  const shown = marks.filter((b) => words.length ? found(b.url + ' ' + b.title + ' ' + b.folder) : b.folder === here);
  const about = (text, title) => el('span', { className: 'host', textContent: text, title: title || '' });
  const more = (name, item) => {
    const button = el('button', { className: 'icon', type: 'button', title: 'More actions', ariaLabel: 'More actions for ' + name, ariaHasPopup: 'menu' }, svg(DOTS));
    button.onclick = (e) => { e.stopPropagation(); openMenu(item, button); };
    return button;
  };
  const rows = dirs.map((f) => {
    const n = inFolder(f).length + marks.filter((b) => b.folder === f).length;
    const row = el('div', { className: 'entry' }, svg(FOLDER), el('a', { href: link(f), textContent: nameOf(f), title: shownPath(f), draggable: false, onclick: endSearch }),
      about(words.length ? 'in ' + nameOf(parent(f)) : n === 1 ? '1 item' : n + ' items', words.length ? shownPath(parent(f)) : ''), more(nameOf(f), { folder: f }));
    row.dataset.key = 'f' + f;
    return dragged(row, { folder: f });
  });
  for (const b of shown) {
    const name = b.title || b.url;
    const icon = b.icon || ICONS[origin(b.url)];
    const fav = icon ? el('img', { className: 'fav', src: icon, alt: '', draggable: false, onerror() { this.replaceWith(svg(GLOBE)); } }) : svg(GLOBE);
    const row = el('div', { className: 'entry' }, fav, el('a', { href: b.url, target: '_blank', title: b.url, textContent: name, draggable: false }),
      words.length ? about(host(b.url) + ' · ' + nameOf(b.folder), shownPath(b.folder)) : about(host(b.url)), more(name, b));
    row.dataset.key = 'u' + b.url;
    rows.push(dragged(row, b));
  }
  refill($('list'), rows);
  $('list').hidden = !rows.length;
  $('crumbs').replaceChildren(...words.length ? [el('span', { textContent: 'Search results' })]
    : chain(here).map((f) => f === here ? el('span', { textContent: nameOf(f), title: shownPath(f) }) : [el('a', { href: link(f), textContent: nameOf(f) }), el('i', { textContent: '›', ariaHidden: 'true' })]).flat());
  $('new-folder').hidden = $('more').hidden = words.length > 0;
  $('empty').hidden = rows.length > 0;
  $('empty').replaceChildren(...words.length ? ['No bookmarks match that.'] : here ? ['Nothing in this folder yet. Drag bookmarks here, or add one from ⋮ above.']
    : ['Bookmark a page with the button left of the address bar or Ctrl+D. ', el('a', { href: $('import').href, textContent: 'Bring yours from another browser' }), '.']);
}

// Changes. `did` is what the message with Undo says once Nook has made it.
let did = '';
function change(op, said) {
  did = said;
  send('bookmark-edit:' + JSON.stringify(op));
}
let hiding;
function toast(text, undo) {
  clearTimeout(hiding);
  $('toast').hidden = !text;
  $('undo').hidden = !undo;
  $('did').textContent = $('status').textContent = text;
  if (text) hiding = setTimeout(() => { $('toast').hidden = true; }, 10000);
}
window.__nookBookmarks = (list, undo) => {
  take(list);
  const was = here;
  if (moving !== null) here = moving;
  moving = null;
  while (!folders.includes(here)) here = parent(here);
  if (here !== was) location.replace(link(here));
  show();
  toast(undo ? did : '', undo);
  did = ''; // the next change may come from the bookmarks bar
};
$('undo').onclick = undo;
function undo() {
  if ($('toast').hidden || $('undo').hidden) return;
  toast('');
  send('bookmark-undo');
}
const quoted = (name) => '“' + (name.length > 60 ? name.slice(0, 59) + '…' : name) + '”';
const nameOfItem = (it) => it.url ? it.title || it.url : nameOf(it.folder);
function remove(it) {
  if (!it.url && !it.folder) return; // the top folder
  change(it.url ? { do: 'delete', url: it.url } : { do: 'delete', folder: it.folder }, 'Deleted ' + quoted(nameOfItem(it)));
}
// `before`: the address or folder it goes in front of; none for last.
function move(it, to, before) {
  if (!it.url && to !== parent(it.folder)) {
    const path = (to ? to + '/' : '') + last(it.folder);
    if (folders.includes(path)) return toast('There’s already a folder named ' + quoted(nameOf(path)) + ' in ' + quoted(nameOf(to)) + '.');
    follow(it.folder, path);
  }
  change({ do: 'move', ...(it.url ? { url: it.url } : { folder: it.folder }), to, before }, 'Moved ' + quoted(nameOfItem(it)) + (to === (it.url ? it.folder : parent(it.folder)) ? '' : ' to ' + quoted(nameOf(to))));
}
let moving = null;
// A folder changed path: the page stays in it, and the tree keeps what was open.
function follow(was, path) {
  for (const f of Object.keys(opened)) if (within(f, was)) setOpen(path + f.slice(was.length), opened[f]);
  if (within(here, was)) moving = path + here.slice(was.length); // until Nook has made the change
}

// The dialog: a bookmark's or folder's name and place, and a bookmark's address. `it`: what's edited, none for new.
let editing;
function edit(it, isFolder, at) {
  editing = { it, isFolder };
  const own = it && isFolder ? it.folder : null;
  const place = own !== null ? parent(own) : it ? it.folder : at;
  $('edit-title').textContent = isFolder ? (it ? 'Edit folder' : 'New folder') : it ? 'Edit bookmark' : 'Add bookmark';
  $('name').value = it ? (isFolder ? nameOf(own) : it.title) : '';
  $('url').value = it && !isFolder ? it.url : '';
  $('url-row').hidden = isFolder;
  $('folder-label').textContent = isFolder ? 'Inside' : 'Folder';
  $('folder').replaceChildren(...folders.filter((f) => own === null || !within(f, own)).map((f) => el('option', { value: f, textContent: '\u2003'.repeat(depth(f)) + nameOf(f), selected: f === place })));
  $('folder').dispatchEvent(new Event('change')); // redraws its dropdown
  $('error').hidden = true;
  $('edit').showModal();
  $('name').select();
}
$('cancel').onclick = () => $('edit').close();
$('edit').querySelector('form').onsubmit = (e) => {
  e.preventDefault();
  const { it, isFolder } = editing, folder = $('folder').value;
  const wrong = (input, text) => { $('error').textContent = text; $('error').hidden = false; input.focus(); };
  const name = $('name').value.trim();
  if (isFolder) {
    if (!name) return wrong($('name'), 'Give the folder a name.');
    const path = (folder ? folder + '/' : '') + name.replaceAll('/', '∕'), was = it ? it.folder : '';
    if (path !== was && folders.includes(path)) return wrong($('name'), 'There’s already a folder with that name there.');
    if (was) follow(was, path);
    if (folder) setOpen(folder, true);
    change({ do: 'folder', was, name, parent: folder }, (was ? 'Saved ' : 'Added ') + quoted(name));
  } else {
    let url = $('url').value.trim(), site;
    try { site = new URL(/^[a-z][a-z\d+.-]*:\/\//i.test(url) ? url : 'https://' + url); } catch { /* said below */ }
    if (!site || !/^https?:$/.test(site.protocol)) return wrong($('url'), 'Enter a website’s address, like example.com.');
    url = site.href;
    const other = marks.find((b) => b.url === url && b !== it && b.url !== it?.url);
    if (other) return wrong($('url'), 'That page is bookmarked already, in ' + quoted(nameOf(other.folder)) + '.');
    change({ do: 'bookmark', was: it ? it.url : '', url, title: name, folder }, (it ? 'Saved ' : 'Added ') + quoted(name || url));
  }
  $('edit').close();
};

// The ⋮ and right-click menu. `it`: a bookmark, a folder, or (`own`) the folder that's open, from its ⋮ button.
let menuFrom;
function openMenu(it, button, x, y, own) {
  const sort = ['Sort by name', () => change({ do: 'sort', folder: it.folder }, 'Sorted ' + quoted(nameOf(it.folder)))];
  const add = [['Add bookmark…', () => edit(null, false, it.folder)], ['New folder…', () => edit(null, true, it.folder)], sort];
  const own_ = [['Edit…', () => edit(it, !it.url)], ['Delete', () => remove(it)]];
  const items = it.url ? [['Open in new tab', () => window.open(it.url, '_blank', 'noopener')], null, ...own_] : it.folder ? (own ? [...add, null, ...own_] : [...own_, null, ...add]) : add;
  const m = $('menu');
  m.replaceChildren(...items.map((i) => i ? el('button', { type: 'button', role: 'menuitem', textContent: i[0], onclick: () => { closeMenu(true); i[1](); } }) : el('hr')));
  m.hidden = false;
  menuFrom = button || document.activeElement;
  const r = button ? button.getBoundingClientRect() : { right: x + m.offsetWidth, top: y, bottom: y };
  m.style.left = Math.max(8, Math.min(innerWidth - 8, r.right) - m.offsetWidth) + 'px';
  m.style.top = Math.max(8, r.bottom + m.offsetHeight + 8 > innerHeight ? r.top - m.offsetHeight - 4 : r.bottom + 4) + 'px';
  m.firstChild.focus();
}
function closeMenu(refocus) {
  if ($('menu').hidden) return;
  $('menu').hidden = true;
  if (refocus) menuFrom.focus();
}
$('menu').onkeydown = (e) => {
  const all = [...$('menu').querySelectorAll('button')], at = all.indexOf(document.activeElement);
  const to = { ArrowDown: (at + 1) % all.length, ArrowUp: (at + all.length - 1) % all.length, Home: 0, End: all.length - 1 }[e.key];
  if (to !== undefined) all[to].focus();
  else if (e.key === 'Escape' || e.key === 'Tab') closeMenu(true);
  else return;
  e.preventDefault();
};
addEventListener('pointerdown', (e) => { if (!$('menu').contains(e.target)) closeMenu(); });
addEventListener('blur', () => closeMenu());
addEventListener('scroll', () => closeMenu(), true);
$('more').onclick = (e) => { e.stopPropagation(); openMenu({ folder: here }, $('more'), 0, 0, true); };
$('new-folder').onclick = () => edit(null, true, here);

// Each row and folder can be dragged, right-clicked, and takes F2 and Delete.
let drag = null, over = null, opening;
function dragged(row, it, inTree) {
  row.draggable = !!(it.url || it.folder);
  row.ondragstart = (e) => {
    drag = it;
    e.dataTransfer.effectAllowed = 'move';
    e.dataTransfer.setData(it.url ? 'text/uri-list' : 'text/plain', it.url || nameOf(it.folder));
    setTimeout(() => row.classList.add('dragging')); // after the browser has taken its picture of the row
  };
  row.ondragend = () => { row.classList.remove('dragging'); drag = null; mark(null); };
  row.ondragover = (e) => {
    const where = drag && place(e, row, it, inTree);
    mark(where ? row : null, where);
    if (where) { e.preventDefault(); e.dataTransfer.dropEffect = 'move'; }
  };
  row.ondragleave = (e) => { if (!row.contains(e.relatedTarget)) mark(null); };
  row.ondrop = (e) => {
    const where = drag && place(e, row, it, inTree), what = drag;
    e.preventDefault();
    drag = null;
    mark(null);
    if (where) drop(what, it, where);
  };
  row.oncontextmenu = (e) => { e.preventDefault(); openMenu(it, null, e.clientX, e.clientY); };
  row.addEventListener('keydown', (e) => {
    if (e.key === 'Delete' || (e.key === 'Backspace' && e.metaKey)) remove(it);
    else if (e.key === 'F2' && (it.url || it.folder)) edit(it, !it.url);
    else return;
    e.preventDefault();
  });
  return row;
}
// Where a drop on `it` goes: 'into' a folder, 'before' or 'after' a row of the same kind, or nowhere (null).
function place(e, row, it, inTree) {
  const r = row.getBoundingClientRect(), y = (e.clientY - r.top) / r.height;
  if (it.url) return drag.url && drag.url !== it.url && !$('q').value ? (y < .5 ? 'before' : 'after') : null;
  if (drag.url) return drag.folder === it.folder ? null : 'into';
  if (within(it.folder, drag.folder)) return null; // itself, or inside itself
  if (it.folder && y < .25) return 'before';
  // Under an open folder in the tree is its first subfolder, not the next folder.
  if (it.folder && y > .75 && !(inTree && isOpen(it.folder) && inFolder(it.folder).length)) return 'after';
  return parent(drag.folder) === it.folder ? null : 'into';
}
function drop(what, it, where) {
  if (where === 'into') return move(what, it.folder);
  const key = it.url ? 'url' : 'folder', to = it.url ? it.folder : parent(it.folder);
  const row = (it.url ? marks.filter((b) => b.folder === to) : inFolder(to).map((folder) => ({ folder }))).filter((x) => x[key] !== what[key]);
  move(what, to, row[row.findIndex((x) => x[key] === it[key]) + (where === 'after')]?.[key]);
}
// Shows where the drop goes; a closed folder in the tree opens when you wait on it.
function mark(row, where) {
  if (over && (over.row !== row || over.where !== where)) over.row.classList.remove(over.where);
  if (over?.row !== row) {
    clearTimeout(opening);
    if (row?.ariaExpanded === 'false') opening = setTimeout(() => { setOpen(row.dataset.key.slice(1), true); showTree(); }, 600);
  }
  row?.classList.add(where);
  over = row && { row, where };
}

// The tree's keys, as in Chrome: up and down choose the folder, left closes it or goes up, right opens it or goes in.
$('tree').addEventListener('keydown', (e) => {
  const rows = [...$('tree').children], at = rows.indexOf(document.activeElement);
  if (at < 0 || e.ctrlKey || e.altKey || e.metaKey) return;
  const f = rows[at].dataset.key.slice(1), open = rows[at].ariaExpanded;
  const row = { ArrowDown: rows[at + 1], ArrowUp: rows[at - 1], Home: rows[0], End: rows.at(-1) }[e.key];
  if (row) go(row.dataset.key.slice(1));
  else if (e.key === 'ArrowLeft' && open === 'true' || e.key === 'ArrowRight' && open === 'false') { setOpen(f, open === 'false'); showTree(); }
  else if (e.key === 'ArrowLeft') go(parent(f));
  else if (e.key === 'ArrowRight') go(inFolder(f)[0] ?? f);
  else return;
  e.preventDefault();
});
addEventListener('keydown', (e) => {
  if ((e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === 'z' && !e.target.closest('input')) { e.preventDefault(); undo(); }
});
addEventListener('hashchange', () => {
  const inTree = $('tree').contains(document.activeElement);
  fromAddress();
  for (const f of chain(parent(here))) if (!isOpen(f)) setOpen(f, true);
  show();
  const row = $('tree').querySelector('[aria-selected=true]');
  row?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  if (inTree) row?.focus();
});
$('q').addEventListener('input', showList);
take(BOOKMARKS);
fromAddress();
show();

// Filled in by pages.rs: [{ url, title, time, icon? }] newest first (time in seconds), and { origin: icon } from sites.json.
const HISTORY = /*HISTORY*/[];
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
const DOTS = '<svg viewBox="0 0 16 16"><circle cx="8" cy="3.5" r=".8"/><circle cx="8" cy="8" r=".8"/><circle cx="8" cy="12.5" r=".8"/></svg>';
const host = (u) => { try { return new URL(u).hostname.replace(/^www\./, ''); } catch { return ''; } };
const origin = (u) => { try { return new URL(u).origin + '/'; } catch { return ''; } };
const dayName = (d) => {
  const today = new Date(); today.setHours(0, 0, 0, 0);
  const days = Math.round((today - new Date(d).setHours(0, 0, 0, 0)) / 864e5);
  const date = d.toLocaleDateString(undefined, { weekday: 'long', month: 'long', day: 'numeric', year: 'numeric' });
  return days === 0 ? 'Today - ' + date : days === 1 ? 'Yesterday - ' + date : date;
};
$('clear-link').href = location.href.replace(/history\/?.*$/, 'settings/#privacy');

let entries = HISTORY.filter((e) => /^https?:\/\//.test(e.url));
const picked = new Set(); // URLs, since removing forgets every visit to that address
let menuFor = null;

function forget(urls) {
  for (const url of urls) send('forget-history:' + url);
  entries = entries.filter((e) => !urls.has(e.url));
  for (const url of urls) picked.delete(url);
  show();
}

// Titles and URLs come from web pages: text and attributes only, never HTML.
function show() {
  const words = $('q').value.toLowerCase().split(/\s+/).filter(Boolean);
  const shown = entries.filter((e) => words.every((w) => (e.url + ' ' + e.title).toLowerCase().includes(w)));
  const cards = [];
  let day = '', card;
  for (const e of shown) {
    const when = new Date(e.time * 1000);
    if (dayName(when) !== day) {
      day = dayName(when);
      card = el('section', { className: 'card' }, el('h2', { textContent: day }));
      cards.push(card);
    }
    const name = e.title || e.url;
    const box = el('input', { type: 'checkbox', checked: picked.has(e.url), ariaLabel: 'Select ' + name });
    box.onchange = () => { box.checked ? picked.add(e.url) : picked.delete(e.url); box.parentNode.classList.toggle('picked', box.checked); bar(); };
    // The page's own icon (saved with the entry), else its site's from the start page's list.
    const icon = [e.icon, ICONS[origin(e.url)]].find((i) => typeof i === 'string' && /^(https?:|data:image\/)/.test(i));
    const fav = icon ? el('img', { className: 'fav', src: icon, alt: '', onerror() { this.replaceWith(svg(GLOBE)); } }) : svg(GLOBE);
    const more = el('button', { className: 'icon', type: 'button', title: 'More actions', ariaLabel: 'More actions for ' + name, ariaHasPopup: 'menu' });
    more.append(svg(DOTS));
    more.onclick = (ev) => { ev.stopPropagation(); openMenu(more, e); };
    card.append(el('div', { className: 'entry' + (picked.has(e.url) ? ' picked' : '') }, box,
      el('time', { dateTime: when.toISOString(), textContent: when.toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' }) }),
      fav, el('a', { href: e.url, title: e.url, textContent: name }), el('span', { className: 'host', textContent: host(e.url) }), more));
  }
  $('list').replaceChildren(...cards);
  $('empty').hidden = shown.length > 0;
  $('empty').textContent = entries.length ? 'No history matches that.' : 'Pages you visit will show up here. Private windows aren’t recorded.';
  bar();
}
function bar() {
  $('picked').hidden = picked.size === 0;
  $('count').textContent = picked.size + ' selected';
  for (const node of document.querySelectorAll('.top > h1, .top > .search')) node.hidden = picked.size > 0;
}

function openMenu(button, e) {
  menuFor = e;
  const r = button.getBoundingClientRect();
  $('menu').hidden = false;
  $('menu').style.left = Math.max(8, r.right - $('menu').offsetWidth) + 'px';
  $('menu').style.top = (r.bottom + $('menu').offsetHeight + 8 > innerHeight ? r.top - $('menu').offsetHeight - 4 : r.bottom + 4) + 'px';
  $('more').focus();
  $('menu').returnTo = button;
}
function closeMenu(refocus) {
  if ($('menu').hidden) return;
  $('menu').hidden = true;
  if (refocus) $('menu').returnTo.focus();
}
$('more').onclick = () => { closeMenu(); $('q').value = host(menuFor.url); show(); $('q').focus(); };
$('remove').onclick = () => { closeMenu(); forget(new Set([menuFor.url])); };
$('menu').addEventListener('keydown', (ev) => {
  if (ev.key === 'ArrowDown' || ev.key === 'ArrowUp') { ev.preventDefault(); (document.activeElement === $('more') ? $('remove') : $('more')).focus(); }
  if (ev.key === 'Tab') { ev.preventDefault(); }
});
addEventListener('keydown', (ev) => {
  if (ev.key !== 'Escape') return;
  if (!$('menu').hidden) closeMenu(true);
  else if (picked.size) { picked.clear(); show(); }
});
addEventListener('click', (ev) => { if (!$('menu').contains(ev.target)) closeMenu(); });
addEventListener('scroll', () => closeMenu(), true);

for (const id of ['cancel', 'cancel2']) $(id).onclick = () => { picked.clear(); show(); };
$('delete').onclick = () => forget(new Set(picked));
$('q').addEventListener('input', show);
show();

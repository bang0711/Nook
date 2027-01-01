// nook://extensions. extensions.rs sends everything it shows (window.__nookExtensions), first when asked ("ext-list"):
// { works, list, catalog, pending, busy, error, note }. Names and texts are the extensions' own: text only, never HTML.
const send = (m) => window.ipc.postMessage(m);
const $ = (id) => document.getElementById(id);
function el(tag, props, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}
const PUZZLE = '<svg viewBox="0 0 24 24"><path d="M9.5 6.5v-1a2.2 2.2 0 0 1 4.4 0v1h4v4.3h.9a2.2 2.2 0 0 1 0 4.4h-.9V20h-12v-4.6h.8a2.2 2.2 0 0 0 0-4.4h-.8V6.5z"/></svg>';
const picture = (e) => {
  const box = el('span', { className: 'kind', ariaHidden: 'true' });
  if (e.icon) box.append(el('img', { src: e.icon, alt: '' })); else box.innerHTML = PUZZLE;
  return box;
};

const ICONS = {
  globe: '<circle cx="8" cy="8" r="5.5"/><path d="M2.5 8h11M8 2.5c1.6 1.6 2.3 3.5 2.3 5.5S9.6 11.9 8 13.5C6.4 11.9 5.7 10 5.7 8S6.4 4.1 8 2.5z"/>',
  shield: '<path d="M8 1.8 13 3.6v4c0 3.2-2.1 5.5-5 6.6-2.9-1.1-5-3.4-5-6.6v-4z"/><path d="m5.8 7.9 1.6 1.6 2.9-3"/>',
  key: '<circle cx="5.3" cy="10.7" r="2.8"/><path d="m7.3 8.7 5.9-5.9M10.6 5.4l2 2"/>',
  pin: '<path d="M6 2.5h4M7 2.5v4L4.5 9.5h7L9 6.5v-4M8 9.5V14"/>',
  settings: '<path d="M2.5 5h6m3 0h2m-11 6h2m3 0h6"/><circle cx="10" cy="5" r="1.5"/><circle cx="6" cy="11" r="1.5"/>',
  check: '<path d="M13 8a5 5 0 1 1-1.5-3.5M13 2.5v3h-3"/>',
  trash: '<path d="M2.5 4.5h11M6.5 7.5v4M9.5 7.5v4M3.8 4.5l.7 9h7l.7-9M6 4.5v-2h4v2"/>',
};
const svg = (name) => `<svg viewBox="0 0 16 16" aria-hidden="true">${ICONS[name]}</svg>`;
const tool = (icon, text, onclick, more) => el('button', { className: 'icon', type: 'button', title: text, ariaLabel: text, innerHTML: svg(icon), onclick, ...more });

// What it can do, a line each.
function abilities(e) {
  const sites = e.sites.includes('*') ? 'all websites, including what you type' : e.sites.join(', ');
  const line = (icon, text) => { const li = el('li', { innerHTML: svg(icon) }); li.append(text); return li; };
  return [...(sites ? [line('globe', 'Read and change everything on ' + sites)] : []), ...e.access.map((t) => line('key', t))];
}
const where = (e) => e.sites.includes('*') ? 'All websites' : e.sites.length > 1 ? e.sites.length + ' websites' : e.sites[0] || 'No websites';

let asking = '', now, open = new Set();
window.__nookExtensions = (s) => {
  now = s;
  $('never').hidden = s.works;
  $('file').hidden = $('note').hidden = $('other').hidden = !s.works;
  $('file').disabled = !!s.busy;
  $('error').hidden = !s.error;
  $('error').textContent = s.error || '';
  const coming = s.busy?.startsWith('store-') && !s.list.some((e) => e.key === s.busy);
  $('said').hidden = !s.note && !coming;
  $('said').textContent = s.note || (coming ? 'Getting it from the Chrome store…' : '');
  const focused = document.activeElement?.dataset?.key;
  $('mine').hidden = !s.list.length;
  $('list').replaceChildren(...s.list.map(card));
  $('more').hidden = !s.works || !s.catalog.length;
  $('catalog').replaceChildren(...s.catalog.map((c) => el('div', { className: 'row' },
    el('div', {}, el('strong', { textContent: c.name }), el('p', { textContent: c.about }), el('p', { className: 'from', textContent: 'github.com/' + c.repo })),
    keyed(el('button', { type: 'button', textContent: s.busy === c.key ? 'Getting it…' : 'Get', disabled: !!s.busy, ariaLabel: 'Get ' + c.name, onclick: () => send('ext-get:' + c.key) }), 'get ' + c.key))));
  if (focused) document.querySelector(`[data-key="${CSS.escape(focused)}"]`)?.focus();
  ask(s.pending);
};
// Redrawing keeps the focus on the same control.
function keyed(node, key) { node.dataset.key = key; return node; }

// From Google's store, which Nook only asks when you do.
function age(e) {
  const days = Math.floor((Date.now() / 1000 - e.checked) / 86400);
  const when = days < 1 ? 'today' : days === 1 ? 'yesterday' : days + ' days ago';
  return 'Chrome store · checked ' + when + (days >= 30 ? '. There may be a newer version.' : '');
}

// Added before Nook could click it, and it does nothing on its own: getting it again asks for what it needs.
const buttonless = (e) => !e.popup && e.click === undefined && !e.sites.length;

function card(e) {
  const lines = abilities(e), none = el('li', { innerHTML: svg('shield') });
  none.append('It can’t read or change the websites you visit');
  const can = el('details', { open: open.has(e.key) },
    keyed(el('summary', {}, 'What it can do', el('span', { className: e.sites.includes('*') ? 'reach all' : 'reach', textContent: where(e) })), 'can ' + e.key),
    el('ul', {}, ...(lines.length ? lines : [none])));
  can.ontoggle = () => (can.open ? open.add(e.key) : open.delete(e.key));
  const busy = now.busy === e.key, get = () => send('ext-get:' + e.key), actions = el('div', { className: 'do' });
  const ask = e.update ? `Update to ${e.update}` : e.checked && buttonless(e) ? 'Make its button work' : '';
  if (ask) actions.append(keyed(el('button', { className: 'ask', type: 'button', textContent: busy ? 'Getting it…' : ask, onclick: get, disabled: !!now.busy, title: 'It wants to do more than before, so Nook asks first' }), 'update ' + e.key));
  if ((e.popup || e.click) && e.on) actions.append(keyed(tool('pin', 'Show in the toolbar', () => send(`ext-shown:${e.key},${e.shown ? 0 : 1}`), { ariaPressed: String(e.shown) }), 'shown ' + e.key));
  if (e.options && e.on) actions.append(keyed(tool('settings', 'Options', () => send('ext-options:' + e.key)), 'options ' + e.key));
  if (e.checked && !ask) actions.append(keyed(tool('check', busy ? 'Checking…' : 'Check for a new version', get, { disabled: !!now.busy, ariaBusy: String(busy) }), 'check ' + e.key));
  actions.append(keyed(tool('trash', 'Remove', () => remove(e)), 'remove ' + e.key));
  return el('section', { className: 'card ext' + (e.on ? '' : ' off') },
    el('div', { className: 'about' }, picture(e),
      el('div', { className: 'what' }, el('div', { className: 'name' }, el('strong', { textContent: e.name }), el('span', { textContent: e.version })), el('p', { textContent: e.about }), ...(e.checked ? [el('p', { className: 'from', textContent: age(e) })] : [])),
      keyed(el('input', { type: 'checkbox', className: 'switch', role: 'switch', checked: e.on, ariaLabel: e.name, onchange: (ev) => send(`ext-on:${e.key},${ev.target.checked ? 1 : 0}`) }), 'on ' + e.key)),
    el('div', { className: 'foot' }, can, actions));
}

// One dialog for both questions; `done` gets the answer.
let done = null;
function show(title, sub, lines, yes, answer) {
  $('ask-title').textContent = title;
  $('ask-sub').textContent = sub;
  $('ask-list').replaceChildren(...lines);
  $('ask-yes').textContent = yes;
  done = answer;
  $('ask').returnValue = '';
  if (!$('ask').open) $('ask').showModal();
}
$('ask').onclose = () => { const f = done; done = null; f?.($('ask').returnValue === 'yes'); };

function ask(p) {
  const id = p ? p.folder : '';
  if (id === asking) return;
  asking = id;
  if (!p) { done = null; $('ask').close(); return; } // answered in another tab
  const old = now.list.find((e) => e.key === p.key);
  const same = old && old.version === p.version && p.click && !old.click; // only its button is new
  const title = same ? `Add ${p.name}’s button?` : old ? `Replace ${old.name} ${old.version} with ${p.version}?` : `Add ${p.name} ${p.version}?`;
  const lines = abilities(p);
  show(title, p.wide ? 'It works on the page you’re on when you click its button. Nook can’t limit it to that page, so it will be able to:' : lines.length ? 'It will be able to:' : 'It can’t read or change the websites you visit.', lines, old && !same ? 'Replace' : 'Add', (yes) => send(yes ? 'ext-add' : 'ext-cancel'));
}
function remove(e) {
  show(`Remove ${e.name}?`, 'What it saved, such as its settings, goes too.', [], 'Remove', (yes) => { if (yes) send('ext-remove:' + e.key); });
}
$('file').onclick = () => send('ext-file');
$('browse').onclick = () => send('ext-browse');
send('ext-list');

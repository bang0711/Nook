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
const button = (text, onclick, more) => el('button', { className: 'text', type: 'button', textContent: text, onclick, ...more });

// What it can do, a line each.
function abilities(e) {
  const sites = e.sites.includes('*') ? ['Read and change everything on all websites, including what you type']
    : e.sites.length ? ['Read and change everything on ' + e.sites.join(', ')] : [];
  const all = [...sites, ...e.access];
  return all.length ? all : ['Nothing on the websites you visit'];
}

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
  return 'From the Chrome store, checked ' + when + (days >= 30 ? '. There may be a newer version.' : '');
}

function card(e) {
  const flip = (cmd) => (ev) => send(`${cmd}:${e.key},${ev.target.checked ? 1 : 0}`);
  const can = el('details', { open: open.has(e.key) }, keyed(el('summary', { textContent: 'What it can do' }), 'can ' + e.key), el('ul', {}, ...abilities(e).map((t) => el('li', { textContent: t }))));
  can.ontoggle = () => (can.open ? open.add(e.key) : open.delete(e.key));
  const actions = el('div', { className: 'do' });
  if (e.update) actions.append(keyed(button(now.busy === e.key ? 'Getting it…' : `Update to ${e.update}`, () => send('ext-get:' + e.key), { disabled: !!now.busy, title: 'It wants to do more than before, so Nook asks first' }), 'update ' + e.key));
  if (e.checked) actions.append(keyed(button(now.busy === e.key ? 'Checking…' : 'Check for a new version', () => send('ext-get:' + e.key), { disabled: !!now.busy }), 'check ' + e.key));
  if (e.options && e.on) actions.append(keyed(button('Options', () => send('ext-options:' + e.key)), 'options ' + e.key));
  actions.append(keyed(button('Remove', () => remove(e)), 'remove ' + e.key));
  if (e.popup && e.on) {
    actions.append(el('label', {}, keyed(el('input', { type: 'checkbox', checked: e.shown, onchange: flip('ext-shown') }), 'shown ' + e.key), 'Show in the toolbar'));
  }
  return el('section', { className: 'card ext' + (e.on ? '' : ' off') }, picture(e),
    el('div', { className: 'what' }, el('div', { className: 'name' }, el('strong', { textContent: e.name }), el('span', { textContent: e.version })), el('p', { textContent: e.about }), ...(e.checked ? [el('p', { className: 'from', textContent: age(e) })] : []), can, actions),
    keyed(el('input', { type: 'checkbox', className: 'switch', role: 'switch', checked: e.on, ariaLabel: e.name, onchange: flip('ext-on') }), 'on ' + e.key));
}

// One dialog for both questions; `done` gets the answer.
let done = null;
function show(title, sub, lines, yes, answer) {
  $('ask-title').textContent = title;
  $('ask-sub').textContent = sub;
  $('ask-list').replaceChildren(...lines.map((t) => el('li', { textContent: t })));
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
  show(old ? `Replace ${old.name} ${old.version} with ${p.version}?` : `Add ${p.name} ${p.version}?`, 'It will be able to:', abilities(p), old ? 'Replace' : 'Add', (yes) => send(yes ? 'ext-add' : 'ext-cancel'));
}
function remove(e) {
  show(`Remove ${e.name}?`, 'What it saved, such as its settings, goes too.', [], 'Remove', (yes) => { if (yes) send('ext-remove:' + e.key); });
}
$('file').onclick = () => send('ext-file');
$('browse').onclick = () => send('ext-browse');
send('ext-list');

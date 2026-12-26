// { origin: icon } from sites.json. The logins come from Nook after the page asks (pw-list): __nookPasswords.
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
const EYE = '<svg viewBox="0 0 24 24"><path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z"/><circle cx="12" cy="12" r="3"/></svg>';
const NOEYE = '<svg viewBox="0 0 24 24"><path d="M10.6 5.1A10 10 0 0 1 12 5c6.5 0 10 7 10 7a17 17 0 0 1-2.6 3.5M6.6 6.6A17 17 0 0 0 2 12s3.5 7 10 7a9.7 9.7 0 0 0 5.4-1.6M3 3l18 18M9.9 9.9a3 3 0 0 0 4.2 4.2"/></svg>';
const COPY = '<svg viewBox="0 0 24 24"><rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V5a2 2 0 0 1 2-2h8"/></svg>';
const PEN = '<svg viewBox="0 0 24 24"><path d="M4 20h4L19 9l-4-4L4 16z"/><path d="m13.5 6.5 4 4"/></svg>';
const CLOSE = '<svg viewBox="0 0 16 16"><path d="m4.5 4.5 7 7m0-7-7 7"/></svg>';
const host = (u) => { try { return new URL(u).host.replace(/^www\./, ''); } catch { return u; } };
const DOTS = '••••••••••';
const say = (text) => { $('status').textContent = ''; requestAnimationFrame(() => { $('status').textContent = text; }); };
function note(text, warn) { $('note').hidden = !text; $('note').textContent = text || ''; $('note').classList.toggle('warn', !!warn); }

let data = { status: 'loading', logins: [], never: [] };
const revealed = new Set(); // origin + '\n' + username of the rows showing their password
const key = (l) => l.origin + '\n' + l.username;

function iconFor(origin) {
  const icon = ICONS[origin];
  return icon ? el('img', { className: 'fav', src: icon, alt: '', onerror() { this.replaceWith(svg(GLOBE)); } }) : svg(GLOBE);
}
function tool(icon, label, onclick) {
  const b = el('button', { type: 'button', className: 'icon', title: label, ariaLabel: label, onclick });
  b.append(svg(icon));
  return b;
}
// In the click itself: the page isn't a secure context, so there's no navigator.clipboard.
function copy(text) {
  const area = el('textarea', { value: text, style: 'position:fixed;opacity:0' });
  document.body.append(area);
  area.select();
  document.execCommand('copy');
  area.remove();
}

// Sites, usernames and passwords come from web pages and CSV files: text and attributes only, never HTML.
function show() {
  const ready = data.status === 'ready';
  if (data.status === 'loading') note('Opening your saved passwords…');
  else if (!ready) note('Nook can’t save or fill passwords: ' + data.status + '.', true);
  else if (!$('note').dataset.keep) note('');
  const words = $('q').value.toLowerCase().split(/\s+/).filter(Boolean);
  const logins = data.logins.filter((l) => words.every((w) => (l.origin + ' ' + l.username).toLowerCase().includes(w)))
    .sort((a, b) => host(a.origin).localeCompare(host(b.origin)) || a.username.localeCompare(b.username));
  $('list').replaceChildren(...logins.map((l) => {
    const site = host(l.origin), open = revealed.has(key(l)), who = (l.username || 'no username') + ' on ' + site;
    const pw = el('span', { className: 'pw' + (open ? '' : ' hidden'), textContent: open ? l.password : DOTS, title: open ? l.password : '' });
    const eye = tool(open ? NOEYE : EYE, (open ? 'Hide' : 'Show') + ' password for ' + who, () => {
      open ? revealed.delete(key(l)) : revealed.add(key(l));
      show();
      document.querySelector(`[data-eye="${CSS.escape(key(l))}"]`)?.focus();
    });
    eye.dataset.eye = key(l);
    const copier = tool(COPY, 'Copy password for ' + who, () => { copy(l.password); say('Password copied'); });
    const edit = tool(PEN, 'Edit password for ' + who, () => openEdit(l));
    return el('div', { className: 'entry' }, iconFor(l.origin), el('a', { href: l.origin, title: l.origin, textContent: site, target: '_blank' }),
      el('span', { className: 'user', textContent: l.username || '—', title: l.username }), pw, el('div', { className: 'tools' }, eye, copier, edit));
  }));
  const nevers = data.never.filter((o) => words.every((w) => o.toLowerCase().includes(w)));
  $('nevers').replaceChildren(...nevers.map((o) => el('div', { className: 'entry' }, iconFor(o), el('a', { href: o, textContent: host(o), target: '_blank' }),
    tool(CLOSE, 'Allow saving passwords on ' + host(o), () => { send('pw-unnever:' + o); say('Nook will offer to save passwords on ' + host(o)); }))));
  $('saved').hidden = !logins.length;
  $('never').hidden = !nevers.length;
  $('n-saved').textContent = data.logins.length || '';
  $('n-never').textContent = data.never.length || '';
  $('import').ariaDisabled = String(!ready);
  $('export').ariaDisabled = String(!ready || !data.logins.length);
  $('empty').hidden = !ready || logins.length > 0 || nevers.length > 0;
  $('empty').textContent = data.logins.length || data.never.length ? 'No passwords match that.'
    : 'Passwords you save show up here. Nook offers to save one when you sign in to a site. You can also import a CSV file exported from Brave, Chrome, Edge or Firefox.';
}

// The edit dialog: username and password; Delete is here too, a step away from a slip.
let editing = null;
function eye(open) {
  $('edit-pw').type = open ? 'text' : 'password';
  $('edit-eye').replaceChildren(svg(open ? NOEYE : EYE));
  $('edit-eye').title = $('edit-eye').ariaLabel = open ? 'Hide password' : 'Show password';
}
function openEdit(l) {
  editing = l;
  $('edit-site').textContent = l.origin;
  $('edit-user').value = l.username;
  $('edit-pw').value = l.password;
  eye(false);
  $('edit').showModal();
}
$('edit-eye').onclick = () => eye($('edit-pw').type === 'password');
$('edit').addEventListener('close', () => {
  if ($('edit').returnValue === 'save' && editing && $('edit-pw').value) {
    send('pw-edit:' + JSON.stringify({ origin: editing.origin, username: editing.username, new_username: $('edit-user').value, password: $('edit-pw').value }));
    say('Password saved');
  }
  $('edit-pw').value = '';
  editing = null;
});
$('delete').onclick = () => {
  send('pw-delete:' + JSON.stringify({ origin: editing.origin, username: editing.username }));
  say('Password deleted for ' + host(editing.origin));
  $('edit').close('deleted');
  $('q').focus();
};

$('import').onclick = (e) => { e.preventDefault(); $('file').click(); };
$('file').onchange = () => {
  const f = $('file').files[0];
  $('file').value = '';
  if (!f) return;
  if (f.size > 5e6) return note('That file is too big for a passwords list.', true);
  f.text().then((t) => send('pw-import:' + t));
};
window.__nookImportedPasswords = (n) => {
  $('note').dataset.keep = '1';
  note(n ? `Imported ${n} password${n === 1 ? '' : 's'}.` : 'Nothing new to import. Is it a CSV file with url, username and password columns?', !n);
};
$('export').onclick = (e) => { e.preventDefault(); $('out').showModal(); };
$('out').addEventListener('close', () => { if ($('out').returnValue === 'export') send('pw-export'); });
window.__nookExported = (r) => {
  $('note').dataset.keep = '1';
  note(r.path ? 'Exported to ' + r.path + '. Delete the file once you’ve used it.' : 'Couldn’t export: ' + r.error, !r.path);
};

window.__nookPasswords = (d) => {
  data = d;
  show();
};
$('q').addEventListener('input', show);
show();
send('pw-list');

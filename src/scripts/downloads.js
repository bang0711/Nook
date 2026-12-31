// Filled in by pages.rs, and replaced whenever a download changes (window.__nookDownloads):
// [{ id, name, url, done: null | true | false, cancelled, time }] newest first (time in seconds). Running ones also have
// { detail, part: 0 to 1 or null, cancel }, which change as they go (window.__nookProgress).
let DOWNLOADS = /*DOWNLOADS*/[];
const send = (m) => window.ipc.postMessage(m);
const $ = (id) => document.getElementById(id);
function el(tag, props, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}
const icon = (html) => Object.assign(document.createElement('span'), { innerHTML: html }).firstChild;
const dayName = (d) => {
  const today = new Date(); today.setHours(0, 0, 0, 0);
  const days = Math.round((today - new Date(d).setHours(0, 0, 0, 0)) / 864e5);
  return days === 0 ? 'Today' : days === 1 ? 'Yesterday' : d.toLocaleDateString(undefined, { weekday: 'long', month: 'long', day: 'numeric', year: 'numeric' });
};
const FILE = '<svg viewBox="0 0 24 24"><path d="M6 3h8l4 4v14H6z"/><path d="M14 3v4h4"/></svg>';
const X = '<svg viewBox="0 0 16 16"><path d="m4.5 4.5 7 7m0-7-7 7"/></svg>';

// Names and addresses come from websites: text and attributes only, never HTML.
function show() {
  const words = $('q').value.toLowerCase().split(/\s+/).filter(Boolean);
  const shown = DOWNLOADS.filter((d) => words.every((w) => (d.name + ' ' + d.url).toLowerCase().includes(w)));
  const nodes = [];
  let day = '';
  for (const d of shown) {
    const when = new Date(d.time * 1000);
    if (dayName(when) !== day) {
      day = dayName(when);
      nodes.push(el('h2', { textContent: day }));
    }
    const name = d.done
      ? el('button', { className: 'name', type: 'button', textContent: d.name, title: 'Open ' + d.name, onclick: () => send('open-download:' + d.id) })
      : el('span', { className: 'name', textContent: d.name, title: d.name });
    const file = el('div', { className: 'file' }, name,
      el('a', { className: 'src', href: d.url, title: d.url, textContent: d.url }));
    if (d.done === null) {
      file.append(el('div', { className: 'bar', role: 'progressbar', ariaLabel: 'Downloading ' + d.name }), el('span', { className: 'state' }));
      if (d.cancel) file.append(el('button', { className: 'text', type: 'button', textContent: 'Cancel', ariaLabel: 'Cancel ' + d.name, onclick: () => send('cancel-download:' + d.id) }));
      file.dataset.id = d.id;
      progress(file, d);
    }
    if (d.done === false) file.append(el('span', { className: 'state', textContent: d.cancelled ? 'Cancelled' : 'Failed' }));
    if (d.done === false && /^https?:\/\//.test(d.url)) file.append(el('button', { className: 'text', type: 'button', textContent: 'Retry', onclick: () => send('retry:' + d.id) }));
    if (d.done) file.append(el('button', { className: 'text', type: 'button', textContent: 'Show in folder', onclick: () => send('reveal:' + d.id) }));
    const card = el('section', { className: 'card' + (d.done === false ? ' failed' : '') }, el('span', { className: 'kind', ariaHidden: 'true' }, icon(FILE)), file);
    if (d.done !== null) {
      const remove = el('button', { className: 'icon', type: 'button', title: 'Remove from list', ariaLabel: 'Remove ' + d.name + ' from the list' }, icon(X));
      remove.onclick = () => send('forget-download:' + d.id);
      card.append(remove);
    }
    nodes.push(card);
  }
  $('list').replaceChildren(...nodes);
  $('empty').hidden = shown.length > 0;
  $('empty').textContent = DOWNLOADS.length ? 'No downloads match that.' : 'Files you download will show up here.';
  $('clear').hidden = !DOWNLOADS.some((d) => d.done !== null);
}
function progress(file, d) {
  const bar = file.querySelector('.bar'), known = typeof d.part === 'number';
  bar.classList.toggle('known', known);
  bar.style.setProperty('--part', known ? d.part : 0);
  bar.ariaValueNow = known ? String(Math.round(d.part * 100)) : null;
  file.querySelector('.state').textContent = (known ? Math.floor(d.part * 100) + '% · ' : '') + (d.detail || '');
}
window.__nookProgress = (list) => {
  DOWNLOADS = list;
  for (const file of document.querySelectorAll('.file[data-id]')) {
    const d = list.find((d) => String(d.id) === file.dataset.id);
    if (d?.done === null) progress(file, d);
  }
};
window.__nookDownloads = (list) => { DOWNLOADS = list; show(); };
$('clear').onclick = () => send('clear-downloads');
$('folder').onclick = () => send('open-downloads');
$('q').addEventListener('input', show);
show();

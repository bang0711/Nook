// Filled in by pages.rs: { sources: [{ id, name, logo }] (browsers found here), engines: [{ id, name, logo }], search }.
const STATE = /*STATE*/{};
const send = (m) => window.ipc.postMessage(m);
const $ = (id) => document.getElementById(id);
function el(tag, props, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}
const STEPS = ['hello', 'import', 'search', 'done'];
const BROWSER = '<svg class="glyph" viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c-3 3-3 15 0 18M12 3c3 3 3 15 0 18"/></svg>';
$('hello').querySelector('.logo').src = document.querySelector('link[rel="icon"]').href;
if (/Mac/.test(navigator.platform)) for (const k of document.querySelectorAll('kbd')) k.textContent = k.textContent.replace('Ctrl+', '⌘').replace('Shift+', '⇧');

function go(step) {
  for (const id of STEPS) $(id).hidden = id !== step;
  document.querySelectorAll('.dots i').forEach((dot, i) => dot.classList.toggle('on', STEPS[i] === step));
  ($(step).querySelector('button.primary') || $(step).querySelector('button')).focus();
  history.replaceState(null, '', '#' + step);
}
for (const button of document.querySelectorAll('[data-go]')) button.addEventListener('click', () => go(button.dataset.go));

const radios = (box, name, items, checked, onPick) => {
  for (const item of items) {
    const input = el('input', { type: 'radio', name, value: item.id, checked: item.id === checked });
    input.addEventListener('change', () => onPick(item.id));
    const logo = item.logo ? el('img', { src: item.logo, alt: '' }) : Object.assign(document.createElement('span'), { innerHTML: BROWSER }).firstChild;
    box.append(el('label', { className: 'choice' }, logo, el('span', { textContent: item.name }), input));
  }
};

// Import: the browsers found on this computer, the first picked.
radios($('sources'), 'source', STATE.sources || [], STATE.sources?.[0]?.id, () => { $('import-status').textContent = ''; });
if (!STATE.sources?.length) {
  $('import-intro').textContent = 'Nook didn’t find another browser on this computer, so there’s nothing to bring over.';
  for (const id of ['sources', 'what', 'import-go']) $(id).hidden = true;
  document.querySelector('#import .note').hidden = true;
  $('import-skip').className = 'primary';
  $('import-skip').textContent = 'Next';
}
const status = (text, kind) => { $('import-status').textContent = text; $('import-status').className = 'status ' + (kind || ''); };
$('import-go').addEventListener('click', () => {
  const source = document.querySelector('input[name=source]:checked');
  const what = ($('want-history').checked ? 'h' : '') + ($('want-bookmarks').checked ? 'b' : '');
  if (!source || !what) return status('Pick a browser and what to bring over.', 'bad');
  $('import-go').disabled = true;
  status('Importing…');
  send('import:' + source.value + ',' + what);
});
// Nook's answer: { history, bookmarks } counts, or { error }.
const plural = (n, one, many) => n.toLocaleString() + ' ' + (n === 1 ? one : many);
window.__nookImported = (r) => {
  $('import-go').disabled = false;
  if (r.error) return status(r.error, 'bad');
  const name = document.querySelector('input[name=source]:checked')?.closest('label').textContent || 'your browser';
  const parts = [r.history ? plural(r.history, 'page', 'pages') + ' of history' : '', r.bookmarks ? plural(r.bookmarks, 'bookmark', 'bookmarks') : ''].filter(Boolean);
  status(parts.length ? 'Brought over ' + parts.join(' and ') + ' from ' + name + '.' : 'Everything from ' + name + ' was already here.', 'good');
  // Done here: Next leads on, and Import stays for another browser.
  $('import-skip').className = 'primary';
  $('import-skip').textContent = 'Next';
  $('import-go').className = '';
  $('import-skip').focus();
};

radios($('engines'), 'engine', STATE.engines || [], STATE.search, (id) => send('set:search=' + id));

$('start').addEventListener('click', () => { location.href = location.href.replace(/welcome\/?.*$/, 'newtab/'); });
go(STEPS.includes(location.hash.slice(1)) ? location.hash.slice(1) : 'hello');

// Filled in by pages.rs: [{ url, icon, visits }], most visited first.
const SITES = /*SITES*/[];
const send = (m) => window.ipc.postMessage(m);

const host = (u) => { try { return new URL(u).hostname.replace(/^www\./, ''); } catch { return ''; } };
function el(tag, props, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}
// Site data comes from web pages: it only goes into text and attributes, never HTML.
function tile(site) {
  const name = host(site.url);
  const badge = () => el('span', { className: 'badge', ariaHidden: 'true', textContent: name[0] || '?' });
  const icon = site.icon ? el('img', { src: site.icon, alt: '' }) : badge();
  if (site.icon) icon.onerror = () => icon.replaceWith(badge());
  const link = el('a', { className: 'tile', href: site.url, title: site.url },
    el('span', { className: 'chip' }, icon), el('span', { className: 'name', textContent: name }));
  const forget = el('button', { className: 'forget', type: 'button', title: 'Remove', ariaLabel: 'Remove ' + name + ' from the start page' });
  forget.innerHTML = '<svg viewBox="0 0 16 16"><path d="m4.5 4.5 7 7m0-7-7 7"/></svg>';
  const item = el('div', { className: 'site' }, link, forget);
  forget.onclick = () => {
    send('forget:' + site.url);
    item.classList.add('gone');
    // After the shrink (.18s) and gap close (.08s delay + .24s); immediate when motion is reduced.
    setTimeout(() => { item.remove(); showEmpty(); }, matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 340);
  };
  return item;
}
// The logo is the page's own icon (one copy, in the <link> above).
document.querySelector('#brand img').src = document.querySelector('link[rel="icon"]').href;
const sites = document.getElementById('sites');
const showEmpty = () => { document.getElementById('empty').hidden = sites.children.length > 0; };
if (window.__nookPrivate) { // set by Nook in private windows
  document.getElementById('private').hidden = false;
  document.body.classList.add('private');
  document.title = 'New private tab';
} else {
  const tiles = SITES.filter((s) => /^https?:\/\//.test(s.url)).map(tile);
  tiles.forEach((t, i) => t.style.setProperty('--i', i));
  document.body.style.setProperty('--n', tiles.length);
  sites.append(...tiles);
  showEmpty();
}

document.getElementById('search').addEventListener('submit', (e) => {
  e.preventDefault();
  const q = document.getElementById('q').value.trim();
  if (q) send('go:' + q);
});

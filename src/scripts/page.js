// What Nook's own pages share; each has this before its own script (pages.rs puts it in, as it does base.css and pick.js).
// NOOK, from pages.rs, tells Nook a message is from its own page.
const send = (m) => window.ipc.postMessage(NOOK + m);
const $ = (id) => document.getElementById(id);
function el(tag, props, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}
// A piece of SVG text, as an element.
const svg = (html) => Object.assign(document.createElement('span'), { innerHTML: html }).firstChild;
const GLOBE = '<svg class="fav" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6.5"/><path d="M1.5 8h13M8 1.5c-2 2-2 11 0 13M8 1.5c2 2 2 11 0 13"/></svg>';
const DOTS = '<svg viewBox="0 0 16 16"><circle cx="8" cy="3.5" r=".8"/><circle cx="8" cy="8" r=".8"/><circle cx="8" cy="12.5" r=".8"/></svg>';
const host = (u) => { try { return new URL(u).hostname.replace(/^www\./, ''); } catch { return ''; } };
const origin = (u) => { try { return new URL(u).origin + '/'; } catch { return ''; } };
// A site's icon in a list, or a globe.
const siteIcon = (src) => (src ? el('img', { className: 'fav', src, alt: '', draggable: false, onerror() { this.replaceWith(svg(GLOBE)); } }) : svg(GLOBE));

(() => {
  if (window.top !== window) return;
  const host = document.createElement('nook-corners');
  host.style.cssText = 'all:initial!important;display:block!important;position:fixed!important;inset:0!important;z-index:2147483647!important;pointer-events:none!important';
  const corner = (at, pos) => `radial-gradient(circle at ${at}, transparent 11.5px, #000 12px) ${pos} / 12px 12px no-repeat`;
  const mask = [corner('100% 100%', 'top left'), corner('0 100%', 'top right'), corner('100% 0', 'bottom left'), corner('0 0', 'bottom right')].join(',');
  const root = host.attachShadow({ mode: 'closed' });
  // Made without innerHTML and <style>, which sites can forbid (YouTube does: Trusted Types).
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(`
    :host { --left: 240px; --top: 76px; --right: 8px;
      --bg: linear-gradient(160deg, #ece7f6, #f4ece6);
      --shadow: 0 1px 2px rgb(40 20 60 / .08), 0 4px 16px rgb(40 20 60 / .10); }
    @media (prefers-color-scheme: dark) { :host {
      --bg: linear-gradient(160deg, #221d2b, #2b2027);
      --shadow: 0 1px 2px rgb(0 0 0 / .3), 0 6px 20px rgb(0 0 0 / .35); } }
    :host(.private) { --bg: linear-gradient(160deg, #2a2140, #33223a); }
    .bg { position: absolute; inset: 0;
      background: var(--bg) calc(-1 * var(--left)) calc(-1 * var(--top)) / calc(var(--left) + 100vw + var(--right)) calc(var(--top) + 100vh + 8px) no-repeat; }
    .corners { -webkit-mask: ${mask}; mask: ${mask}; }
    .corners i { position: absolute; width: 12px; height: 12px; }
    .veil { opacity: 0; transition: opacity 0s ease; }
    :host(.full) .corners { display: none; }
    .hint { position: absolute; top: 28px; left: 50%; padding: 10px 18px; border-radius: 12px; color: #fff; font: 14px system-ui, sans-serif; white-space: nowrap;
      background: rgb(30 26 36 / .72); -webkit-backdrop-filter: blur(18px) saturate(1.6); backdrop-filter: blur(18px) saturate(1.6); box-shadow: 0 0 0 1px rgb(255 255 255 / .14), 0 10px 30px rgb(0 0 0 / .35); }
    .card { position: absolute; inset: 0; border-radius: 12px; box-shadow: var(--shadow); }
  `);
  root.adoptedStyleSheets = [sheet];
  const div = (className) => Object.assign(document.createElement('div'), { className });
  const veil = div('bg veil'), corners = div('bg corners');
  const spots = ['left:0;top:0', 'right:0;top:0', 'left:0;bottom:0', 'right:0;bottom:0'].map((at) => {
    const spot = document.createElement('i');
    spot.style.cssText = at;
    return spot;
  });
  corners.append(...spots, div('card'));
  root.append(veil, corners);
  window.__nookVeil = (opacity, ms) => {
    veil.style.transitionDuration = ms + 'ms';
    veil.style.opacity = opacity;
  };
  // F11, in or out: the page comes back from the backdrop at its new size, and says for a moment how to leave.
  let hint = null;
  window.__nookFull = (text) => {
    hint?.remove();
    hint = null;
    if (!matchMedia('(prefers-reduced-motion: reduce)').matches) veil.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 320, easing: 'ease-out' });
    if (!text) return;
    const card = hint = div('hint');
    card.textContent = text;
    root.append(card);
    const off = { opacity: 0, transform: 'translate(-50%, -14px)' }, on = { opacity: 1, transform: 'translate(-50%, 0)' };
    card.animate([off, { ...on, offset: .08 }, { ...on, offset: .9 }, off], 3200).onfinish = () => card.remove();
  };
  window.__nookLayout = (left, top, right = 8, full = false) => {
    host.classList.toggle('full', full);
    host.style.setProperty('--left', left + 'px');
    host.style.setProperty('--right', right + 'px');
    host.style.setProperty('--top', top + 'px');
  };
  // The window's glass right behind each corner (toolbar.js's frame()), or null for its plain backdrop.
  window.__nookCorners = (colours) => spots.forEach((spot, i) => { spot.style.backgroundColor = colours[i] ? `rgb(${colours[i]})` : ''; });
  if (window.__nookPrivate) host.classList.add('private');
  const attach = () => document.documentElement && document.documentElement.appendChild(host);
  attach() || addEventListener('DOMContentLoaded', attach);
})();

// In an extension's pop-up (extensions.rs): tells Nook how big it wants to be, as Chrome measures it (no wider than what's
// in it), and when it's done.
(() => {
  const say = (m) => window.chrome.webview.postMessage(m);
  let last = '', waiting = 0;
  const measure = () => {
    waiting = 0;
    const html = document.documentElement, body = document.body;
    if (!body) return;
    const { width, height } = html.style;
    html.style.width = html.style.height = 'max-content';
    const r = html.getBoundingClientRect(), b = body.getBoundingClientRect();
    html.style.width = width;
    html.style.height = height;
    const size = 'size:' + [Math.ceil(Math.max(r.width, b.right)), Math.ceil(Math.max(r.height, b.bottom))];
    if (size !== last) say(last = size);
  };
  const soon = () => { waiting ||= setTimeout(measure, 16); };
  addEventListener('DOMContentLoaded', () => {
    if (!matchMedia('(prefers-reduced-motion: reduce)').matches) document.documentElement.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 140, easing: 'ease-out' });
    const seen = new ResizeObserver(soon);
    seen.observe(document.body);
    new MutationObserver(soon).observe(document.body, { childList: true, subtree: true });
    soon();
  });
  addEventListener('load', soon);
  window.close = () => say('done');
  // Still ours when it went to a frame in it.
  let asking = 0; // the engine's own question has the focus: closing would answer it with no
  addEventListener('blur', () => setTimeout(() => asking || document.hasFocus() || say('close')));
  const more = window.chrome.permissions, request = more?.request?.bind(more);
  if (request) try {
    Object.defineProperty(more, 'request', { configurable: true, value: (o, done) => {
      asking++;
      const answer = request(o).finally(() => { asking--; });
      if (!done) return answer;
      answer.then(done, () => done(false));
    } });
  } catch { /* stays as it was */ }
  addEventListener('keydown', (e) => { if (e.key === 'Escape' && !e.defaultPrevented) say('done'); });
})();

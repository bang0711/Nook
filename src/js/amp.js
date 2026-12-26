// "Auto-redirect AMP pages": an AMP copy of an article (marked <html amp> or <html ⚡>) goes to the publisher's
// own page, its rel=canonical link. Top frame only; skipped when that page just sent us here, so two pages
// pointing at each other can't loop.
(() => {
  if (window.top !== window) return;
  const go = () => {
    const html = document.documentElement;
    if (!html.hasAttribute('amp') && !html.hasAttribute('⚡')) return;
    const link = document.querySelector('link[rel="canonical"]');
    let url;
    try { url = new URL(link.href); } catch { return; }
    if (!/^https?:$/.test(url.protocol) || url.href === location.href || url.href === document.referrer) return;
    location.replace(url.href);
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', go, { once: true });
  else go();
})();

// Reports the page's favicon so the tab can show it (falls back to /favicon.ico like other browsers). Web apps
// often add their icon after the page has loaded, and some change it (unread counts): those are reported again
// as icon-change, at most every 3 seconds.
addEventListener('DOMContentLoaded', () => {
  if (window.top !== window || !/^(https?|nook):$/.test(location.protocol)) return;
  const find = () => document.querySelector('link[rel~="icon" i]')?.href;
  let sent = find() || location.origin + '/favicon.ico';
  window.ipc.postMessage('icon:' + sent);
  if (!document.head) return;
  let timer = 0, last = 0;
  new MutationObserver(() => {
    if (timer) return;
    timer = setTimeout(() => {
      timer = 0;
      const href = find();
      if (!href || href === sent) return;
      sent = href;
      last = Date.now();
      window.ipc.postMessage('icon-change:' + href);
    }, Math.max(1000, last + 3000 - Date.now()));
  }).observe(document.head, { childList: true, subtree: true, attributes: true, attributeFilter: ['href', 'rel'] });
});

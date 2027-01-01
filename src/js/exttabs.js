// In an extension's pop-up and in its worker (extensions.rs), before their own scripts. WebView2 takes every webview for a
// window of its own, so asked for the current tab it answers with the pop-up. This answers with the tab you're on: the
// pop-up has that from Nook (__nookTab), and the worker asks the pop-up. Without one it's the tab used last.
(() => {
  const chrome = globalThis.chrome, real = chrome?.tabs?.query?.bind(chrome.tabs);
  if (!real) return;
  const popup = globalThis.__nookTab, line = new BroadcastChannel('nook-tab');
  const itself = new URL(chrome.runtime.getManifest().action?.default_popup || 'manifest.json', location.origin).href; // a tab too, to the engine
  let heard, asking;
  line.onmessage = (e) => {
    if (e.data) heard?.(e.data);
    else if (popup) line.postMessage(popup);
  };
  const where = async () => popup || await (asking ??= new Promise((done) => {
    heard = done;
    line.postMessage(null);
    setTimeout(done, 150); // no pop-up is open
  }).finally(() => { asking = null; }));
  const query = async (o = {}) => {
    const { active, currentWindow, lastFocusedWindow, windowId, windowType, ...rest } = o;
    if (windowType && windowType !== 'normal') return []; // the engine has no kind for them: they're all normal
    const here = currentWindow || lastFocusedWindow || windowId === -2; // -2: WINDOW_ID_CURRENT
    if (!here && !active) return real(windowId > 0 ? { ...rest, windowId } : rest);
    const on = await where();
    const tabs = (await real(rest)).filter((t) => t.url?.split(/[?#]/)[0] !== itself).sort((a, b) => (b.lastAccessed || 0) - (a.lastAccessed || 0));
    if (!active) return tabs;
    // Nook's own pages are out of its sight: a tab it can't do anything with, as Chrome's own pages are there. And one
    // that may not see addresses gets tabs without: then it's the one used last too.
    const now = on && !/^(https?|file|chrome-extension):/.test(on.url)
      ? { id: -1, index: 0, windowId: -1, active: true, highlighted: true, pinned: false, incognito: false, status: 'complete', ...on }
      : tabs.find((t) => on && t.url === on.url) || tabs[0];
    return here ? [now].filter(Boolean) : [now, ...tabs.filter((t) => t !== now)].filter(Boolean);
  };
  // A click on its button, from extclick.js. Its own scripts may have this event already, so it's fired, not replaced.
  if (!globalThis.document) chrome.runtime.onConnect.addListener((from) => {
    if (from.name === 'nook-click') from.onMessage.addListener((tab) => { from.disconnect(); chrome.action.onClicked.dispatch(tab); });
  });
  const put = (on, name, value) => { try { Object.defineProperty(on, name, { configurable: true, value }); } catch { /* stays as it was */ } };
  const views = popup && chrome.extension?.getViews?.bind(chrome.extension);
  for (const api of new Set([chrome, globalThis.browser])) {
    if (api?.tabs) put(api.tabs, 'query', (o, done) => { const found = query(o); if (!done) return found; found.then(done); });
    // How some ask whether they're the pop-up, which they give its size then.
    if (views && api?.extension) put(api.extension, 'getViews', (o) => o?.type === 'popup' ? [window] : o?.type === 'tab' ? views(o).filter((v) => v !== window) : views(o));
  }
})();

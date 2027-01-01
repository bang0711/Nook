(() => {
  let keys = /*KEYS*/{}; // combo -> command (keys.rs)
  // From Nook, when you change them. Fixed, and with a word only Nook knows, so a page can't turn them off. (Not in the
  // function itself, whose text a page can read.)
  const word = /*TOKEN*/;
  Object.defineProperty(window, '__nookShortcuts', { value: (token, map) => { if (token === word) keys = map; } });
  addEventListener('keydown', (e) => {
    if (location.protocol === 'nook:' && window.__nookRecording) return; // Settings is asking for new ones
    const mod = e.ctrlKey || e.metaKey;
    // With Alt the letter can be another character (macOS): the key itself, then.
    const key = e.altKey && /^Key/.test(e.code) ? e.code.slice(3).toLowerCase() : e.key.toLowerCase();
    const cmd = keys[(mod ? 'ctrl+' : '') + (e.altKey ? 'alt+' : '') + (e.shiftKey ? 'shift+' : '') + key]
      ?? (mod && !e.altKey && !e.shiftKey && /^[1-9]$/.test(key) ? 'tab:' + key : null);
    if (!cmd) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    window.ipc.postMessage(cmd);
  }, true);

  // Ctrl+click or a middle click on a link: a tab behind this one, or with Shift in front. Last of all, as in peek.js, so a
  // site with a use for it of its own keeps it. With the word, so a page can't open tabs by itself, and by the engine's own
  // function, which a page can't have put its own in place of yet.
  // shortcut: not in frames, which can't reach Nook; there it's the engine's new tab, in front (Windows).
  const engine = window.chrome?.webview ?? window.webkit?.messageHandlers?.ipc, post = engine?.postMessage.bind(engine);
  const open = (e) => {
    if (!post || !e.isTrusted || e.defaultPrevented || e.altKey || !(e.button === 1 || (e.button === 0 && (e.ctrlKey || e.metaKey)))) return;
    const link = e.composedPath().find((n) => n.localName === 'a' && n.href);
    if (!link || !/^https?:/.test(link.href) || link.hasAttribute('download')) return;
    e.preventDefault();
    post(`link:${word},${e.shiftKey ? 'front' : 'behind'},${link.href}`);
  };
  addEventListener('click', open);
  addEventListener('auxclick', open);
})();

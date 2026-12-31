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
})();

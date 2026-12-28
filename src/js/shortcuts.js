addEventListener('keydown', (e) => {
  const mod = e.ctrlKey || e.metaKey, k = e.key.toLowerCase();
  let cmd = null;
  if (mod && e.altKey && e.code === 'KeyI') cmd = 'devtools';
  else if (mod && !e.altKey && e.shiftKey) cmd = { t: 'reopen', a: 'tabsearch', n: 'private', i: 'devtools', o: 'bookmarks', b: 'marks-bar', tab: 'prev', '{': 'prev', '}': 'next', '+': 'zoom:in', '_': 'zoom:out' }[k];
  else if (mod && !e.altKey) cmd = { t: 'new', w: 'close', l: 'focus', n: 'window', r: 'reload', f: 'find', h: 'history', j: 'downloads', ',': 'settings',
    s: 'save', p: 'print', u: 'source', d: 'bookmark',
    '=': 'zoom:in', '+': 'zoom:in', '-': 'zoom:out', '0': 'zoom:reset', tab: 'next' }[k] ?? (/^[1-9]$/.test(k) ? 'tab:' + k : null);
  else if (e.altKey && !mod && !e.shiftKey) cmd = { arrowleft: 'back', arrowright: 'forward' }[k];
  else if (!mod && !e.altKey) cmd = { f5: 'reload', f9: 'reader', f12: 'devtools' }[k];
  if (!cmd) return;
  e.preventDefault();
  e.stopImmediatePropagation();
  window.ipc.postMessage(cmd);
}, true);

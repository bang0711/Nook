(() => {
  if (window.top !== window) return;
  // Nook's menu takes the keyboard, which the page would hear as you leaving it (Facebook pauses its videos then); a
  // browser's own menu doesn't. So while this page's menu is up (`held`: its number) it isn't told. These listen first,
  // as this runs before the page's scripts.
  let menus = 0, held = 0, missed = false;
  const hush = (e) => {
    if (!held) return;
    e.stopImmediatePropagation();
    if (e.target !== window) return;
    missed = e.type === 'blur';
    if (!missed) { const n = held; setTimeout(() => { if (held === n) held = 0; }); } // back; its field's own events follow
  };
  for (const type of ['blur', 'focusout', 'focus', 'focusin']) addEventListener(type, hush, true);
  // From Nook: menu n has closed. Once it's clear the focus went elsewhere, the page hears after all.
  window.__nookMenuClosed = (n) => setTimeout(() => {
    if (held !== n) return;
    held = 0;
    if (missed && !document.hasFocus()) dispatchEvent(new FocusEvent('blur'));
  }, 150);
  addEventListener('contextmenu', (e) => {
    const t = e.composedPath().find((n) => n.nodeType === 1);
    if (e.defaultPrevented || e.shiftKey || !t || t.isContentEditable || t.closest('input, textarea, select')) return;
    e.preventDefault();
    const video = document.elementsFromPoint(e.clientX, e.clientY).find((v) => v.localName === 'video' && v.videoWidth);
    window.__nookVideo = video || null; // for pip.js
    const n = held = ++menus;
    missed = false;
    setTimeout(() => { if (held === n && !missed) held = 0; }, 1000); // no menu came
    window.ipc.postMessage('ctx:' + JSON.stringify({
      n, x: e.clientX, y: e.clientY,
      link: t.closest('a[href]')?.href || '', image: t.closest('img')?.currentSrc || '',
      video: !!video, text: String(getSelection()).trim().slice(0, 2000),
      // The Navigation API, where the engine has it (WebView2); elsewhere Back and Forward stay enabled.
      back: window.navigation?.canGoBack ?? true, forward: window.navigation?.canGoForward ?? true,
    }));
  });
})();

(() => {
  if (window.top !== window) return;
  addEventListener('contextmenu', (e) => {
    const t = e.composedPath().find((n) => n.nodeType === 1);
    if (e.defaultPrevented || e.shiftKey || !t || t.isContentEditable || t.closest('input, textarea, select')) return;
    e.preventDefault();
    window.ipc.postMessage('ctx:' + JSON.stringify({
      x: e.clientX, y: e.clientY,
      link: t.closest('a[href]')?.href || '', image: t.closest('img')?.currentSrc || '',
      text: String(getSelection()).trim().slice(0, 2000),
      // The Navigation API, where the engine has it (WebView2); elsewhere Back and Forward stay enabled.
      back: window.navigation?.canGoBack ?? true, forward: window.navigation?.canGoForward ?? true,
    }));
  });
})();

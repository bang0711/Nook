// The Chrome Web Store's own buttons (Windows). The engine answers them with Edge's windows ("Allow extensions from other
// stores"), which can't be styled, and adds or removes behind Nook's back. So they do what "Add to Nook" in the address
// bar does: Nook's own question, in Settings › Extensions.
(() => {
  if (location.origin !== 'https://chromewebstore.google.com' || window.top !== window) return;
  // Only when you click. Not userActivation: Nook's own scripts count as one to the engine, for 5 seconds.
  let clicked = -Infinity;
  addEventListener('click', (e) => { if (e.isTrusted) clicked = e.timeStamp; }, true);
  // The store hears "cancelled", so its button is ready for next time.
  const ours = (...args) => {
    if (performance.now() - clicked < 5000) window.ipc.postMessage('ext-store');
    const done = args.at(-1);
    if (typeof done !== 'function') return Promise.resolve('user_cancelled');
    setTimeout(done, 0, 'user_cancelled');
  };
  const { webstorePrivate: store, management } = window.chrome || {};
  if (store) store.beginInstallWithManifest3 = ours;
  if (management) management.uninstall = ours;
})();

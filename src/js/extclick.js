// The button of an extension without a pop-up (extensions.rs): this page of it, which you never see, tells its worker that you
// clicked and on what tab, as the engine would. Starting a line to the worker also wakes it. exttabs.js has its end.
(async () => {
  const done = () => window.chrome.webview.postMessage('done');
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  if (!tab) return done();
  const line = chrome.runtime.connect({ name: 'nook-click' });
  line.onDisconnect.addListener(done);
  line.postMessage(tab);
})();

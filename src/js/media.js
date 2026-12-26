(() => {
  if (window.top !== window) return;
  let last = null;
  const report = () => {
    const playing = [...document.querySelectorAll('video, audio')].some((m) => !m.paused && !m.muted);
    if (playing !== last) window.ipc.postMessage('media:' + (playing ? 1 : 0));
    last = playing;
  };
  for (const type of ['playing', 'pause', 'ended', 'volumechange', 'emptied']) addEventListener(type, report, true);
  report();
})();

// Ad blocking on YouTube; Nook adds this to new tabs while blocking is on. YouTube's video ads come inside the
// video's own data, from its own servers, so blocking domains can't stop them. Like uBlock Origin, take the ad
// schedule out of that data before the player reads it.
(() => {
  if (!/(^|\.)(youtube\.com|youtube-nocookie\.com)$/.test(location.hostname)) return;
  const ADS = ['adPlacements', 'adSlots', 'playerAds', 'adBreakHeartbeatParams'];
  const prune = (o) => {
    if (Array.isArray(o)) o.forEach(prune);
    else if (o && typeof o === 'object') {
      for (const key of ADS) delete o[key];
      delete o.auxiliaryUi?.messageRenderers?.bkaEnforcementMessageViewModel; // the "ad blockers aren't allowed" warning
      if (o.playerResponse) prune(o.playerResponse);
    }
    return o;
  };
  // Proxies, so the functions still look native to the page.
  const after = (owner, name, then) => {
    owner[name] = new Proxy(owner[name], { apply: (f, self, args) => then(Reflect.apply(f, self, args)) });
  };
  after(JSON, 'parse', prune); // the data YouTube fetches as you move between videos
  after(Response.prototype, 'json', (p) => p.then(prune));
  // The first video's data, written into the page as `var ytInitialPlayerResponse = {…}`.
  let initial;
  Object.defineProperty(window, 'ytInitialPlayerResponse', { configurable: true, get: () => initial, set: (v) => { initial = prune(v); } });
  // If an ad plays anyway (YouTube changed its data), jump to its end and press Skip.
  setInterval(() => {
    const player = document.querySelector('.html5-video-player.ad-showing');
    if (!player) return;
    const video = player.querySelector('video');
    if (video && Number.isFinite(video.duration)) video.currentTime = video.duration;
    player.querySelector('.ytp-skip-ad-button, .ytp-ad-skip-button, .ytp-ad-skip-button-modern')?.click();
  }, 300);
})();

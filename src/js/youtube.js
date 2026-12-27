// Ad blocking on YouTube; Nook adds this to new tabs while blocking is on. YouTube's video ads come from its own
// servers with the video, so blocking domains can't stop them, and it refuses to play ("Something went wrong",
// 282054944) for a page that takes them out of its answers. So the answers are left alone: the player asks for each
// video the way YouTube's own places without ads do (a channel page's trailer, say).
(() => {
  if (!/(^|\.)(youtube\.com|youtube-nocookie\.com)$/.test(location.hostname)) return;
  // Ways to ask, known from uBlock Origin's filters: when YouTube refuses one, or sends ads anyway, the next.
  const WAYS = [{ params: 'eAFgAQ' }, { clientScreen: 'CHANNEL' }, { params: 'oAEBogYBLg' }];
  let way = 0;
  const bytes = (s) => atob(decodeURIComponent(s).replace(/-/g, '+').replace(/_/g, '/'));
  const adFree = (ask, context) => {
    const { params, clientScreen } = WAYS[way];
    const about = ask.playbackContext?.contentPlaybackContext;
    // Not Shorts, which won't play when asked for like this, nor the previews under the pointer, which have no ads.
    if (!about || about.currentUrl?.startsWith('/shorts/') || ask.params?.startsWith('YAHI') || !/^(M?WEB|WEB_EMBEDDED_PLAYER|WEB_REMIX)$/.test(context?.client?.clientName)) return ask;
    if (clientScreen) return { ...ask, context: { ...context, client: { ...context.client, clientScreen } } };
    // Settings in protobuf: put after each other, they add up.
    return { ...ask, params: ask.params ? btoa(bytes(ask.params) + bytes(params)).replace(/\+/g, '-').replace(/\//g, '_').replace(/=/g, '%3D') : params };
  };
  // A proxy, so the function still looks native to the page.
  JSON.stringify = new Proxy(JSON.stringify, {
    apply(f, self, args) {
      const [ask, ...rest] = args;
      try {
        if (ask?.playbackContext) args = [adFree(ask, ask.context), ...rest];
        else if (ask?.playerRequest) args = [{ ...ask, playerRequest: adFree(ask.playerRequest, ask.playerRequest.context || ask.context) }, ...rest]; // with the page around it
      } catch {} // YouTube changed something: asked as it was
      return Reflect.apply(f, self, args);
    },
  });
  let video = '', tries = 0, unmute = false;
  let muted = false; // by you: YouTube remembers it between visits
  try { muted = JSON.parse(JSON.parse(localStorage['yt-player-volume']).data).muted; } catch {}
  setInterval(() => {
    // The first video's answer comes written into the page, asked for with ads: the same video again, without.
    const player = document.querySelector('#movie_player'), answer = player?.getPlayerResponse?.();
    if (answer && !location.pathname.startsWith('/shorts/')) {
      const status = answer.playabilityStatus, id = answer.videoDetails?.videoId || player.getVideoData?.().video_id;
      const refused = status?.status === 'UNPLAYABLE' && JSON.stringify(status).includes('answer/3037019'); // its page about ad blockers
      if (id !== video) { video = id; tries = 0; unmute = !muted; }
      if (id && (refused || answer.adPlacements?.length || answer.adSlots?.length) && tries < WAYS.length) {
        if (tries++) way = (way + 1) % WAYS.length;
        player.loadVideoById(id, player.getCurrentTime?.() || answer.playerConfig?.playbackStartConfig?.startSeconds || 0);
        return;
      }
      // Trailers start muted, so a video asked for like one does too.
      if (player.getPlayerState?.() === 1) {
        if (unmute && answer.playerConfig?.audioConfig?.muteOnStart && player.isMuted()) player.unMute();
        unmute = false;
        muted = player.isMuted();
      }
    }
    // If an ad plays anyway, jump to its end and press Skip.
    const ad = document.querySelector('.html5-video-player.ad-showing'), v = ad?.querySelector('video');
    if (v && Number.isFinite(v.duration)) v.currentTime = v.duration;
    ad?.querySelector('.ytp-skip-ad-button, .ytp-ad-skip-button, .ytp-ad-skip-button-modern')?.click();
  }, 100);
})();

// "Picture in picture": the video you right-clicked, else the biggest one playing (or just there), in a small window of
// its own; or back into the page.
// shortcut: videos in the page itself only, not in another site's frame inside it.
(() => {
  if (document.pictureInPictureElement) return document.exitPictureInPicture();
  const picked = window.__nookVideo?.isConnected && window.__nookVideo;
  window.__nookVideo = null;
  const size = (v) => { const r = v.getBoundingClientRect(); return r.width * r.height * (v.paused ? .001 : 1); };
  const video = picked || [...document.querySelectorAll('video')].filter((v) => v.readyState > 0 && v.videoWidth).sort((a, b) => size(b) - size(a))[0];
  if (!video) return;
  video.disablePictureInPicture = false; // some sites ask not to offer it
  return video.requestPictureInPicture();
})()

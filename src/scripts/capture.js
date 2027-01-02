// Screenshots, copying an image, and recording the screen: capture.rs runs one of shot(), copyImage() and record() here.
const two = (n) => String(n).padStart(2, '0');
const named = (what) => { const d = new Date(); return `${what} ${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}.${two(d.getMinutes())}.${two(d.getSeconds())}`; };
const base64 = (blob) => new Promise((done, fail) => {
  const reader = new FileReader();
  reader.onload = () => done(reader.result.slice(reader.result.lastIndexOf(',') + 1));
  reader.onerror = fail;
  reader.readAsDataURL(blob);
});
const unpack = (text) => Uint8Array.from(atob(text), (c) => c.charCodeAt(0));
// In base64. Not toBlob(): that waits until the browser has nothing else to do, which can take seconds.
const png = (canvas) => canvas.toDataURL('image/png').split(',')[1];
const toClipboard = (blob) => navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })]);
const copyPng = async (text) => toClipboard(new Blob([unpack(text)], { type: 'image/png' })); // none (it was too large): this fails

// The picture, and the part picked: x, y, w, h in the page's pixels on screen, or null for all of it.
const picture = $('picture'), part = $('part'), pictures = {};
let picked = null, whole = false;
async function shot(src, all) {
  pictures[all] = picture.src = src;
  await picture.decode().catch(() => {});
  whole = all;
  $('whole').ariaPressed = String(all);
  $('whole').disabled = false;
  $('stage').scrollTop = 0;
  pick(null);
  if ($('strip').hidden) {
    $('strip').hidden = false;
    requestAnimationFrame(() => requestAnimationFrame(() => send('shown')));
    setTimeout(() => send('shown'), 120); // no frames run while it's out of sight, on some computers
  }
}
function pick(r) {
  picked = r;
  part.hidden = !r;
  if (!r) return;
  Object.assign(part.style, { left: r.x + 'px', top: r.y + 'px', width: r.w + 'px', height: r.h + 'px' });
  const k = scale();
  part.firstChild.textContent = Math.round(r.w * k) + ' × ' + Math.round(r.h * k);
  part.classList.toggle('small', r.w < 110 || r.h < 40);
}
const scale = () => picture.naturalWidth / picture.getBoundingClientRect().width;
$('stage').onpointerdown = (e) => {
  if (e.button) return;
  const at = (e) => { const r = $('sheet').getBoundingClientRect(); return [Math.min(r.width, Math.max(0, e.clientX - r.left)), Math.min(r.height, Math.max(0, e.clientY - r.top))]; };
  const [x, y] = at(e);
  let last = e;
  const draw = () => {
    const [x2, y2] = at(last), r = { x: Math.min(x, x2), y: Math.min(y, y2), w: Math.abs(x2 - x), h: Math.abs(y2 - y) };
    document.body.classList.toggle('picking', r.w + r.h > 6);
    pick(r.w > 3 && r.h > 3 ? r : null); // a click takes it back
  };
  $('stage').setPointerCapture(e.pointerId);
  $('stage').onpointermove = (e) => { last = e; draw(); };
  $('stage').onscroll = draw; // the wheel, for a part longer than the window
  $('stage').onpointerup = $('stage').onpointercancel = () => {
    $('stage').onpointermove = $('stage').onscroll = $('stage').onpointerup = $('stage').onpointercancel = null;
    document.body.classList.remove('picking');
  };
};
function cut() {
  if (!picked) return picture.src.split(',')[1];
  const k = scale(), r = picked;
  const canvas = el('canvas', { width: Math.max(1, Math.round(r.w * k)), height: Math.max(1, Math.round(r.h * k)) });
  canvas.getContext('2d').drawImage(picture, -Math.round(r.x * k), -Math.round(r.y * k));
  return png(canvas);
}
const close = () => send('close');
$('copy').onclick = async () => {
  const ok = await copyPng(cut()).then(() => true, () => false);
  $('copy').textContent = ok ? 'Copied' : 'Couldn’t copy';
  if (ok) setTimeout(close, 500);
};
$('save').onclick = () => send('save:' + named('Screenshot') + '.png,' + cut());
$('whole').onclick = () => {
  if (pictures[!whole]) return shot(pictures[!whole], !whole);
  $('whole').disabled = true;
  send('whole');
};
$('close').onclick = close;
addEventListener('keydown', (e) => {
  const key = e.ctrlKey && !e.altKey && !e.shiftKey ? 'ctrl+' + e.key.toLowerCase() : e.key;
  const act = { Escape: picked ? () => pick(null) : close, 'ctrl+c': () => $('copy').click(), 'ctrl+s': () => $('save').click() }[key];
  if (act && !$('strip').hidden) { e.preventDefault(); act(); }
});

// "Copy image": its file in base64 pieces, drawn here, as a clipboard takes only PNG.
async function copyImage(type, parts) {
  try {
    const img = el('img', { src: URL.createObjectURL(new Blob(parts.map(unpack), { type: type || '' })) });
    await img.decode();
    const canvas = el('canvas', { width: img.naturalWidth || 512, height: img.naturalHeight || 512 }); // an SVG may not say
    canvas.getContext('2d').drawImage(img, 0, 0, canvas.width, canvas.height);
    await copyPng(png(canvas));
    close();
  } catch { send('failed'); }
}

// A recording. What's made of it each second goes to Nook, which writes it to its file.
let recorder = null, ran = 0, since = 0; // milliseconds before the last pause, and when it went on
const KINDS = ['video/mp4;codecs=avc1.640034,mp4a.40.2', 'video/mp4;codecs=avc1.640034,opus', 'video/mp4', 'video/webm']; // H.264 first: everything plays it
async function record(mic) {
  const streams = [];
  const stop = () => streams.forEach((s) => s.getTracks().forEach((t) => t.stop()));
  try {
    const plain = { echoCancellation: false, noiseSuppression: false, autoGainControl: false }; // what the computer plays isn't a voice
    streams.push(await navigator.mediaDevices.getDisplayMedia({ video: { frameRate: 30 }, audio: plain, systemAudio: 'include', selfBrowserSurface: 'include' }));
    send('chosen');
    if (mic) streams.push(await navigator.mediaDevices.getUserMedia({ audio: true }));
  } catch (e) {
    stop();
    const why = streams.length ? 'There’s no microphone to record with.' : e.name === 'NotAllowedError' ? '' : 'The screen can’t be recorded: ' + e.message;
    return send('end:' + why); // '': you said no
  }
  const [video] = streams[0].getVideoTracks(), heard = streams.filter((s) => s.getAudioTracks().length);
  const tracks = [steady(video)];
  if (heard.length) { // one track, as that's all players expect
    const context = new AudioContext(), both = context.createMediaStreamDestination();
    for (const s of heard) context.createMediaStreamSource(s).connect(both);
    tracks.push(...both.stream.getAudioTracks());
  }
  const { width = 1920, height = 1080 } = video.getSettings();
  recorder = new MediaRecorder(new MediaStream(tracks), {
    mimeType: KINDS.find((k) => MediaRecorder.isTypeSupported(k)),
    videoBitsPerSecond: Math.min(24e6, Math.max(3e6, width * height * 3)), // about 6 Mbit/s for 1920 × 1080
    videoKeyFrameIntervalDuration: 1000, // an MP4 is only written up to the last of these
  });
  const name = named('Recording') + (recorder.mimeType.includes('webm') ? '.webm' : '.mp4');
  let sent = Promise.resolve(), why = '';
  recorder.ondataavailable = ({ data }) => { if (data.size) sent = sent.then(async () => send('part:' + name + ',' + await base64(data))); };
  recorder.onerror = (e) => { why = 'The recording stopped: ' + (e.error?.message || 'unknown'); };
  recorder.onstop = () => { stop(); tell(); sent.then(() => send('end:' + why)); };
  video.onended = end; // "Stop sharing", or its window closed
  recorder.start(1000);
  since = performance.now();
  tell();
  setInterval(() => { if (recorder.state === 'recording') tell(); }, 500);
}
// The engine gives no frames while nothing moves, and drops what comes after the last one, sound too. So that one comes again,
// drawn anew: a copy keeps the time it was taken at, and isn't counted.
function steady(video) {
  const from = new MediaStreamTrackProcessor({ track: video }).readable.getReader();
  const track = new MediaStreamTrackGenerator({ kind: 'video' }), to = track.writable.getWriter();
  let last = null, came = 0;
  const put = (frame) => to.write(frame).catch(() => {});
  const again = setInterval(() => {
    const still = performance.now() - came;
    if (!last || still < 400) return;
    const canvas = new OffscreenCanvas(last.displayWidth, last.displayHeight);
    canvas.getContext('2d').drawImage(last, 0, 0);
    put(new VideoFrame(canvas, { timestamp: last.timestamp + Math.round(still * 1000) }));
  }, 500);
  (async () => {
    for (let got; !(got = await from.read()).done;) {
      last?.close();
      last = got.value.clone();
      came = performance.now();
      put(got.value);
    }
    clearInterval(again);
    last?.close();
  })();
  return track;
}
const tell = () => send('at:' + JSON.stringify({ ms: Math.round(ran + (since && performance.now() - since)), paused: recorder.state === 'paused' }));
function hold() {
  if (since) ran += performance.now() - since;
  since = 0;
}
function pause() {
  if (recorder?.state === 'paused') { recorder.resume(); since = performance.now(); }
  else if (recorder?.state === 'recording') { recorder.pause(); hold(); }
  else return;
  tell();
}
function end() { if (recorder && recorder.state !== 'inactive') { hold(); recorder.stop(); } }
send('ready');

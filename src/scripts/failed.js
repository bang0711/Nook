// In place of a site that couldn't be reached, at its address (platform::show_failed). Filled in by pages.rs: { url, why, proxy }.
const STATE = /*STATE*/{};
const $ = (id) => document.getElementById(id);
const name = (() => { try { return new URL(STATE.url).host; } catch { return 'This page'; } })();
const WHY = {
  name: ['Can’t find ' + name, 'Check the address for a typing mistake. If it’s right, the site may be gone, or your internet provider can’t find it at the moment.'],
  slow: [name + ' takes too long to answer', 'The site may be busy or down. Trying again in a moment often helps.'],
  down: ['Can’t connect to ' + name, 'The site may be down, or something on your network is blocking it, like a firewall or a VPN.'],
  offline: ['You’re offline', name + ' opens by itself once you’re connected again.'],
};
document.title = name;
function draw() {
  [$('title').textContent, $('note').textContent] = WHY[navigator.onLine ? STATE.why : 'offline'] || WHY.down;
  if (STATE.proxy) $('note').textContent = 'Nook goes through a proxy, so check that it’s running. Tor can take a minute to connect. You can turn it off in Settings › Privacy and security › Security.';
}
// Windows' engine has its own address for its error page, which this is written into.
const go = () => location.protocol === 'chrome-error:' ? location.replace(STATE.url) : location.reload();
$('go').onclick = go;
$('go').focus();
addEventListener('online', go);
addEventListener('offline', draw);
draw();

// The http:// address comes after the #; continuing tells Nook, which loads it and asks no more for that site
// until it closes.
const url = location.hash.slice(1);
const ok = /^http:\/\/[^\/?#\s]+/.test(url);
document.getElementById('site').textContent = ok ? new URL(url).host : 'This site';
document.getElementById('go').hidden = !ok;
document.getElementById('go').onclick = () => window.ipc.postMessage(NOOK + 'insecure-continue:' + url);
document.getElementById('back').onclick = () => history.length > 1 ? history.back() : location.replace(location.href.split('#')[0].replace('insecure', 'newtab'));
document.getElementById('back').focus();

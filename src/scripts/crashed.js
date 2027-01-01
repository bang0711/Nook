// The address of the page that crashed comes after the #. Reload, here or in the toolbar, loads that one.
const url = location.hash.slice(1);
const web = /^https?:\/\/[^\/?#\s]+/.test(url);
document.getElementById('site').textContent = web ? new URL(url).host : 'This page';
// In place of this page, so Back doesn't come here; only Nook can load the others.
const go = () => web ? location.replace(url) : window.ipc.postMessage(NOOK + 'go:' + url);
document.getElementById('go').hidden = !url;
document.getElementById('go').onclick = go;
document.getElementById('go').focus();
if (url && performance.getEntriesByType('navigation')[0]?.type === 'reload') go();

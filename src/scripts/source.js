// Filled in by pages.rs: { url, text }, the page's HTML as the site sent it. Text only, never HTML.
const SOURCE = /*SOURCE*/{};
if (!SOURCE.text) {
  document.querySelector('main').hidden = true;
  document.getElementById('gone').hidden = false;
} else {
  const lines = SOURCE.text.split('\n').length;
  document.getElementById('url').textContent = SOURCE.url;
  document.getElementById('code').textContent = SOURCE.text;
  document.getElementById('nums').textContent = Array.from({ length: lines }, (_, i) => i + 1).join('\n');
  document.title = 'Source of ' + SOURCE.url;
}

// Takes trackers (T, and utm_…) out of the page's address before its scripts can read them, as store::clean_link does.
const [, page, query] = /^([^?#]*)\??([^#]*)/.exec(location.href);
const tracks = (p) => /^utm_/.test(p) || T.includes(p.split('=')[0]);
if (/^https?:/.test(page) && query && !/unsubscribe/i.test(page) && query.split('&').some(tracks)) {
  const kept = query.split('&').filter((p) => !tracks(p)).join('&');
  history.replaceState(history.state, '', page + (kept && '?' + kept) + location.hash);
}

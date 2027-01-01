// Keeps what goes wrong in a page from its start, for an AI that tests it (mcp.rs's errors): the page's own errors, and
// what it couldn't load. agent.js asks for the list.
(() => {
  const log = [], codes = new Map(); // address -> what the site answered
  const add = (text, url) => { if (log.length < 200) log.push({ text: String(text).slice(0, 500), url }); };
  const show = (v) => {
    if (v instanceof Error) return v.stack?.includes(v.message) ? v.stack : v + '\n' + (v.stack || '');
    try { return typeof v === 'object' ? JSON.stringify(v) : String(v); } catch { return String(v); }
  };
  const real = console.error;
  console.error = (...all) => { add('console.error: ' + all.map(show).join(' ')); real.apply(console, all); };
  addEventListener('error', (e) => {
    const el = e.target;
    if (el?.localName) add(`Couldn’t load ${el.localName} ${el.currentSrc || el.src || el.href || ''}`, el.currentSrc || el.src || el.href);
    else add(`${e.message} (${e.filename}:${e.lineno}:${e.colno})`);
  }, true);
  addEventListener('unhandledrejection', (e) => add('Unhandled rejection: ' + show(e.reason)));
  addEventListener('securitypolicyviolation', (e) => add(`Blocked by the page's security policy (${e.effectiveDirective}): ${e.blockedURI}`));
  // shortcut: a background request the site never answers isn't here unless the page complains itself, and WebKit doesn't say what sites answered; the engine's own network log if that's missed.
  try {
    new PerformanceObserver((seen) => { for (const e of seen.getEntries()) if (e.responseStatus >= 400 && codes.size < 200) codes.set(e.name, e.responseStatus); }).observe({ type: 'resource', buffered: true });
  } catch { /* an engine without it */ }
  Object.defineProperty(window, Symbol.for('nook.errors'), { value: () => [
    ...log.map((e) => e.text + (codes.has(e.url) ? ` (error ${codes.get(e.url)})` : '')),
    ...[...codes].filter(([url]) => !log.some((e) => e.url === url)).map(([url, code]) => `The site answered with error ${code}: ${url}`),
  ] });
})();

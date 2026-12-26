(() => {
  if (window.top !== window || !/^https?:$/.test(location.protocol)) return;
  const send = (m) => window.ipc.postMessage(m);
  const shown = (el) => el.isConnected && el.getClientRects().length > 0 && getComputedStyle(el).visibility !== 'hidden';
  const passwords = () => [...document.querySelectorAll('input[type=password]')].filter(shown);
  const texty = (el) => el instanceof HTMLInputElement && /^(text|email|tel|)$/.test(el.type) && shown(el);
  // The username for a password field: one marked as such, else the last text field before it (in its form).
  function userFor(pw) {
    const inputs = [...(pw.form || document).querySelectorAll('input')].filter(texty);
    return inputs.find((i) => /\b(username|email)\b/.test(i.autocomplete))
      || inputs.filter((i) => i.compareDocumentPosition(pw) & Node.DOCUMENT_POSITION_FOLLOWING).pop();
  }
  // A two-step sign-in's first page: a username field and no password field yet.
  const lonelyUser = () => passwords().length ? null
    : [...document.querySelectorAll('input')].find((i) => texty(i) && (/\b(username|email)\b/.test(i.autocomplete) || i.type === 'email'));

  // A sign-in being sent (submit, a click on a button, Enter): Nook decides whether to offer saving it once the
  // page moves on (it navigates, or the password field goes away).
  let last = '', watching = 0;
  function sent() {
    const pws = passwords().filter((p) => p.value);
    if (!pws.length) {
      const u = lonelyUser();
      if (u?.value) send('pw-user:' + u.value);
      return;
    }
    const pw = pws.find((p) => p.autocomplete === 'new-password') || pws[0];
    const msg = JSON.stringify({ username: userFor(pw)?.value || '', password: pw.value });
    if (msg !== last) { last = msg; send('pw-sent:' + msg); }
    clearInterval(watching);
    let n = 0;
    watching = setInterval(() => {
      if (!shown(pw)) { clearInterval(watching); send('pw-done'); } else if (++n > 20) clearInterval(watching);
    }, 750);
  }
  addEventListener('submit', sent, true);
  addEventListener('click', (e) => { if (e.target.closest?.('button, input[type=submit], input[type=button], [role=button]')) sent(); }, true);
  addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && e.target instanceof HTMLInputElement) sent();
    // Into the logins Nook shows under the field.
    if (e.key === 'ArrowDown' && field === e.target) send('pw-keys');
  }, true);

  // A login field got the focus: Nook shows the saved logins for this site under it, if there are any.
  let field = null;
  addEventListener('focusin', (e) => {
    const t = e.target, pws = passwords();
    if (!(t instanceof HTMLInputElement) || !(pws.includes(t) || (pws.length ? pws.some((p) => userFor(p) === t) : t === lonelyUser()))) return;
    field = t;
    const r = t.getBoundingClientRect();
    send('pw-field:' + JSON.stringify({ x: r.left, y: r.bottom, w: r.width }));
  }, true);
  addEventListener('focusout', (e) => {
    if (e.target !== field) return;
    field = null;
    setTimeout(() => { if (!field) send('pw-blur'); }, 150); // after a click on the list, which lands first
  }, true);

  // From Nook (passwords.rs's fill_script), once you've picked a login.
  const set = (el, v) => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(el, v); // what React listens to
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
  };
  window.__nookFill = (user, pass) => {
    const pws = passwords();
    const pw = pws.find((p) => p === document.activeElement || userFor(p) === document.activeElement) || pws[0];
    const u = pw ? userFor(pw) : lonelyUser();
    if (u && user) set(u, user);
    if (pw) { set(pw, pass); pw.focus(); }
  };
})();

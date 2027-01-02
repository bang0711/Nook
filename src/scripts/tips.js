// Tooltips in Nook's own glass instead of the system's, for whatever has a `title`. In Nook's own pages (pages.rs's dress()) and
// in the toolbar's (window.rs's toolbar()), which draws and clears them itself: drawTip and clearTip in toolbar.js.
(() => {
  const KEYED = /^([^]*) \(((?:(?:Ctrl|Alt|Shift|Cmd|Meta)\+.+|[⌘⌥⇧⌃].+|Esc|Enter|Delete|F\d+))\)$/;
  let node = null, text = '', on = false, hidAt = -1e9, timer, gone, x = 0, y = 0, box;
  const watch = new MutationObserver(take); // the page may say something else meanwhile ("Reload" to "Stop loading")

  // The system's tooltip shows what's in `title`, so it's taken out while the pointer is there.
  function take() {
    if (!node?.hasAttribute('title')) return;
    text = node.getAttribute('title');
    node.removeAttribute('title');
    if (on) show();
  }
  function show() {
    if (!node?.isConnected || !text) return hide();
    clearTimeout(gone);
    const [, name, key = ''] = text.match(KEYED) || [, text], { left, top, width, height } = node.getBoundingClientRect();
    // By the pointer where the thing is too big for its middle to be near it.
    const at = height > 80 ? { top: y - 10, bottom: y + 14 } : { top, bottom: top + height };
    on = (window.drawTip || draw)(name, key, { ...at, x: width > 240 ? x : left + width / 2 }, node) !== false;
  }
  function hide() {
    clearTimeout(timer);
    clearTimeout(gone);
    if (!on) return;
    on = false;
    hidAt = performance.now();
    (window.clearTip || clear)();
  }
  function leave() {
    clearTimeout(timer);
    watch.disconnect();
    if (node && !node.hasAttribute('title')) node.setAttribute('title', text);
    node = null;
    clearTimeout(gone);
    if (on) gone = setTimeout(hide, 80); // not between two buttons: it moves on to the next
  }
  addEventListener('pointerover', (e) => {
    const near = e.target.closest?.('[title]');
    if (node?.contains(e.target) && !(near && node.contains(near))) return;
    leave();
    if (!near || e.pointerType === 'touch') return;
    node = near;
    [x, y] = [e.clientX, e.clientY];
    take();
    watch.observe(node, { attributeFilter: ['title'] });
    timer = setTimeout(show, on || performance.now() - hidAt < 400 ? 0 : 450);
  }, true);
  addEventListener('pointermove', (e) => { [x, y] = [e.clientX, e.clientY]; }, { passive: true });
  document.documentElement.addEventListener('pointerleave', leave);
  // Until the pointer is on something else.
  for (const type of ['pointerdown', 'keydown', 'wheel', 'scroll', 'dragstart', 'blur']) addEventListener(type, () => { hide(); hidAt = -1e9; }, { capture: true, passive: true });

  function draw(name, key, at, owner) {
    box ||= Object.assign(document.createElement('div'), { id: 'tip', ariaHidden: 'true' });
    const home = owner.closest('dialog') || document.body; // over a dialog only from inside it
    if (box.parentNode !== home) home.append(box);
    box.replaceChildren(name);
    if (key) box.append(Object.assign(document.createElement('kbd'), { textContent: key }));
    const w = box.offsetWidth, h = box.offsetHeight, below = at.bottom + 8, up = below + h > innerHeight - 8;
    box.style.left = Math.max(8, Math.min(innerWidth - w - 8, at.x - w / 2)) + 'px';
    box.style.top = (up ? Math.max(8, at.top - 8 - h) : below) + 'px';
    box.classList.toggle('up', up);
    void box.offsetWidth; // so it also comes in the first time
    box.classList.add('on');
  }
  function clear() { box.classList.remove('on'); }
})();

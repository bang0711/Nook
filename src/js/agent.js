// What an AI that uses Nook (mcp.rs) sees and does in a page. Runs only when it asks: `(cmd, a) => answer`. Elements it can
// use get a number, which stays theirs while the page is open.
(cmd, a) => {
  const kept = (window[Symbol.for('nook.agent')] ??= { ids: new WeakMap(), refs: [] });
  const id = (el) => {
    if (!kept.ids.has(el)) kept.ids.set(el, kept.refs.push(new WeakRef(el)));
    return kept.ids.get(el);
  };
  const tidy = (s) => (s || '').replace(/\s+/g, ' ').trim();
  const short = (s, n = 200) => (s.length > n ? s.slice(0, n) + '…' : s);
  const ROLES = 'button link checkbox radio switch tab option menuitem menuitemcheckbox menuitemradio combobox textbox searchbox slider treeitem'.split(' ');
  const rich = (el) => el.isContentEditable && !el.parentElement?.isContentEditable;
  const usable = (el) => el.matches('a[href], button, input, textarea, select, summary, [onclick]') || ROLES.includes(el.getAttribute('role')) || rich(el);
  const label = (el) => {
    const by = (el.getAttribute('aria-labelledby') || '').split(' ').map((i) => i && el.getRootNode().getElementById?.(i)?.textContent).filter(Boolean).join(' ');
    const field = el.matches('input, textarea, select');
    return short(tidy(by || el.getAttribute('aria-label') || (field ? [...(el.labels || [])].map((l) => l.innerText).join(' ') || el.placeholder || el.title || el.name || (/^(submit|button|reset)$/.test(el.type) ? el.value : '') : el.innerText || el.querySelector('img[alt]')?.alt || el.title || el.querySelector('svg title')?.textContent || el.querySelector('[title]')?.title || el.pathname)), 300);
  };
  const say = (el, links) => {
    const n = id(el), tag = el.localName, role = el.getAttribute('role');
    const off = el.disabled || el.getAttribute('aria-disabled') === 'true' ? ', off' : '';
    if (tag === 'select') {
      const all = [...el.options].map((o) => tidy(o.text));
      return `[${n} list "${label(el)}" = "${tidy(el.selectedOptions[0]?.text)}" of: ${short(all.join(' | '), 400)}${off}]`;
    }
    if (tag === 'input' && /^(checkbox|radio)$/.test(el.type)) return `[${n} ${el.type} "${label(el)}" ${el.checked ? 'on' : 'off'}${off}]`;
    if (tag === 'input' && /^(submit|button|reset|image)$/.test(el.type)) return `[${n} button "${label(el) || el.type}"${off}]`;
    if (tag === 'input' || tag === 'textarea') return `[${n} ${el.type === 'textarea' ? 'text' : el.type} field "${label(el)}" = "${el.type === 'password' ? '•'.repeat(Math.min(el.value.length, 8)) : short(el.value)}"${off}]`;
    if (rich(el)) return `[${n} text field "${el.getAttribute('aria-label') || ''}" = "${short(tidy(el.innerText))}"]`;
    const state = ['checked', 'selected', 'expanded', 'pressed'].filter((s) => el.hasAttribute('aria-' + s)).map((s) => `, ${s}: ${el.getAttribute('aria-' + s)}`).join('');
    const kind = role && ROLES.includes(role) ? role : tag === 'a' ? 'link' : 'button';
    return `[${n} ${kind} "${label(el)}"${state}${off}${links && el.href ? ' ' + short(el.href, 300) : ''}]`;
  };
  // plain: only its name, for a text that's read and not used (translate).
  const read = (links, plain) => {
    const lines = [];
    let line = '';
    // The mark of a heading or list item waits for its text, which can be in a block of its own.
    const end = (last) => {
      line = tidy(line).replace(/\|( \|)+/g, '|');
      const mark = /^(#+|-)$/.test(line);
      if (line && !mark) lines.push(line);
      line = mark && !last ? line + ' ' : '';
    };
    const walk = (node, seen = true) => {
      if (node.nodeType === 3) return void (line += seen ? node.data : '');
      if (node.nodeType !== 1 || /^(script|style|noscript|template|head|svg|canvas|video|audio)$/.test(node.localName)) return;
      const css = getComputedStyle(node), tag = node.localName;
      if (css.display === 'none' || node.getAttribute('aria-hidden') === 'true') return;
      seen = css.visibility === 'visible';
      const block = !/^(inline|contents)/.test(css.display);
      const cell = css.display === 'table-cell';
      if (cell) line += ' | ';
      else if (block) end();
      if (/^h[1-6]$/.test(tag)) line += '#'.repeat(+tag[1]) + ' ';
      if (tag === 'li') line += '- ';
      if (tag === 'br') end();
      // Invisible checkboxes and file fields under a drawn one still count.
      if (usable(node) && (seen || tag === 'input') && node.type !== 'hidden') line += ' ' + (plain ? label(node) : say(node, links)) + ' ';
      else if (tag === 'img') line += seen && node.alt ? ` [image "${short(tidy(node.alt))}"] ` : '';
      else {
        // Something made clickable by a script only: the hand over it says so.
        if (seen && css.cursor === 'pointer' && node.parentElement && getComputedStyle(node.parentElement).cursor !== 'pointer') {
          if (!node.querySelector('a[href], button, input, select, textarea')) return void ((line += plain ? ` ${label(node)} ` : ` [${id(node)} clickable "${label(node)}"] `), block && !cell && end());
          line += plain ? '' : ` [${id(node)} clickable] `;
        }
        let inner = null;
        try {
          if (/^i?frame$/.test(tag)) inner = node.contentDocument?.body;
        } catch {}
        if (/^i?frame$/.test(tag) && !inner && node.offsetWidth > 20 && node.offsetHeight > 20) line += ` [${id(node)} frame of another site ${short(node.src, 120)}] `;
        else if (inner) walk(inner);
        else for (const child of tag === 'slot' ? node.assignedNodes({ flatten: true }) : (node.shadowRoot || node).childNodes) walk(child, seen);
      }
      if (block && !cell) end(/^(h[1-6]|li)$/.test(tag));
    };
    if (document.body) walk(document.body);
    end();
    return lines.filter((l, i) => /[^|\s-]/.test(l) && l !== lines[i - 1]).join('\n');
  };
  const at = (n) => {
    const el = kept.refs[n - 1]?.deref();
    if (!el?.isConnected) throw `There is no ${n} on this page now. Read the page again for its current numbers.`;
    return el;
  };
  // The middle of an element in the window, through the frames around it.
  const place = (el) => {
    el.scrollIntoView({ block: 'center', inline: 'center', behavior: 'instant' });
    const box = [...el.getClientRects()].find((r) => r.width && r.height);
    if (!box) return null;
    let [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
    const over = el.getRootNode().elementFromPoint?.(x, y);
    for (let f = el.ownerDocument.defaultView.frameElement; f; f = f.ownerDocument.defaultView.frameElement) {
      f.scrollIntoView({ block: 'nearest', behavior: 'instant' });
      const r = f.getBoundingClientRect();
      [x, y] = [x + r.x + f.clientLeft, y + r.y + f.clientTop];
    }
    return { x, y, over };
  };
  const mouse = (el, types, x, y, more) => {
    for (const type of types) el.dispatchEvent(new (/^pointer/.test(type) ? PointerEvent : MouseEvent)(type, { bubbles: !/enter$/.test(type), cancelable: true, composed: true, clientX: x, clientY: y, view: window, ...more }));
  };
  // Where the engine takes no real input (all but Windows): what a click tells the page.
  const press = (el, x, y, right) => {
    if (right) return mouse(el, ['pointerover', 'mouseover', 'pointerdown', 'mousedown', 'pointerup', 'mouseup', 'contextmenu'], x, y, { button: 2, buttons: 2 });
    const about = { bubbles: true, cancelable: true, composed: true, clientX: x, clientY: y, view: window, detail: 1 };
    for (const [type, Kind] of [['pointerover', PointerEvent], ['mouseover', MouseEvent], ['pointerdown', PointerEvent], ['mousedown', MouseEvent]]) el.dispatchEvent(new Kind(type, about));
    el.focus?.();
    for (const [type, Kind] of [['pointerup', PointerEvent], ['mouseup', MouseEvent]]) el.dispatchEvent(new Kind(type, about));
    if (el.click) el.click();
    else el.dispatchEvent(new MouseEvent('click', about));
  };
  const focused = () => {
    let el = document.activeElement;
    while (el?.shadowRoot?.activeElement || el?.contentDocument?.activeElement) el = el.shadowRoot?.activeElement || el.contentDocument.activeElement;
    return el || document.body;
  };
  try {
    if (cmd === 'read') return { ok: { text: read(a.links, a.plain), lang: document.documentElement.lang, title: document.title, url: location.href, status: performance.getEntriesByType('navigation')[0]?.responseStatus || 0 } };
    if (cmd === 'has') return { ok: document.body?.innerText.toLowerCase().includes(a.text.toLowerCase()) || false };
    if (cmd === 'size') return { ok: { w: innerWidth, h: innerHeight, x: scrollX, y: scrollY, full: document.documentElement.scrollHeight, ratio: devicePixelRatio } };
    if (cmd === 'click') {
      let el, p;
      if (a.ref) {
        el = at(a.ref);
        p = place(el);
        if (!p) {
          if (a.right || a.twice) throw 'It can’t be seen, so it can only be clicked once, with the left button.';
          el.click(); // drawn by something else, as styled checkboxes are
          return { ok: {} };
        }
        const mine = (o) => !o || el.contains(o) || o.contains(el) || [...(el.labels || [])].some((l) => l.contains(o)) || o.shadowRoot?.contains(el);
        if (!mine(p.over)) throw `Something is over it: [${id(p.over)}] "${short(tidy(p.over.innerText || p.over.localName), 150)}". Close that first.`;
      } else [p, el] = [a, document.elementFromPoint(a.x, a.y)];
      if (a.real) return { ok: { x: p.x, y: p.y } };
      if (!el) throw 'There is nothing at that place.';
      press(el, p.x, p.y, a.right);
      if (a.twice) {
        press(el, p.x, p.y);
        mouse(el, ['dblclick'], p.x, p.y, { detail: 2 });
      }
      return { ok: {} };
    }
    if (cmd === 'hover') {
      const el = at(a.ref), p = place(el);
      if (!p) throw 'It can’t be seen, so the mouse can’t be over it.';
      if (!a.real) mouse(el, ['pointerover', 'pointerenter', 'mouseover', 'mouseenter', 'pointermove', 'mousemove'], p.x, p.y);
      return { ok: { x: p.x, y: p.y } };
    }
    if (cmd === 'drag') {
      const el = at(a.ref), to = a.to_ref ? at(a.to_ref) : null;
      const middle = (e) => { const r = e.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; };
      if (!place(el) || (to && !to.getClientRects().length)) throw 'It can’t be seen, so it can’t be dragged.';
      const from = middle(el), end = to ? middle(to) : { x: from.x + (a.by_x || 0), y: from.y + (a.by_y || 0) };
      // What the page lets the browser itself carry (links and pictures always are): the mouse would start a drag of the
      // computer's own, which nothing ends. The page only knows it from these.
      const carried = el.closest('[draggable=true], a[href]:not([draggable=false]), img:not([draggable=false])');
      if (carried) {
        const data = new DataTransfer(), onto = to || document.elementFromPoint(end.x, end.y) || document.body;
        const tell = (on, type, p) => on.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, composed: true, clientX: p.x, clientY: p.y, dataTransfer: data }));
        if (!tell(carried, 'dragstart', from)) throw 'The page doesn’t let that be dragged.';
        tell(onto, 'dragenter', end);
        const takes = !tell(onto, 'dragover', end);
        if (takes) tell(onto, 'drop', end);
        tell(carried, 'dragend', end);
        if (!takes) throw 'That place doesn’t take what was dragged there.';
        return { ok: {} };
      }
      if (a.real) return { ok: { from, end } };
      mouse(el, ['pointerover', 'mouseover', 'pointerdown', 'mousedown'], from.x, from.y, { buttons: 1 });
      for (let i = 1; i <= 10; i++) {
        const [x, y] = [from.x + ((end.x - from.x) * i) / 10, from.y + ((end.y - from.y) * i) / 10];
        mouse(document.elementFromPoint(x, y) || el, ['pointermove', 'mousemove'], x, y, { buttons: 1 });
      }
      mouse(document.elementFromPoint(end.x, end.y) || el, ['pointerup', 'mouseup'], end.x, end.y);
      return { ok: {} };
    }
    if (cmd === 'upload') {
      // The field itself, or the one behind the button or box that stands for it.
      const isField = 'input[type=file]';
      let el = a.ref ? at(a.ref) : document.body;
      if (!el.matches(isField)) {
        let near = el.control?.matches(isField) ? el.control : null;
        for (let up = el; up && !near; up = up.parentElement || up.getRootNode().host) {
          // Of several, the one after the button: that's where pages put it.
          const all = [...up.querySelectorAll(isField)];
          near = all.find((f) => el.compareDocumentPosition(f) & Node.DOCUMENT_POSITION_FOLLOWING) || all.at(-1);
        }
        if (!near) throw 'This page has no file field. It may only make one after a click: click its upload button, then try again.';
        el = near;
      }
      if (el.disabled) throw 'That field is off.';
      if (a.files.length > 1 && !el.multiple) throw 'That field takes one file.';
      const data = new DataTransfer();
      for (const f of a.files) data.items.add(new File([Uint8Array.from(atob(f.data), (c) => c.charCodeAt(0))], f.name, { type: f.type }));
      el.files = data.files;
      el.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
      el.dispatchEvent(new Event('change', { bubbles: true }));
      return { ok: {} };
    }
    if (cmd === 'errors') return { ok: window[Symbol.for('nook.errors')]?.() || [] };
    if (cmd === 'type') {
      const el = at(a.ref), doc = el.ownerDocument;
      if (el.localName === 'select') {
        const want = a.text.trim().toLowerCase(), all = [...el.options];
        const o = all.find((o) => tidy(o.text).toLowerCase() === want || o.value.toLowerCase() === want) || all.find((o) => tidy(o.text).toLowerCase().includes(want));
        if (!o) throw `“${a.text}” is not in that list. It has: ${short(all.map((o) => tidy(o.text)).join(' | '), 2000)}`;
        o.selected = true;
        el.dispatchEvent(new Event('input', { bubbles: true }));
        el.dispatchEvent(new Event('change', { bubbles: true }));
        return { ok: {} };
      }
      if (el.type === 'file') throw 'That field takes a file: use upload.';
      if (el.disabled || el.readOnly) throw 'That field can’t be changed.';
      if (/^(checkbox|radio)$/.test(el.type)) {
        const want = { on: true, yes: true, true: true, off: false, no: false, false: false }[a.text.trim().toLowerCase()];
        if (want === undefined) throw 'That is a box: on or off.';
        if (el.checked !== want) el.click();
        return { ok: {} };
      }
      if (!el.isContentEditable && !el.matches('input, textarea')) throw 'That is not a text field.';
      el.scrollIntoView({ block: 'center', behavior: 'instant' });
      el.focus();
      if (el.isContentEditable) doc.getSelection().selectAllChildren(el);
      else el.select?.();
      doc.execCommand(a.text ? 'insertText' : 'delete', false, a.text);
      // Dates, numbers and the like don't take typed text whole.
      if (!el.isContentEditable && el.value !== a.text && !/^(text|search|url|tel|email|password|textarea)$/.test(el.type)) {
        const own = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(el), 'value');
        own.set.call(el, a.text);
        el.dispatchEvent(new Event('input', { bubbles: true }));
        el.dispatchEvent(new Event('change', { bubbles: true }));
        if (a.text && !el.value) throw `That ${el.type} field doesn’t take “${a.text}”.`;
      }
      return { ok: {} };
    }
    if (cmd === 'key') {
      const el = focused(), about = { ...a, bubbles: true, cancelable: true, composed: true };
      const go = el.dispatchEvent(new KeyboardEvent('keydown', about)) && (a.key.length > 1 && a.key !== 'Enter' ? true : el.dispatchEvent(new KeyboardEvent('keypress', about)));
      if (go && a.key === 'Enter' && el.localName === 'input') el.form?.requestSubmit();
      else if (go && a.key === 'Enter' && el.matches('a, button, summary')) el.click();
      el.dispatchEvent(new KeyboardEvent('keyup', about));
      return { ok: {} };
    }
    if (cmd === 'scroll') {
      if (a.ref) at(a.ref).scrollIntoView({ block: 'center', behavior: 'instant' });
      else {
        // The page, or where it's a frame around one scrolling part, that.
        const root = document.scrollingElement || document.body;
        const big = [root, ...document.querySelectorAll('*')].filter((el) => el.scrollHeight > el.clientHeight + 50 && el.clientHeight > innerHeight / 2 && (el === root || /auto|scroll/.test(getComputedStyle(el).overflowY)))[0] || root;
        const step = big.clientHeight * 0.9;
        big.scrollTo({ top: { top: 0, bottom: big.scrollHeight, up: big.scrollTop - step, down: big.scrollTop + step }[a.to], behavior: 'instant' });
      }
      return { ok: {} };
    }
  } catch (e) {
    return { error: String(e) };
  }
}

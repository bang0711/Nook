// Every <select> becomes a dropdown (see .pick): the button opens a list of the select's options; picking one
// sets the select and fires its 'change', so the page's own code only knows the select. Its options
// changed: send it a 'change'. Settings and Bookmarks (pages.rs puts this where they say PICK).
// A long one, such as the languages, has a search box on top. It only hides rows here: nothing typed there leaves the page.
const LONG = 20;
const plain = (text) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().trim(); // "espanol" finds "Español"
const CHEV = '<svg viewBox="0 0 24 24"><path d="m6 9 6 6 6-6"/></svg>';
const CHECK = '<svg viewBox="0 0 24 24"><path d="m5 12 5 5 9-10"/></svg>';
let openList = null;
function dropdown(select) {
  const button = el('button', { type: 'button', className: 'pick', id: select.id + '-pick' }, el('span'));
  button.insertAdjacentHTML('beforeend', CHEV);
  button.setAttribute('aria-haspopup', 'listbox');
  button.setAttribute('aria-expanded', 'false');
  const label = document.querySelector(`label[for="${select.id}"]`);
  if (label) label.htmlFor = button.id;
  // An option's data-logo shows before its name, in the button and the list.
  const logoOf = (o) => (o?.dataset.logo ? el('img', { className: 'logo', src: o.dataset.logo, alt: '' }) : '');
  const sync = () => { const o = select.selectedOptions[0]; button.firstChild.replaceChildren(logoOf(o), o?.textContent.trim() || ''); };
  sync();
  select.addEventListener('change', sync);
  select.hidden = true;
  select.after(button);

  function close(focus) {
    const list = openList;
    if (!list || list.owner !== button) return;
    openList = null;
    button.setAttribute('aria-expanded', 'false');
    list.classList.add('out');
    setTimeout(() => list.remove(), 120);
    if (focus) button.focus();
  }
  function open() {
    if (openList) openList.close(false);
    const options = [...select.options];
    const list = el('div', { className: 'picklist', tabIndex: -1 });
    const search = options.length > LONG && el('input', { type: 'text', placeholder: 'Search', ariaLabel: 'Search', autocomplete: 'off', spellcheck: false });
    const box = search ? el('div', { className: 'rows', id: button.id + '-rows' }) : list, keys = search || list;
    box.setAttribute('role', 'listbox');
    box.setAttribute('aria-labelledby', button.id);
    let active = Math.max(0, select.selectedIndex);
    const rows = options.map((o, i) => {
      const row = el('div', { id: button.id + '-' + i }, logoOf(o), o.textContent);
      row.setAttribute('role', 'option');
      row.setAttribute('aria-selected', String(i === select.selectedIndex));
      row.insertAdjacentHTML('beforeend', CHECK);
      row.addEventListener('pointermove', () => setActive(i));
      row.addEventListener('click', () => choose(i));
      return row;
    });
    box.append(...rows);
    let shown = rows.map((_, i) => i); // the rows the search leaves; setActive() and step() go by these
    function setActive(i) {
      rows[active]?.classList.remove('active');
      active = i;
      keys.setAttribute('aria-activedescendant', rows[i]?.id || '');
      rows[i]?.classList.add('active');
      rows[i]?.scrollIntoView({ block: 'nearest' });
    }
    const step = (n) => setActive(shown[Math.min(shown.length - 1, Math.max(0, shown.indexOf(active) + n))]);
    if (search) {
      const none = el('p', { textContent: 'Nothing found', hidden: true });
      none.setAttribute('role', 'status');
      list.classList.add('find');
      list.append(search, box, none);
      search.setAttribute('role', 'combobox');
      search.setAttribute('aria-expanded', 'true');
      search.setAttribute('aria-controls', box.id);
      const names = options.map((o) => plain(o.textContent));
      search.addEventListener('input', () => {
        const q = plain(search.value);
        shown = rows.map((_, i) => i).filter((i) => names[i].includes(q));
        rows.forEach((row, i) => { row.hidden = !shown.includes(i); });
        none.hidden = shown.length > 0;
        setActive(shown.find((i) => names[i].startsWith(q)) ?? shown[0]); // "en": English, not Bengali
      });
    }
    function choose(i) {
      if (i === undefined) return; // the search found nothing
      close(true);
      if (i === select.selectedIndex) return;
      select.selectedIndex = i;
      select.dispatchEvent(new Event('change'));
    }
    list.addEventListener('keydown', (e) => {
      if (e.isComposing) return; // typing a letter like "ế"
      const by = { ArrowDown: 1, ArrowUp: -1, PageDown: 5, PageUp: -5 }[e.key];
      if (by) step(by);
      else if (!search && e.key === 'Home') setActive(0);
      else if (!search && e.key === 'End') setActive(rows.length - 1);
      else if (e.key === 'Enter' || (!search && e.key === ' ')) choose(active);
      else if (e.key === 'Escape') close(true); // and not the dialog it's in
      else if (e.key === 'Tab') { close(false); return; }
      else return;
      e.preventDefault();
      e.stopPropagation();
    });
    list.owner = button;
    list.close = close;
    // Inside a dialog the list must be too, or the dialog's backdrop covers it.
    (select.closest('dialog') || document.body).append(list);
    const r = button.getBoundingClientRect();
    list.style.minWidth = r.width + 'px';
    list.style.width = list.offsetWidth + 'px'; // the same for whatever a search leaves
    list.style.left = Math.min(r.left, innerWidth - list.offsetWidth - 8) + 'px';
    const up = r.bottom + 6 + list.offsetHeight > innerHeight - 8 && r.top > innerHeight - r.bottom;
    list.classList.toggle('up', up);
    if (up) list.style.bottom = innerHeight - r.top + 6 + 'px'; else list.style.top = r.bottom + 6 + 'px';
    openList = list;
    button.setAttribute('aria-expanded', 'true');
    setActive(active);
    keys.focus();
  }
  button.addEventListener('click', () => (openList?.owner === button ? close(true) : open()));
  button.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); open(); }
  });
}
for (const select of document.querySelectorAll('select')) dropdown(select);
// A click elsewhere, scrolling the page or resizing closes the open list.
document.addEventListener('pointerdown', (e) => {
  if (openList && !openList.contains(e.target) && !openList.owner.contains(e.target)) openList.close(false);
}, true);
addEventListener('scroll', (e) => { if (openList && !openList.contains(e.target)) openList.close(false); }, true);
addEventListener('resize', () => openList?.close(false));
addEventListener('blur', () => openList?.close(false));

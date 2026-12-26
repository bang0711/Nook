// Every <select> becomes a dropdown (see .pick): the button opens a list of the select's options; picking one
// sets the select and fires its 'change', so the page's own code only knows the select. Its options
// changed: send it a 'change'. Settings and Bookmarks (pages.rs puts this where they say PICK).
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
    list.setAttribute('role', 'listbox');
    list.setAttribute('aria-labelledby', button.id);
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
    list.append(...rows);
    function setActive(i) {
      rows[active]?.classList.remove('active');
      active = Math.min(rows.length - 1, Math.max(0, i));
      rows[active].classList.add('active');
      list.setAttribute('aria-activedescendant', rows[active].id);
      rows[active].scrollIntoView({ block: 'nearest' });
    }
    function choose(i) {
      close(true);
      if (i === select.selectedIndex) return;
      select.selectedIndex = i;
      select.dispatchEvent(new Event('change'));
    }
    list.addEventListener('keydown', (e) => {
      const step = { ArrowDown: 1, ArrowUp: -1, PageDown: 5, PageUp: -5 }[e.key];
      if (step) setActive(active + step);
      else if (e.key === 'Home') setActive(0);
      else if (e.key === 'End') setActive(rows.length - 1);
      else if (e.key === 'Enter' || e.key === ' ') choose(active);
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
    list.style.left = Math.min(r.left, innerWidth - list.offsetWidth - 8) + 'px';
    const up = r.bottom + 6 + list.offsetHeight > innerHeight - 8 && r.top > innerHeight - r.bottom;
    list.classList.toggle('up', up);
    list.style.top = (up ? r.top - 6 - list.offsetHeight : r.bottom + 6) + 'px';
    openList = list;
    button.setAttribute('aria-expanded', 'true');
    setActive(active);
    list.focus();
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

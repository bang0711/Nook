// What's in your hand between windows (tear.rs): a tab's icon and name, which come from the page, so only ever as text; or a
// whole group's name. And how many tabs that is.
const { title, icon, letter, color, count, dark } = window.__nookTab;
const label = document.getElementById('label'), many = document.getElementById('many');
document.documentElement.classList.toggle('dark', dark);
label.textContent = title;
if (color) label.className = 'group g-' + color;
else {
  const badge = Object.assign(document.createElement('span'), { className: 'badge', textContent: letter });
  const img = Object.assign(new Image(), { alt: '', src: icon, onerror: () => img.replaceWith(badge) });
  label.before(icon ? img : badge);
}
many.textContent = count;
many.hidden = count < 2;
// From Nook: it's over another window's tabs, which show it themselves.
function within(on) { document.documentElement.classList.toggle('within', on); }

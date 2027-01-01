// Filled in by setup.rs: { uninstalling, version, was (the version that's installed, if any), older (this one is), folder, glass, data }.
const STATE = /*STATE*/{};
const tell = (m) => window.ipc.postMessage(m);
const show = (title, about, go) => { $('title').textContent = title; $('about').textContent = about; $('go').textContent = go; };
const { uninstalling, version, was } = STATE;
let next = 'go';

document.documentElement.classList.toggle('glass', STATE.glass);
// The doorway's lamp: on is a Nook that's installed.
const lamp = (how) => { document.body.dataset.lamp = how; };
const before = uninstalling ? 'on' : was ? 'low' : 'off';
lamp(before);
folder(STATE.folder);
if (uninstalling) show('Uninstall Nook?', 'It closes if it’s open. Your bookmarks, history and passwords stay on this computer, in case you come back.', 'Uninstall');
else if (!was) show('Install Nook', 'A small, quiet web browser. This takes a few seconds.', 'Install');
else if (was === version) show('Install Nook again', `You have Nook ${was} already. This puts in a fresh copy, and your tabs, bookmarks and settings stay.`, 'Install again');
else if (STATE.older) show(`Go back to Nook ${version}`, `You have Nook ${was}, which is newer. Your tabs, bookmarks and settings stay.`, 'Go back');
else show('Update Nook', `From ${was} to ${version}. Your tabs, bookmarks and settings stay.`, 'Update');
$('options').hidden = uninstalling || !!was;
$('keep').hidden = !uninstalling;

// Called by setup.rs: the folder picked, and how it went.
function folder(path) {
  // A long one goes on below after a \, not inside a name.
  $('folder').replaceChildren(...path.split(/(?<=\\)/).flatMap((part) => [part, el('wbr')]));
}
function done(result) {
  document.body.classList.remove('busy');
  for (const b of document.querySelectorAll('main :is(button, input)')) b.disabled = false;
  if (result.error) {
    $('about').textContent = result.error;
    $('about').className = 'bad';
    $('go').textContent = 'Try again';
    lamp(before);
  } else {
    document.body.classList.add('done');
    lamp(uninstalling ? 'off' : 'on');
    $('options').hidden = $('keep').hidden = true;
    $('about').className = '';
    next = uninstalling || result.open ? 'close' : 'open';
    if (uninstalling) show('Nook is uninstalled', `Your bookmarks, history and passwords are still in ${STATE.data}.`, 'Close');
    else if (result.open) show('Nook is ready', `You have it open, so ${version} starts the next time you open it.`, 'Done');
    else show('Nook is ready', `Version ${version} is installed.`, 'Open Nook');
  }
  $('go').focus();
}

$('go').addEventListener('click', () => {
  if (next !== 'go') return tell(next);
  document.body.classList.add('busy');
  lamp('low');
  for (const b of document.querySelectorAll('main :is(button, input)')) b.disabled = true;
  $('go').textContent = uninstalling ? 'Uninstalling…' : 'Installing…';
  tell('go:' + ($('desktop').checked && !$('options').hidden ? 'desktop' : ''));
});
$('change').addEventListener('click', () => tell('folder'));
for (const id of ['close', 'keep']) $(id).addEventListener('click', () => tell('close'));
addEventListener('keydown', (e) => { if (e.key === 'Escape') tell('close'); });
addEventListener('contextmenu', (e) => e.preventDefault());
// There's no title bar: it moves by anything that isn't a control.
addEventListener('mousedown', (e) => { if (e.button === 0 && !e.target.closest('button, label')) { e.preventDefault(); tell('drag'); } });
$('go').focus({ focusVisible: false });
tell('ready');

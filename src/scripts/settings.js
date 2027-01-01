// Filled in by pages.rs: { settings, engines: [{ id, name, logo }], webrtc: [{ id, name }], dns: [{ id, name, policy }],
// started: { webrtc, dns } (what the engine runs with), windows, folder, program, version }.
const STATE = /*STATE*/{};

// Search engines: each one's logo (built into Nook, see pages.rs), and Brave's picker dialog.
const engineOf = (id) => STATE.engines.find((e) => e.id === id) || STATE.engines[0];
const badge = (id) => el('img', { className: 'logo', src: engineOf(id).logo || '', alt: '' });
const engineName = (id) => engineOf(id).name;
function showEngines() {
  for (const key of ['search', 'search_private']) {
    const id = STATE.settings[key];
    $('current-' + key).replaceChildren(badge(id), engineName(id));
  }
}
showEngines();
let pickingFor = 'search';
for (const engine of STATE.engines) {
  const text = el('div', {}, engine.name);
  if (engine.id === 'duckduckgo') text.append(el('p', { textContent: 'Private search that doesn’t track you. Nook’s default.' }));
  const choice = el('label', { className: 'choice' + (engine.id === 'duckduckgo' ? ' rec' : '') }, badge(engine.id), text);
  if (engine.id === 'duckduckgo') choice.append(el('span', { className: 'pill', textContent: 'Recommended' }));
  choice.append(el('input', { type: 'radio', name: 'engine', value: engine.id }));
  $('choices').append(choice);
}
for (const button of document.querySelectorAll('button.change[data-key]')) {
  button.addEventListener('click', () => {
    pickingFor = button.dataset.key;
    $('engines-for').textContent = pickingFor === 'search' ? 'Used in the address bar and on the start page of normal windows.' : 'Used in private windows.';
    const current = $('choices').querySelector(`input[value="${STATE.settings[pickingFor]}"]`);
    current.checked = true;
    $('engines').showModal();
    current.focus();
  });
}
// Cancel isn't a submit button, so Enter on a choice means "Set as default".
$('engines-cancel').addEventListener('click', () => $('engines').close());
$('engines').querySelector('form').addEventListener('submit', (e) => {
  const picked = $('choices').querySelector('input:checked');
  if (e.submitter?.value !== 'set' || !picked) return;
  STATE.settings[pickingFor] = picked.value;
  send('set:' + pickingFor + '=' + picked.value);
  showEngines();
});
// Search shortcuts: [shortcut, name, address with %s], checked here as Nook checks them (store::search_keys), saved whole.
let keys = STATE.settings.search_keys, editing = null; // the one in the dialog, or null for a new one
function drawKeys() {
  $('keys').replaceChildren(...keys.map((k) => {
    const edit = el('button', { type: 'button', className: 'icon', title: 'Edit', ariaLabel: 'Edit ' + k[1] });
    edit.innerHTML = '<svg viewBox="0 0 16 16"><path d="M3 13l.6-2.6 7-7 2 2-7 7zM9.4 4.6l2 2"/></svg>';
    edit.onclick = () => editKey(k);
    const remove = el('button', { type: 'button', className: 'icon', title: 'Remove', ariaLabel: 'Remove ' + k[1] });
    remove.innerHTML = '<svg viewBox="0 0 16 16"><path d="m4.5 4.5 7 7m0-7-7 7"/></svg>';
    remove.onclick = () => { saveKeys(keys.filter((x) => x !== k)); $('key-add').focus(); };
    return el('li', {}, el('code', { textContent: k[0] }), el('span', { className: 'name', textContent: k[1] }), edit, remove);
  }));
}
function saveKeys(list) {
  keys = list;
  send('set:search_keys=' + JSON.stringify(keys));
  drawKeys();
}
function editKey(k) {
  editing = k;
  [$('key-key').value, $('key-name').value, $('key-url').value] = k || ['', '', ''];
  $('key-bad').hidden = true;
  $('key-edit').showModal();
}
$('key-add').addEventListener('click', () => editKey(null));
$('key-cancel').addEventListener('click', () => $('key-edit').close());
$('key-edit').querySelector('form').addEventListener('submit', (e) => {
  const key = $('key-key').value.trim().toLowerCase(), name = $('key-name').value.trim(), address = $('key-url').value.trim();
  const bad = !name ? ['key-name', 'Give it a name.']
    : !key || /\s/.test(key) ? ['key-key', 'Enter a shortcut without spaces, like w.']
    : keys.some((k) => k !== editing && k[0] === key) ? ['key-key', 'Another one has this shortcut already.']
    : !/^https?:\/\/[^\/?#\s]+\S*$/i.test(address) || !address.includes('%s') ? ['key-url', 'Enter a full address with %s in it, like https://example.com/search?q=%s']
    : !editing && keys.length >= 100 ? ['key-name', 'That’s the most there can be: 100.'] : null;
  if (bad) {
    e.preventDefault();
    $('key-bad').textContent = bad[1];
    $('key-bad').hidden = false;
    return $(bad[0]).focus();
  }
  const made = [key, name, address.replace(/^https?/i, (s) => s.toLowerCase())];
  saveKeys(editing ? keys.map((k) => k === editing ? made : k) : [...keys, made]);
});
drawKeys();
for (const key of ['restore', 'amp', 'debounce', 'one_language', 'dnt', 'gpc', 'clean_links', 'search_suggest', 'save_passwords', 'memory_saver', 'heavy_tabs', 'download_ask', 'download_show', 'js_optimize', 'blocked_count', 'block_scripts', 'fingerprinting', 'forget_sites', 'home_button', 'tab_search_button', 'tab_pictures', 'tab_slide', 'sidebar_glass', 'toolbar_glass', 'translate_offer', 'accent_space', 'ai_bookmarks', 'ai_history']) {
  $(key).checked = STATE.settings[key];
  $(key).addEventListener('change', () => send('set:' + key + '=' + ($(key).checked ? 1 : 0)));
}
// The accent colour: the ones in accent.css, by name.
for (const value of STATE.colors) {
  const title = value[0].toUpperCase() + value.slice(1);
  const swatch = el('input', { type: 'radio', name: 'accent', value, title, ariaLabel: title, checked: value === STATE.settings.accent, onchange: () => send('set:accent=' + value) });
  swatch.dataset.accent = value;
  $('accents').append(swatch);
}
// Keyboard shortcuts (keys.rs): STATE.shortcuts is [command, name, its own keys], `own` the ones you changed: command -> keys,
// "" for none. Written as js/shortcuts.js reads them, "ctrl+shift+t".
let own = STATE.settings.keys, recording = null;
const isMac = STATE.os === 'macos';
const keysOf = (cmd) => cmd in own ? [own[cmd]].filter(Boolean) : STATE.shortcuts.find((k) => k[0] === cmd)[2].filter((c) => !Object.values(own).includes(c));
function keyLabel(combo) {
  let out = '', rest = combo;
  for (const [part, name, sign] of [['ctrl+', 'Ctrl+', '⌘'], ['alt+', 'Alt+', '⌥'], ['shift+', 'Shift+', '⇧']]) {
    if (rest.startsWith(part)) { out += isMac ? sign : name; rest = rest.slice(part.length); }
  }
  return out + ({ arrowleft: '←', arrowright: '→', tab: 'Tab', '-': '−' }[rest] ?? rest.toUpperCase());
}
// What keys.rs's valid() takes: Ctrl or Alt with one character, a function key, or keys Nook has anyway.
function usable(combo) {
  if (STATE.shortcuts.some((k) => k[2].includes(combo))) return true;
  const [, ctrl, alt, shift, key] = combo.match(/^(ctrl\+)?(alt\+)?(shift\+)?(.+)$/s);
  if (/^f([1-9]|10|12)$/.test(key)) return !(alt && key === 'f4');
  return [...key].length === 1 && key.trim() !== '' && !ctrl !== !alt && !(ctrl && (/[acvxyz]/.test(key) || (!shift && /[1-9]/.test(key))));
}
function drawShortcuts(focus) {
  $('shortcut-list').replaceChildren(...STATE.shortcuts.map(([cmd, name]) => {
    const keys = keysOf(cmd).map(keyLabel), is = keys[0] || 'None';
    const button = el('button', { type: 'button', className: 'keys', textContent: is, title: keys.length > 1 ? 'Also ' + keys.slice(1).join(' and ') : '', ariaLabel: name + ': ' + is + '. Change', onclick: () => record(cmd, name, button) });
    button.dataset.cmd = cmd;
    const row = el('div', { className: 'row' }, el('div', { textContent: name }), button);
    if (cmd in own) {
      const reset = el('button', { type: 'button', className: 'icon', title: 'Reset', ariaLabel: 'Reset ' + name, onclick: () => {
        const { [cmd]: _, ...rest } = own;
        const back = STATE.shortcuts.find((k) => k[0] === cmd)[2].find((c) => Object.values(rest).includes(c));
        if (back) return problem(keyLabel(back) + ' is for “' + STATE.shortcuts.find((k) => rest[k[0]] === back)[1] + '” now. Reset that one first.');
        change(rest, cmd);
      } });
      reset.innerHTML = '<svg viewBox="0 0 16 16"><path d="M3.5 8a4.5 4.5 0 1 0 1.4-3.2M3.5 2.8v2.7h2.7"/></svg>';
      button.before(reset);
    }
    return row;
  }));
  $('shortcuts-reset').hidden = !Object.keys(own).length;
  const say = (id, cmd, text) => { const [k] = keysOf(cmd); $(id).textContent = k ? keyLabel(k) + text : ''; };
  say('bar-keys', 'marks-bar', ' shows or hides it. ');
  say('ts-keys', 'tabsearch', ' works either way.');
  if (focus) $('shortcut-list').querySelector(`[data-cmd="${focus}"]`).focus();
}
const problem = (text) => { $('shortcut-bad').textContent = text; };
function change(next, focus) {
  own = next;
  send('set:keys=' + JSON.stringify(own));
  problem('');
  drawShortcuts(focus);
}
function record(cmd, name, button) {
  stopRecording();
  problem('');
  recording = { cmd, name, button };
  window.__nookRecording = true; // js/shortcuts.js lets the keys through
  button.classList.add('on');
  button.textContent = 'Press the keys…';
  button.addEventListener('blur', stopRecording, { once: true });
}
function stopRecording() {
  if (!recording) return;
  recording = null;
  window.__nookRecording = false;
  drawShortcuts();
}
addEventListener('keydown', (e) => {
  if (!recording || ['Control', 'Shift', 'Alt', 'Meta', 'AltGraph'].includes(e.key)) return;
  const { cmd, name } = recording, mods = e.ctrlKey || e.metaKey || e.altKey;
  if (e.key === 'Tab' && !mods) return stopRecording();
  e.preventDefault();
  e.stopImmediatePropagation();
  if (e.key === 'Escape') { stopRecording(); return drawShortcuts(cmd); }
  stopRecording();
  if ((e.key === 'Backspace' || e.key === 'Delete') && !mods) return change({ ...own, [cmd]: '' }, cmd);
  const key = e.altKey && /^Key/.test(e.code) ? e.code.slice(3).toLowerCase() : e.key.toLowerCase(); // as js/shortcuts.js
  const combo = (e.ctrlKey || e.metaKey ? 'ctrl+' : '') + (e.altKey ? 'alt+' : '') + (e.shiftKey ? 'shift+' : '') + key;
  const taken = STATE.shortcuts.find((k) => k[0] !== cmd && keysOf(k[0]).includes(combo));
  drawShortcuts(cmd);
  if (!usable(combo)) return problem('Those keys can’t be used. Press ' + (isMac ? '⌘ or ⌥' : 'Ctrl or Alt') + ' with a letter or a sign, or a key like F8. Keys that edit text, like ' + keyLabel('ctrl+c') + ', stay as they are.');
  if (taken) return problem(keyLabel(combo) + ' is for “' + taken[1] + '” already. Give that one other keys first.');
  change({ ...own, [cmd]: combo }, cmd);
}, true);
$('shortcuts-reset').addEventListener('click', () => { change({}); $('shortcut-list').querySelector('button').focus(); });
if (!isMac) $('shortcuts-note').append(' Ctrl+1 to Ctrl+9 go to a tab and F11 is full screen: these stay.');
drawShortcuts();
// Rows for what only Windows' engine can do.
if (!STATE.windows) for (const row of document.querySelectorAll('[data-os="windows"]')) row.hidden = true;
if (isMac) $('proxy-row').hidden = true; // shortcut: its engine takes one from macOS 14 on, untried
if (!STATE.windows) for (const gone of document.querySelectorAll('#extensions, .side a[href="#extensions"]')) gone.remove();
for (const option of STATE.webrtc) $('webrtc').append(el('option', { value: option.id, textContent: option.name }));
// Logos show in the dropdown (see dropdown()); OS default and custom get drawn icons.
const glyph = (d) => 'data:image/svg+xml,' + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#8b8496" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">${d}</svg>`);
$('dns').options[0].dataset.logo = $('translate_to').options[0].dataset.logo = glyph('<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/>');
$('dns').options[1].dataset.logo = $('pack-add').options[0].dataset.logo = glyph('<circle cx="12" cy="12" r="9"/><path d="M12 8v8M8 12h8"/>');
for (const option of STATE.dns) {
  const o = el('option', { value: option.id, textContent: option.name });
  o.dataset.logo = option.logo || '';
  $('dns').append(o);
}
// A language's flag, with an edge, so a white one shows on a light page.
const flag = (code) => STATE.flags[code] ? 'data:image/svg+xml,' + encodeURIComponent(STATE.flags[code].replace('</svg>', '<circle cx="256" cy="256" r="244" fill="none" stroke="#808080" stroke-opacity=".4" stroke-width="24"/></svg>')) : glyph('<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3.5 3.5 3.5 14.5 0 18-3.5-3.5-3.5-14.5 0-18z"/>');
const language = (value, textContent) => {
  const o = el('option', { value, textContent });
  o.dataset.logo = flag(value);
  return o;
};
for (const [code, name] of STATE.languages) $('translate_to').append(language(code, name));
for (const [value, textContent] of STATE.services) $('translate_with').append(el('option', { value, textContent }));
for (const key of ['history_days', 'webrtc', 'dns', 'proxy', 'sleep_minutes', 'cookies', 'theme', 'tab_layout', 'bookmarks_bar', 'page_zoom', 'translate_to', 'translate_with']) {
  $(key).value = String(STATE.settings[key]);
  $(key).addEventListener('change', () => {
    if (key === 'proxy' && $(key).value === 'nook' && STATE.started.proxy !== 'nook') return send('tor:on'); // gets Tor first, then restarts
    if (key === 'proxy') send('tor:cancel'); // another choice while it's on its way
    if ($(key).value === String(STATE.settings[key])) return notes();
    STATE.settings[key] = typeof STATE.settings[key] === 'number' ? +$(key).value : $(key).value;
    send('set:' + key + '=' + $(key).value);
    notes();
  });
}
// The engine reads the WebRTC policy and secure DNS only when it starts; the policy link follows the provider.
function notes() {
  const started = STATE.started || {};
  $('webrtc-restart').hidden = $('webrtc').value === (started.webrtc ?? $('webrtc').value);
  const custom = $('dns').value === 'custom';
  const differs = $('dns').value !== (started.dns ?? $('dns').value) || (custom && STATE.settings.dns_custom !== started.dns_custom);
  $('dns-restart').hidden = !differs || (custom && !STATE.settings.dns_custom);
  $('cookies-restart').hidden = !STATE.windows || $('cookies').value === (started.cookies ?? $('cookies').value);
  $('safe-restart').hidden = STATE.settings.safe_browsing === (started.safe_browsing ?? STATE.settings.safe_browsing);
  $('jit-restart').hidden = $('js_optimize').checked === (started.js_optimize ?? $('js_optimize').checked);
  $('dns-custom-box').hidden = !custom;
  if (!custom) $('dns-bad').hidden = true;
  const mine = $('proxy').value === 'custom', proxied = $('proxy').value !== 'off' && (!mine || STATE.settings.proxy_custom);
  $('proxy-restart').hidden = (mine && !proxied) || ($('proxy').value === (started.proxy ?? $('proxy').value) && (!mine || STATE.settings.proxy_custom === started.proxy_custom));
  $('proxy-custom-box').hidden = !mine;
  const provider = STATE.dns.find((d) => d.id === $('dns').value);
  $('dns-policy-line').hidden = !provider;
  if (provider) $('dns-policy').href = provider.policy;
}
// An address of your own, for a select's "custom": checked here as Nook checks it, saved when you leave the field or press Enter.
function ownAddress(id, good) {
  const field = $(id + '-custom'), key = id + '_custom';
  field.value = STATE.settings[key] || '';
  field.addEventListener('change', () => {
    const url = field.value.trim().replace(/^\w+:/, (scheme) => scheme.toLowerCase()), ok = good(url);
    $(id + '-bad').hidden = ok || !url;
    field.setAttribute('aria-invalid', String(!ok && !!url));
    if (!ok) return;
    STATE.settings[key] = url;
    send('set:' + key + '=' + url);
    notes();
  });
  $(id).addEventListener('change', () => { if ($(id).value === 'custom') field.focus(); });
}
ownAddress('dns', (url) => /^https:\/\/[^\/\s]/.test(url) && url.length <= 500 && !/[\s\x00-\x1f]/.test(url));
// "Hide my IP" (tor.rs): how far it is, or why it didn't work.
window.__nookTor = (t) => {
  $('tor-note').textContent = t.error || { getting: 'Downloading Tor, ' + t.percent + '%. Nook then restarts.', connecting: 'Connecting to Tor, ' + t.percent + '%.', on: t.ip ? 'On: sites see other addresses, like ' + t.ip + '.' : 'On.' }[t.state] || '';
  if (t.state || $('proxy').value !== 'nook' || STATE.settings.proxy === 'nook') return;
  $('proxy').value = STATE.settings.proxy; // it didn't come, or you cancelled it
  $('proxy').dispatchEvent(new Event('change'));
};
if (STATE.started.tor) window.__nookTor(STATE.started.tor);
else $('proxy').querySelector('[value="nook"]').remove();
ownAddress('proxy', (url) => /^(socks5|http):\/\/([\w.-]+|\[[\da-f:.]+\]):[1-9]\d{0,4}$/i.test(url) && url.length <= 300 && URL.canParse(url.replace('socks5', 'http')));

// Translation: what each service gets and needs. Your key goes to the system's keystore; Nook only says there is one.
let savedKeys = [], keysKept = true;
function drawService() {
  const id = $('translate_with').value, has = savedKeys.includes(id);
  $('translate-note').textContent = {
    google: 'Free, with no account. A page’s text is sent to Google when you translate it, but not its address or who you are signed in as.',
    deepl: 'A page’s text is sent to DeepL when you translate it. Needs your own key, which DeepL gives out free for 500,000 letters a month.',
    libre: 'Open source. A page’s text is sent to the server you choose, which can be your own computer. Some servers need a key.',
    local: 'Nothing is sent anywhere: Firefox’s translator runs in Nook. Each language is downloaded once, from Mozilla. Slower than the others, and it uses about 400 MB of memory while it works.',
  }[id];
  $('translate-server-box').hidden = id !== 'libre';
  $('translate-key-box').hidden = id === 'google' || id === 'local';
  drawPacks();
  $('translate-key').placeholder = has ? (keysKept ? 'Key saved. Type a new one to replace it' : 'Key kept until Nook closes: no keyring to save it in') : id === 'deepl' ? 'Your DeepL API key' : 'Key, if the server needs one';
  $('translate-key').ariaLabel = id === 'deepl' ? 'DeepL API key' : 'LibreTranslate key';
  $('translate-key-remove').hidden = !has;
}
$('translate_with').addEventListener('change', () => { $('translate-key').value = ''; drawService(); send('packs'); });
$('translate-server').value = STATE.settings.translate_server || '';
$('translate-server').addEventListener('change', () => {
  const url = $('translate-server').value.trim();
  const ok = !url || (/^(https:\/\/[^\/\s]|http:\/\/(localhost|127\.0\.0\.1)([:\/]|$))/.test(url) && url.length <= 500 && !/\s/.test(url));
  $('translate-server-bad').hidden = ok;
  $('translate-server').setAttribute('aria-invalid', String(!ok));
  if (ok) send('set:translate_server=' + url);
});
$('translate-key').addEventListener('change', () => {
  const key = $('translate-key').value.trim();
  if (key) send('translate-keys:' + $('translate_with').value + '=' + key);
});
$('translate-key-remove').addEventListener('click', () => { send('translate-keys:' + $('translate_with').value + '='); $('translate-key').focus(); });
window.__nookKeys = (ids, kept) => {
  if (ids.join() !== savedKeys.join() || kept !== keysKept) $('translate-key').value = '';
  savedKeys = ids;
  keysKept = kept;
  drawService();
};
// Languages for translating on this computer (packs.rs): { have: [[pack, name, size, code]], total, more: [[code, name, size]],
// ready, without: the language you translate to, if it can't be done here, busy: [names, percent] or null, error }.
let packs = null;
function drawPacks() {
  const local = $('translate_with').value === 'local';
  $('packs-row').hidden = !packs || !(local || packs.have.length || packs.busy);
  if (!packs) return;
  const { have, more, busy, error, ready, without } = packs;
  $('packs-note').textContent = (have.length ? packs.total + ' used. ' : '') + (without ? 'Pages can’t be translated to ' + without + ' on your computer yet. Pick another service for that.' : 'Every language is translated through English, so other pairs, like French to Vietnamese, take two downloads.');
  $('packs-box').hidden = !have.length && !busy && !error;
  $('packs-bad').hidden = !error;
  $('packs-bad').textContent = error;
  $('pack-busy').hidden = !busy;
  if (busy) {
    $('pack-busy-text').textContent = 'Downloading ' + busy[0] + ': ' + busy[1] + '%';
    $('pack-bar').ariaValueNow = busy[1];
    $('pack-bar').firstElementChild.style.width = busy[1] + '%';
  }
  // Only when they changed: progress comes often, and would take the focus away or change an open list.
  const add = $('pack-add'), options = JSON.stringify(more), rows = JSON.stringify(have);
  $('pack-add-pick')?.toggleAttribute('hidden', !local || !ready || !more.length);
  if (add.dataset.shown !== options) {
    add.dataset.shown = options;
    add.replaceChildren(add.options[0], ...more.map(([value, name, size]) => language(value, name + ' (' + size + ')')));
    add.value = '';
    add.dispatchEvent(new Event('change'));
  }
  if ($('packs').dataset.shown === rows) return;
  $('packs').dataset.shown = rows;
  $('packs').replaceChildren(...have.map(([pack, name, size, code]) => {
    const remove = el('button', { type: 'button', className: 'change', textContent: 'Remove', ariaLabel: 'Remove ' + name });
    remove.addEventListener('click', () => { send('pack-remove:' + pack); ($('pack-add-pick') || remove).focus(); });
    return el('li', {}, el('img', { className: 'logo', src: flag(code), alt: '' }), el('span', { textContent: name }), el('span', { className: 'size', textContent: size }), remove);
  }));
}
$('pack-add').addEventListener('change', (e) => {
  if (!e.target.value) return;
  send('pack-add:' + e.target.value);
  e.target.value = '';
  e.target.dispatchEvent(new Event('change'));
});
$('pack-cancel').addEventListener('click', () => send('pack-cancel'));
$('translate_to').addEventListener('change', () => send('packs'));
window.__nookPacks = (state) => { packs = state; drawPacks(); };
drawService();
send('translate-keys');
send('packs');

// Memory saver: its choices only matter while it's on. The sites list is checked here as Nook checks it
// (store::valid_site) and saved whole.
const saver = () => { $('sleep-row').hidden = $('keep-row').hidden = !$('memory_saver').checked; };
$('memory_saver').addEventListener('change', saver);
let keep = STATE.settings.keep_active || [];
function site(typed) {
  let h = typed.trim().toLowerCase().replace(/^[a-z][a-z0-9+.-]*:\/\//, '').split(/[\/?#:]/)[0].replace(/^\*\./, '').replace(/^www\./, '');
  const label = /^(?!-)[a-z0-9-]{1,63}(?<!-)$/;
  return h.length <= 253 && (h.includes('.') || h === 'localhost') && h.split('.').every((l) => label.test(l)) ? h : null;
}
function drawKeep() {
  $('keep-list').replaceChildren(...keep.map((s) => {
    const remove = el('button', { type: 'button', className: 'icon', title: 'Remove', ariaLabel: 'Stop keeping ' + s + ' active' });
    remove.innerHTML = '<svg viewBox="0 0 16 16"><path d="m4.5 4.5 7 7m0-7-7 7"/></svg>';
    remove.onclick = () => { keep = keep.filter((k) => k !== s); send('set:keep_active=' + keep.join(',')); drawKeep(); $('keep-input').focus(); };
    return el('li', {}, el('span', { textContent: s }), remove);
  }));
}
$('keep-add').addEventListener('submit', (e) => {
  e.preventDefault();
  const s = site($('keep-input').value);
  $('keep-bad').hidden = !!s || !$('keep-input').value.trim();
  $('keep-input').setAttribute('aria-invalid', String(!s && !!$('keep-input').value.trim()));
  if (!s) return;
  if (!keep.includes(s)) keep = [...keep, s].slice(0, 100);
  send('set:keep_active=' + keep.join(','));
  $('keep-input').value = '';
  drawKeep();
});
drawKeep();
saver();
// Shields. Trackers & ads blocking is two settings in Nook (block_ads, aggressive), one choice here.
const TRACKERS = { aggressive: 'Also blocks ads and trackers on a site’s own domains, which can break a few sites.', standard: 'Blocks ads and trackers from other companies on every site.', off: 'Nothing is blocked.' };
$('trackers').value = !STATE.settings.block_ads ? 'off' : STATE.settings.aggressive ? 'aggressive' : 'standard';
const trackersNote = () => { $('trackers-note').textContent = TRACKERS[$('trackers').value]; };
$('trackers').addEventListener('change', () => { send('set:trackers=' + $('trackers').value); trackersNote(); });
trackersNote();
// Cookies: macOS's engine decides on its own; Windows' can't block all of them.
$('cookies-row').hidden = STATE.os === 'macos';
// macOS's engine gives Nook no pictures of tabs (platform::snapshot), so its cards never have one, nor its sidebar and toolbar glass.
for (const id of ['tab_pictures', 'sidebar_glass', 'toolbar_glass']) $(id).closest('.row').hidden = STATE.os === 'macos';
if (STATE.windows) $('cookies').querySelector('[value=all]').remove();
// Content filtering: a switch per list (store::FILTERS), saved as the whole set.
let filters = STATE.settings.filters || [];
for (const f of STATE.filters || []) {
  const box = el('input', { type: 'checkbox', className: 'switch', role: 'switch', checked: filters.includes(f.id) });
  box.addEventListener('change', () => {
    filters = box.checked ? [...filters, f.id] : filters.filter((id) => id !== f.id);
    send('set:filters=' + filters.join(','));
  });
  const row = el('label', { className: 'row' }, el('div', {}, f.name, el('p', { textContent: f.about })), box);
  $(f.regional ? 'filters-regional' : 'filters-main').append(row);
}

// Security. Safe Browsing (SmartScreen) and the JavaScript optimizer are engine switches, read when it starts.
for (const radio of document.querySelectorAll('[name=safe_browsing]')) {
  radio.checked = radio.value === (STATE.settings.safe_browsing ? '1' : '0');
  radio.addEventListener('change', () => { STATE.settings.safe_browsing = radio.value === '1'; send('set:safe_browsing=' + radio.value); notes(); });
}
$('js_optimize').addEventListener('change', notes);
// Secure connections: the switch, and which sites it warns about (kept while it's off, for turning it back on).
const secureMode = () => $('secure-on').checked ? document.querySelector('[name=secure]:checked').value : 'off';
function drawSecure() { for (const radio of document.querySelectorAll('[name=secure]')) radio.disabled = !$('secure-on').checked; }
$('secure-on').checked = STATE.settings.secure_connections !== 'off';
document.querySelector(`[name=secure][value=${STATE.settings.secure_connections === 'all' ? 'all' : 'public'}]`).checked = true;
$('secure-on').addEventListener('change', () => { send('set:secure_connections=' + secureMode()); drawSecure(); });
for (const radio of document.querySelectorAll('[name=secure]')) radio.addEventListener('change', () => send('set:secure_connections=' + secureMode()));
drawSecure();
// Windows and macOS have a certificate manager to open; macOS's engine has no switch for its JavaScript optimizer.
$('certificates').hidden = STATE.os === 'linux';
$('jit-row').hidden = STATE.os === 'macos';
$('certificates').addEventListener('click', () => send('certificates'));
// Downloads: Change opens the system's folder picker, and Nook answers with the folder chosen.
$('download-place').textContent = STATE.download_place || '';
$('download-change').addEventListener('click', () => send('download-dir'));
window.__nookDownloadDir = (dir) => { $('download-place').textContent = dir; };
notes();

// Default browser (default.rs): Nook answers with "yes", "no" or "missing". Windows and macOS ask you in a window of their
// own, so it's asked again when you come back here, and for two minutes after the click.
let defaultTimer, defaultAsked = false;
const DEFAULT = {
  yes: 'Links you click in other apps open in Nook.',
  no: 'Links you click in other apps open in another browser.',
  missing: 'Your system doesn’t know this copy of Nook. Install it from the .deb file first.',
};
window.__nookDefault = (now) => {
  $('default-row').hidden = false;
  $('default-note').textContent = now === 'no' && defaultAsked && STATE.windows ? 'In the Windows settings that opened, pick Nook and choose “Set default”. Windows lets only you do this step.' : DEFAULT[now];
  $('default-btn').hidden = now !== 'no';
  if (now === 'yes') clearInterval(defaultTimer);
};
$('default-btn').addEventListener('click', () => {
  defaultAsked = true;
  send('make-default');
  clearInterval(defaultTimer);
  let left = 60;
  defaultTimer = setInterval(() => { if (left--) send('default-browser'); else clearInterval(defaultTimer); }, 2000);
});
addEventListener('focus', () => send('default-browser'));
send('default-browser');

// AI assistants (mcp.rs): the switch, and what their apps need to start Nook. (Its section has the id "ai".)
const drawAi = () => { for (const row of document.querySelectorAll('[data-ai]')) row.hidden = !$('ai-on').checked; };
$('ai-on').checked = STATE.settings.ai;
$('ai-on').addEventListener('change', () => {
  send('set:ai=' + ($('ai-on').checked ? 1 : 0));
  drawAi();
});
drawAi();
for (const [id, text] of [
  ['ai-command', `claude mcp add nook -- "${STATE.program}" mcp`],
  ['ai-config', JSON.stringify({ mcpServers: { nook: { command: STATE.program, args: ['mcp'] } } })],
]) {
  $(id).textContent = text;
  $(id + '-copy').addEventListener('click', (e) => {
    // In the click itself: the page isn't a secure context everywhere, so navigator.clipboard may be missing.
    const area = el('textarea', { value: text, style: 'position:fixed;opacity:0' });
    document.body.append(area);
    area.select();
    document.execCommand('copy');
    area.remove();
    e.target.textContent = 'Copied';
    setTimeout(() => { e.target.textContent = 'Copy'; }, 1500);
  });
}
window.__nookAiFolder = (dir) => {
  $('ai-folder').textContent = dir || 'No folder chosen: it can’t upload anything.';
  $('ai-folder-change').textContent = dir ? 'Change' : 'Choose';
  $('ai-folder-remove').hidden = !dir;
};
window.__nookAiFolder(STATE.settings.ai_folder);
$('ai-folder-change').addEventListener('click', () => send('ai-folder'));
$('ai-folder-remove').addEventListener('click', () => { send('ai-folder:none'); $('ai-folder-change').focus(); });
$('ai-forget').addEventListener('click', () => send('ai-forget'));
window.__nookForgot = (ok) => { $('ai-forget-note').textContent = ok ? 'Forgotten.' : 'It’s in use. Close the AI app, then try again.'; };

$('folder').textContent = STATE.folder || '';
$('import-link').href = location.href.replace(/settings\/?.*$/, 'welcome/#import');
$('version').textContent = 'Version ' + (STATE.version || '');
// Updates (update.rs): Nook pushes each change here.
const UPDATE = {
  idle: ['', 'Check for updates', 'check-update'],
  checking: ['Checking for updates…'],
  current: ['Nook is up to date', 'Check again', 'check-update'],
  available: ['Version {v} is available', 'Update', 'install-update'],
  downloading: ['Downloading version {v}…'],
  ready: ['Version {v} is ready. Relaunch to finish updating.', 'Relaunch', 'relaunch'],
  failed: ['{e}', 'Try again', 'check-update'],
};
window.__nookUpdate = (u) => {
  const [text, label, cmd] = UPDATE[u.state] || UPDATE.idle;
  const line = $('update');
  line.textContent = text.replace('{v}', u.version || '').replace('{e}', u.error || '');
  line.classList.toggle('bad', u.state === 'failed');
  if (u.page) line.append(' ', el('a', { href: u.page, target: '_blank', textContent: 'Get it from the release page' }), '.');
  line.hidden = !line.textContent;
  $('update-btn').hidden = !label;
  $('update-btn').textContent = label || '';
  $('update-btn').dataset.cmd = cmd || '';
};
$('update-btn').addEventListener('click', () => send($('update-btn').dataset.cmd));
window.__nookUpdate(STATE.update || {});
$('see-history').href = location.href.replace(/settings\/?.*$/, 'history/');
$('passwords-link').href = location.href.replace(/settings\/?.*$/, 'passwords/');

// The address's #section picks what shows, so the back button and links like settings#privacy work.
const sections = [...document.querySelectorAll('section')];
function route() {
  const asked = location.hash === '#clear'; // "clear history" in the address bar
  if (location.hash === '#import-profile') { // from the welcome page
    history.replaceState(null, '', '#startup');
    setTimeout(() => $('profile-import').click());
  }
  if (asked) history.replaceState(null, '', '#privacy');
  const id = sections.some((s) => s.id === location.hash.slice(1)) ? location.hash.slice(1) : 'startup';
  for (const s of sections) s.classList.toggle('on', s.id === id);
  const parent = document.getElementById(id).dataset.parent || id; // a sub-page lights up its section in the menu
  const was = document.querySelector('.side [aria-current]'), next = document.querySelector(`.side a[href="#${parent}"]`);
  if (asked) setTimeout(() => $('open-clear').click()); // once the rest of this file is in place
  if (was === next) return;
  // The highlight slides over from where it is now, even halfway.
  const from = was && was.offsetTop + new DOMMatrix(getComputedStyle(was, '::before').transform).m42;
  was?.removeAttribute('aria-current');
  next.setAttribute('aria-current', 'page');
  if (was && !matchMedia('(prefers-reduced-motion: reduce)').matches) {
    next.animate([{ transform: `translateY(${from - next.offsetTop}px)` }, { transform: 'none' }], { duration: 280, easing: 'cubic-bezier(.22, 1, .36, 1)', pseudoElement: '::before' }); // as the tabs' does
  }
}
addEventListener('hashchange', () => { $('q').value = ''; search(); route(); });
for (const a of document.querySelectorAll('.side a')) a.addEventListener('click', () => { $('q').value = ''; search(); });
route();

function search() {
  const words = $('q').value.toLowerCase().split(/\s+/).filter(Boolean);
  document.body.classList.toggle('searching', words.length > 0);
  let any = false;
  for (const s of sections) {
    let found = false;
    for (const row of s.querySelectorAll('.row, .ext')) {
      const text = (s.querySelector('h2').textContent + ' ' + row.textContent).toLowerCase();
      const match = words.every((w) => text.includes(w));
      row.classList.toggle('match', match);
      found ||= match;
    }
    s.classList.toggle('match', found);
    any ||= found;
  }
  $('none').hidden = !words.length || any;
}
$('q').addEventListener('input', search);

// Everything in one file (profile.rs). Exporting asks for a password, then where to; importing picks the file first.
let exporting = true;
function askProfile(out, name) {
  exporting = out;
  $('profile-title').textContent = out ? 'Export everything' : 'Import this profile?';
  $('profile-sub').textContent = out
    ? 'Anyone who opens this file is signed in as you, so it’s locked with a password. Nook can’t open it without that password either, so don’t lose it.'
    : `“${name}” replaces everything in this Nook: bookmarks, history, passwords, settings and the sites you’re signed in to. Nook restarts to finish. Only import a file you made yourself.`;
  $('profile-again').hidden = !out;
  $('profile-go').textContent = out ? 'Choose where to save' : 'Replace and restart';
  for (const id of ['profile-pw', 'profile-pw2']) $(id).value = '';
  profileBusy(false);
  $('profile').showModal();
}
function profileBusy(on, error) {
  for (const x of $('profile').querySelectorAll('input, button')) x.disabled = on;
  $('profile-bad').hidden = !error;
  $('profile-bad').textContent = error || '';
}
$('profile-export').addEventListener('click', () => askProfile(true));
$('profile-import').addEventListener('click', () => send('profile:pick'));
$('profile-cancel').addEventListener('click', () => $('profile').close());
$('profile').addEventListener('cancel', (e) => { if ($('profile-go').disabled) e.preventDefault(); });
$('profile').querySelector('form').addEventListener('submit', (e) => {
  e.preventDefault();
  const password = $('profile-pw').value;
  if (exporting && password !== $('profile-pw2').value) {
    profileBusy(false, 'The two passwords aren’t the same.');
    return $('profile-pw2').focus();
  }
  profileBusy(true);
  send('profile:' + (exporting ? 'export:' : 'import:') + password);
});
// Nook's answers: { picked } a file, { saved } there, { error }, or {} when you changed your mind.
window.__nookProfile = (r) => {
  if (r.picked) return askProfile(false, r.picked);
  if (!$('profile').open) return;
  profileBusy(false, r.error);
  if (r.error) return $('profile-pw').select();
  if (!r.saved) return;
  $('profile').close();
  $('profile-note').textContent = 'Saved as ' + r.saved;
};

// Delete browsing data: the dialog sends `clear-browsing:<seconds back, 0 = all>,<letters for what>`.
const boxes = [...$('clear').querySelectorAll('.check input')];
const canDelete = () => { $('delete').disabled = !boxes.some((b) => b.checked); };
for (const b of boxes) b.addEventListener('change', canDelete);
$('open-clear').addEventListener('click', () => { canDelete(); $('clear').showModal(); });
let statusTimer;
$('clear').querySelector('form').addEventListener('submit', (e) => {
  if (e.submitter?.value !== 'delete') return;
  send('clear-browsing:' + $('range').value + ',' + boxes.filter((b) => b.checked).map((b) => b.value).join(''));
  const status = $('clear-status');
  clearTimeout(statusTimer);
  status.textContent = 'Browsing data deleted';
  status.setAttribute('role', 'status');
  statusTimer = setTimeout(() => { status.textContent = 'Delete history, cookies, cache, and more'; }, 3000);
});

// Settings › Extensions. extensions.rs sends everything it shows
// (window.__nookExtensions), first when asked ("ext-list"): { list, catalog, pending, busy, error, note }. Names and texts are the extensions' own: text only, never HTML.
const PUZZLE = '<svg viewBox="0 0 24 24"><path d="M9.5 6.5v-1a2.2 2.2 0 0 1 4.4 0v1h4v4.3h.9a2.2 2.2 0 0 1 0 4.4h-.9V20h-12v-4.6h.8a2.2 2.2 0 0 0 0-4.4h-.8V6.5z"/></svg>';
const picture = (e) => {
  const box = el('span', { className: 'kind', ariaHidden: 'true' });
  if (e.icon) box.append(el('img', { src: e.icon, alt: '' })); else box.innerHTML = PUZZLE;
  return box;
};

const ICONS = {
  globe: '<circle cx="8" cy="8" r="5.5"/><path d="M2.5 8h11M8 2.5c1.6 1.6 2.3 3.5 2.3 5.5S9.6 11.9 8 13.5C6.4 11.9 5.7 10 5.7 8S6.4 4.1 8 2.5z"/>',
  shield: '<path d="M8 1.8 13 3.6v4c0 3.2-2.1 5.5-5 6.6-2.9-1.1-5-3.4-5-6.6v-4z"/><path d="m5.8 7.9 1.6 1.6 2.9-3"/>',
  key: '<circle cx="5.3" cy="10.7" r="2.8"/><path d="m7.3 8.7 5.9-5.9M10.6 5.4l2 2"/>',
  pin: '<path d="M6 2.5h4M7 2.5v4L4.5 9.5h7L9 6.5v-4M8 9.5V14"/>',
  settings: '<path d="M2.5 5h6m3 0h2m-11 6h2m3 0h6"/><circle cx="10" cy="5" r="1.5"/><circle cx="6" cy="11" r="1.5"/>',
  check: '<path d="M13 8a5 5 0 1 1-1.5-3.5M13 2.5v3h-3"/>',
  trash: '<path d="M2.5 4.5h11M6.5 7.5v4M9.5 7.5v4M3.8 4.5l.7 9h7l.7-9M6 4.5v-2h4v2"/>',
};
const drawn = (name) => `<svg viewBox="0 0 16 16" aria-hidden="true">${ICONS[name]}</svg>`;
const tool = (icon, text, onclick, more) => el('button', { className: 'icon', type: 'button', title: text, ariaLabel: text, innerHTML: drawn(icon), onclick, ...more });

// What it can do, a line each.
function abilities(e) {
  const sites = e.sites.includes('*') ? 'all websites, including what you type' : e.sites.join(', ');
  const line = (icon, text) => { const li = el('li', { innerHTML: drawn(icon) }); li.append(text); return li; };
  return [...(sites ? [line('globe', 'Read and change everything on ' + sites)] : []), ...e.access.map((t) => line('key', t))];
}
const where = (e) => e.sites.includes('*') ? 'All websites' : e.sites.length > 1 ? e.sites.length + ' websites' : e.sites[0] || 'No websites';

let asking = '', now, open = new Set();
window.__nookExtensions = (s) => {
  now = s;
  $('file').disabled = !!s.busy;
  $('error').hidden = !s.error;
  $('error').textContent = s.error || '';
  const coming = s.busy?.startsWith('store-') && !s.list.some((e) => e.key === s.busy);
  $('said').hidden = !s.note && !coming;
  $('said').textContent = s.note || (coming ? 'Getting it from the Chrome store…' : '');
  const focused = document.activeElement?.dataset?.key;
  $('mine').hidden = !s.list.length;
  $('list').replaceChildren(...s.list.map(card));
  $('more').hidden = !s.catalog.length;
  $('catalog').replaceChildren(...s.catalog.map((c) => el('div', { className: 'row' },
    el('div', {}, c.name, el('p', { textContent: c.about }), el('p', { className: 'from', textContent: 'github.com/' + c.repo })),
    keyed(el('button', { type: 'button', textContent: s.busy === c.key ? 'Getting it…' : 'Get', disabled: !!s.busy, ariaLabel: 'Get ' + c.name, onclick: () => send('ext-get:' + c.key) }), 'get ' + c.key))));
  if (focused) document.querySelector(`[data-key="${CSS.escape(focused)}"]`)?.focus();
  search(); // one that's on shows what changed too
  ask(s.pending);
};
// Redrawing keeps the focus on the same control.
function keyed(node, key) { node.dataset.key = key; return node; }

// From Google's store, which Nook only asks when you do.
function age(e) {
  const days = Math.floor((Date.now() / 1000 - e.checked) / 86400);
  const when = days < 1 ? 'today' : days === 1 ? 'yesterday' : days + ' days ago';
  return 'Chrome store · checked ' + when + (days >= 30 ? '. There may be a newer version.' : '');
}

// Added before Nook could click it, and it does nothing on its own: getting it again asks for what it needs.
const buttonless = (e) => !e.popup && e.click === undefined && !e.sites.length;

function card(e) {
  const lines = abilities(e), none = el('li', { innerHTML: drawn('shield') });
  none.append('It can’t read or change the websites you visit');
  const can = el('details', { open: open.has(e.key) },
    keyed(el('summary', {}, 'What it can do', el('span', { className: e.sites.includes('*') ? 'reach all' : 'reach', textContent: where(e) })), 'can ' + e.key),
    el('ul', {}, ...(lines.length ? lines : [none])));
  can.ontoggle = () => (can.open ? open.add(e.key) : open.delete(e.key));
  const busy = now.busy === e.key, get = () => send('ext-get:' + e.key), actions = el('div', { className: 'do' });
  const ask = e.update ? `Update to ${e.update}` : e.checked && buttonless(e) ? 'Make its button work' : '';
  if (ask) actions.append(keyed(el('button', { className: 'ask', type: 'button', textContent: busy ? 'Getting it…' : ask, onclick: get, disabled: !!now.busy, title: 'It wants to do more than before, so Nook asks first' }), 'update ' + e.key));
  if ((e.popup || e.click) && e.on) actions.append(keyed(tool('pin', 'Show in the toolbar', () => send(`ext-shown:${e.key},${e.shown ? 0 : 1}`), { ariaPressed: String(e.shown) }), 'shown ' + e.key));
  if (e.options && e.on) actions.append(keyed(tool('settings', 'Options', () => send('ext-options:' + e.key)), 'options ' + e.key));
  if (e.checked && !ask) actions.append(keyed(tool('check', busy ? 'Checking…' : 'Check for a new version', get, { disabled: !!now.busy, ariaBusy: String(busy) }), 'check ' + e.key));
  actions.append(keyed(tool('trash', 'Remove', () => remove(e)), 'remove ' + e.key));
  return el('div', { className: 'card ext' + (e.on ? '' : ' off') },
    el('div', { className: 'about' }, picture(e),
      el('div', { className: 'what' }, el('div', { className: 'name' }, el('strong', { textContent: e.name }), el('span', { textContent: e.version })), el('p', { textContent: e.about }), ...(e.checked ? [el('p', { className: 'from', textContent: age(e) })] : [])),
      keyed(el('input', { type: 'checkbox', className: 'switch', role: 'switch', checked: e.on, ariaLabel: e.name, onchange: (ev) => send(`ext-on:${e.key},${ev.target.checked ? 1 : 0}`) }), 'on ' + e.key)),
    el('div', { className: 'foot' }, can, actions));
}

// One dialog for both questions; `done` gets the answer.
let done = null;
function show(title, sub, lines, yes, answer) {
  $('ask-title').textContent = title;
  $('ask-sub').textContent = sub;
  $('ask-list').replaceChildren(...lines);
  $('ask-yes').textContent = yes;
  done = answer;
  $('ask').returnValue = '';
  if (!$('ask').open) $('ask').showModal();
}
$('ask').onclose = () => { const f = done; done = null; f?.($('ask').returnValue === 'yes'); };

function ask(p) {
  const id = p ? p.folder : '';
  if (id === asking) return;
  asking = id;
  if (!p) { done = null; $('ask').close(); return; } // answered in another tab
  const old = now.list.find((e) => e.key === p.key);
  const same = old && old.version === p.version && p.click && !old.click; // only its button is new
  const title = same ? `Add ${p.name}’s button?` : old ? `Replace ${old.name} ${old.version} with ${p.version}?` : `Add ${p.name} ${p.version}?`;
  const lines = abilities(p);
  show(title, p.wide ? 'It works on the page you’re on when you click its button. Nook can’t limit it to that page, so it will be able to:' : lines.length ? 'It will be able to:' : 'It can’t read or change the websites you visit.', lines, old && !same ? 'Replace' : 'Add', (yes) => send(yes ? 'ext-add' : 'ext-cancel'));
}
function remove(e) {
  show(`Remove ${e.name}?`, 'What it saved, such as its settings, goes too.', [], 'Remove', (yes) => { if (yes) send('ext-remove:' + e.key); });
}
if ($('extensions')) { // Windows only (settings.js)
  $('file').onclick = () => send('ext-file');
  $('browse').onclick = () => send('ext-browse');
  send('ext-list');
}

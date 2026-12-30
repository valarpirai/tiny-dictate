const { core, event } = window.__TAURI__;
const $ = (id) => document.getElementById(id);
const progress = {};
let settings = null;

/** @param {string} tag @param {string} [text] @param {Function} [onclick] @return {HTMLElement} */
function el(tag, text, onclick) {
  const node = document.createElement(tag);
  if (text !== undefined) node.textContent = text;
  if (onclick) node.onclick = onclick;
  return node;
}

/** Runs a command and shows its error, if any. @param {string} name @param {object} [args] */
async function call(name, args) {
  $('message').hidden = true;
  try {
    return await core.invoke(name, args);
  } catch (error) {
    $('message').textContent = String(error);
    $('message').hidden = false;
  }
}

/** @param {object} change fields to overwrite in the settings */
async function save(change) {
  await call('save_settings', { settings: { ...settings, ...change } });
  await loadSettings();
}

/** @param {string} tab history or settings */
function show(tab) {
  for (const s of document.querySelectorAll('section')) s.classList.toggle('active', s.id === tab);
  for (const b of document.querySelectorAll('nav button')) b.classList.toggle('active', b.dataset.tab === tab);
  if (tab === 'history') loadHistory();
  else loadSettings();
}

async function loadHistory() {
  const rows = (await call('history_list', { query: $('search').value })) || [];
  $('entries').replaceChildren(...rows.map((row) => {
    const li = el('li');
    const body = el('div');
    const where = [row.app, row.title].filter(Boolean).join(' · ');
    const when = new Date(row.time).toLocaleString();
    body.append(el('small', `${when} · ${where}${row.pasted ? '' : ' · not pasted'}`), el('p', row.text));
    li.append(
      body,
      el('button', 'Copy', () => call('copy_text', { text: row.text })),
      el('button', 'Delete', () => call('history_delete', { id: row.id }).then(loadHistory)),
    );
    return li;
  }));
  if (!rows.length) $('entries').replaceChildren(el('li', 'Nothing here yet.'));
}

/** @param {HTMLSelectElement} select @param {Array} options value and label pairs @param {string} value */
function fill(select, options, value) {
  select.replaceChildren(...options.map(([v, text]) => new Option(text, v)));
  select.value = value;
}

/** @param {object} pack a model pack @return {HTMLElement} its row */
function packRow(pack) {
  const li = el('li');
  const body = el('div');
  const status = pack.built_in ? 'built in' : pack.installed ? 'downloaded' : `${pack.size_mb} MB download`;
  body.append(el('div', pack.languages.map((l) => l[1]).join(', ')), el('small', status));
  li.append(body);
  if (pack.file in progress) {
    li.append(el('span', `${progress[pack.file]}%`));
  } else if (!pack.installed) {
    li.append(el('button', 'Download', () => download(pack)));
  } else if (!pack.built_in) {
    li.append(el('button', 'Delete', () => call('delete_model', { file: pack.file }).then(loadSettings)));
  }
  li.dataset.file = pack.file;
  return li;
}

/** @param {object} pack the model pack to fetch */
async function download(pack) {
  progress[pack.file] = 0;
  await loadSettings();
  await core.invoke('download_model', { lang: pack.languages[0][0], file: pack.file }).catch((error) => {
    $('message').textContent = String(error);
    $('message').hidden = false;
  });
  delete progress[pack.file];
  await loadSettings();
}

async function loadSettings() {
  const view = await core.invoke('view');
  settings = view.settings;
  $('access').hidden = view.accessibility;
  $('micDenied').hidden = !view.microphone_denied;
  const installed = view.packs.filter((p) => p.installed).flatMap((p) => p.languages);
  installed.sort((a, b) => a[1].localeCompare(b[1]));
  fill($('language'), installed, settings.language);
  const mics = [['', 'System default'], ...view.microphones.map((m) => [m, m])];
  if (settings.microphone && !view.microphones.includes(settings.microphone)) {
    mics.push([settings.microphone, `${settings.microphone} (not connected)`]);
  }
  fill($('microphone'), mics, settings.microphone);
  $('words').value = settings.custom_words;
  $('hotkey').textContent = settings.hotkey === 'RightOption' ? 'Right Option (tap). Click to change' : settings.hotkey;
  $('packs').replaceChildren(...view.packs.map(packRow));
}

/** Waits for a key combination and saves it. */
function captureHotkey() {
  $('hotkey').textContent = 'Press keys with Command, Control or Option. Esc cancels';
  const onKey = (e) => {
    e.preventDefault();
    if (['Meta', 'Control', 'Alt', 'Shift'].includes(e.key)) return;
    window.removeEventListener('keydown', onKey, true);
    if (e.key === 'Escape') return loadSettings();
    const mods = [e.metaKey && 'Command', e.ctrlKey && 'Control', e.altKey && 'Alt', e.shiftKey && 'Shift'];
    if (!e.metaKey && !e.ctrlKey && !e.altKey && !/^F\d+$/.test(e.code)) {
      $('message').textContent = 'A hotkey needs Command, Control or Option, or a function key.';
      $('message').hidden = false;
      return loadSettings();
    }
    save({ hotkey: [...mods.filter(Boolean), e.code].join('+') });
  };
  window.addEventListener('keydown', onKey, true);
}

for (const b of document.querySelectorAll('nav button')) b.onclick = () => show(b.dataset.tab);
$('search').oninput = loadHistory;
let armed = false;
$('clear').onclick = async () => {
  // A second click confirms.
  if (!armed) {
    armed = true;
    $('clear').textContent = 'Click again to erase';
    setTimeout(() => { armed = false; $('clear').textContent = 'Clear all'; }, 3000);
    return;
  }
  armed = false;
  $('clear').textContent = 'Clear all';
  await call('history_clear');
  loadHistory();
};
$('language').onchange = (e) => save({ language: e.target.value });
$('microphone').onchange = (e) => save({ microphone: e.target.value });
$('words').onchange = (e) => save({ custom_words: e.target.value });
$('hotkey').onclick = captureHotkey;
$('rightOption').onclick = () => save({ hotkey: 'RightOption' });
$('grant').onclick = () => call('open_accessibility_settings');
window.addEventListener('focus', () => show(document.querySelector('section.active').id));
event.listen('tab', ({ payload }) => show(payload));
event.listen('changed', () => show(document.querySelector('section.active').id));
event.listen('progress', ({ payload: [file, percent] }) => {
  progress[file] = percent;
  const cell = document.querySelector(`li[data-file="${file}"] span`);
  if (cell) cell.textContent = `${percent}%`;
});
show(location.hash === '#settings' ? 'settings' : 'history');

const { core, event, window: tauriWindow } = window.__TAURI__;
const NAMES = {
  listening: 'Listening', finishing: 'Finishing', pasted: 'Pasted',
  copied: 'Copied (not pasted)', skipped: 'Skipped', cancelled: 'Cancelled', error: 'Error',
  done: 'Done', discarded: 'Discarded', unknown: 'Unknown command',
};
const icon = document.getElementById('icon');
const label = document.getElementById('label');
let hideTimer;

/** @param {boolean} on show or hide the label */
function expand(on) {
  label.hidden = !on;
  core.invoke('set_expanded', { expanded: on });
}

event.listen('status', ({ payload }) => {
  const { state, text, level } = payload;
  clearTimeout(hideTimer);
  document.body.className = state;
  document.body.style.setProperty('--level', level);
  if (state === 'idle') return expand(false);
  document.getElementById('state').textContent = NAMES[state];
  // U+200E keeps punctuation in place inside the rtl box.
  document.getElementById('text').textContent = text ? '\u200e' + text.replace(/\n+/g, ' ') + '\u200e' : '';
  if (label.hidden) expand(true);
  if (state !== 'listening' && state !== 'finishing') {
    hideTimer = setTimeout(() => {
      document.body.className = '';
      expand(false);
    }, state === 'error' ? 5000 : 2000);
  }
});

window.addEventListener('contextmenu', (e) => {
  e.preventDefault();
  core.invoke('show_menu');
});

// A press that moves is a drag, one that does not is a click.
let start = null;
icon.addEventListener('mousedown', (e) => { if (e.button === 0) start = [e.screenX, e.screenY]; });
window.addEventListener('mousemove', (e) => {
  if (start && Math.hypot(e.screenX - start[0], e.screenY - start[1]) > 4) {
    start = null;
    tauriWindow.getCurrentWindow().startDragging();
  }
});
window.addEventListener('mouseup', () => {
  if (start) core.invoke('toggle');
  start = null;
});

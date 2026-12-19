'use strict';
const byId = (id) => document.getElementById(id);
const device = byId('device'),
  profile = byId('profile'),
  boot = byId('boot');
const log = byId('log'),
  pause = byId('pause'),
  statusLine = byId('status');
const panel = document
  .querySelector('canvas')
  .getContext('2d', { alpha: false });
const frame = panel.createImageData(160, 80);
let socket,
  board,
  held,
  powered = true,
  controls = false;
const source = byId('source'),
  serial = new Map();
source.onchange = () => {
  log.textContent = '';
  append();
};
let paused = false,
  scheduled = false;

function display(buffer) {
  if (!powered || buffer.byteLength !== 25605) return;
  const view = new DataView(buffer);
  if (
    view.getUint8(0) !== 1 ||
    view.getUint16(1, true) !== 160 ||
    view.getUint16(3, true) !== 80
  )
    return;
  for (let i = 5, p = 0; i < buffer.byteLength; i += 2) {
    const word = view.getUint16(i, true);
    frame.data[p++] = (((word >> 11) * 255) / 31) | 0;
    frame.data[p++] = ((((word >> 5) & 63) * 255) / 63) | 0;
    frame.data[p++] = (((word & 31) * 255) / 31) | 0;
    frame.data[p++] = 255;
  }
  panel.putImageData(frame, 0, 0);
}

function append(data, port) {
  if (port) {
    serial.set(port, ((serial.get(port) || '') + data).slice(-131072));
    if (port !== source.value) return;
  }
  if (scheduled || paused) return;
  scheduled = true;
  requestAnimationFrame(() => {
    scheduled = false;
    if (paused) return;
    const follow = log.scrollHeight - log.clientHeight - log.scrollTop < 4;
    log.textContent = serial.get(source.value) || '';
    if (follow) log.scrollTop = log.scrollHeight;
  });
}
pause.onclick = () => {
  paused = !paused;
  pause.textContent = paused ? 'Resume' : 'Pause';
  append();
};
byId('clear').onclick = () => {
  serial.delete(source.value);
  log.textContent = '';
};

function sendButton(down) {
  if (socket.readyState !== WebSocket.OPEN) return false;
  socket.send(JSON.stringify({ t: 'device-boot', v: Number(down) }));
  return true;
}
function press(source) {
  if (!boot.disabled && held == null && sendButton(true)) held = source;
}
function release() {
  if (held == null) return;
  held = null;
  sendButton(false);
}
boot.onpointerdown = (event) => {
  if (event.button !== 0 || !event.isPrimary) return;
  boot.setPointerCapture(event.pointerId);
  press(event.pointerId);
};
boot.onpointerup =
  boot.onpointercancel =
  boot.onlostpointercapture =
    (event) => {
      if (held === event.pointerId) release();
    };
boot.oncontextmenu = (event) => event.preventDefault();
boot.onkeydown = (event) => {
  if (![' ', 'Enter'].includes(event.key)) return;
  event.preventDefault();
  if (!event.repeat) press(event.key);
};
boot.onkeyup = (event) => {
  if (held === event.key) release();
};
boot.onblur = release;
window.addEventListener('blur', release);
window.addEventListener('pagehide', release);
document.addEventListener('visibilitychange', () => {
  if (document.hidden) release();
});

const zoom = byId('zoom'),
  power = byId('power'),
  reset = byId('reset');
const notice = byId('notice'),
  collapse = byId('collapse');

function setZoom(active) {
  device.classList.toggle('enlarged', active);
  zoom.setAttribute('aria-pressed', String(active));
  zoom.textContent = active ? 'Show device' : 'Enlarge display';
}
zoom.onclick = () => setZoom(!device.classList.contains('enlarged'));
collapse.onclick = () => {
  log.hidden = pause.hidden = byId('clear').hidden = !log.hidden;
  collapse.textContent = log.hidden ? 'Expand' : 'Collapse';
  collapse.setAttribute('aria-expanded', String(!log.hidden));
  if (!log.hidden) log.scrollTop = log.scrollHeight;
};
function send(message) {
  if (socket.readyState === WebSocket.OPEN)
    socket.send(JSON.stringify(message));
}
power.onclick = () => {
  release();
  send({ t: 'power', v: Number(!powered) });
};
reset.onclick = () => send({ t: 'reset' });

let profiles = new Map();
function updateProfile() {
  const dongle = profiles.has(board);
  const noLcd = profiles.get(board)?.lcd === false;
  device.classList.toggle('no-lcd', noLcd);
  const legacy = board === 'atech14';
  device.hidden = Boolean(board && !dongle && !legacy);
  device.classList.toggle('legacy', legacy);
  boot.disabled = !dongle || !powered;
  if (boot.disabled) release();
  power.disabled = !controls;
  power.textContent = powered ? 'Power off' : 'Power on';
  reset.disabled = !controls || !powered;
  profile.disabled = reset.disabled || !profile.options.length;
  profile.value = board || '';
  zoom.disabled = !dongle || noLcd;
  notice.hidden = !device.hidden;
  notice.textContent = device.hidden ? 'Serial only · ' + board : '';
  if (!powered || !dongle) {
    byId('led').style.fill = 'black';
    panel.clearRect(0, 0, 160, 80);
  }
}
profile.onchange = () => {
  const key = profile.value,
    model = profile.selectedOptions[0].textContent;
  profile.value = board;
  release();
  if (
    confirm(
      'Restart on ' +
        model +
        '? RAM state will reset. The current flash and NVS will be retained.',
    )
  )
    send({ t: 'profile', key });
};

function connect() {
  let retryDelay = 1000;
  socket = new WebSocket('/ws');
  socket.binaryType = 'arraybuffer';
  socket.onopen = () => {
    // Each connection begins with a fresh serial backlog.
    serial.clear();
    append();
  };
  socket.onmessage = ({ data }) => {
    if (typeof data !== 'string') return display(data);
    const msg = JSON.parse(data);
    // A connection during startup can precede the first board snapshot.
    if (msg.t === 'stat' && !board) {
      retryDelay = 150;
      return socket.close();
    }
    if (msg.t === 'serial') append(msg.data, msg.src);
    if (msg.t === 'board') {
      board = msg.name;
      panel.clearRect(0, 0, 160, 80);
      byId('led').style.fill = 'black';
      statusLine.textContent = 'Connected';
      statusLine.classList.add('online');
      setZoom(false);
      updateProfile();
    }
    if (msg.t === 'profiles') {
      profiles = new Map(
        msg.items
          .filter((item) => item.key.startsWith('t-dongle-'))
          .map((item) => [item.key, item]),
      );
      profile.replaceChildren(
        ...Array.from(profiles.values()).map(
          (item) => new Option(item.model, item.key),
        ),
      );
      updateProfile();
    }
    if (msg.t === 'profile-error') {
      notice.textContent = msg.message;
      notice.hidden = false;
    }
    if (msg.t === 'power') {
      powered = msg.on;
      controls = msg.enabled;
      updateProfile();
    }
    if (!powered || !profiles.has(board)) return;
    // The ring report already includes the APA102 global brightness.
    if (msg.t === 'ring' && msg.leds[0])
      byId('led').style.fill = 'rgb(' + msg.leds[0].join(',') + ')';
    if (msg.t === 'boot') {
      device.classList.toggle('down', msg.pressed);
      device.classList.toggle('long', msg.pressed && msg.long);
      boot.setAttribute('aria-pressed', String(msg.pressed));
    }
  };
  socket.onclose = () => {
    board = null;
    powered = controls = false;
    profiles.clear();
    profile.replaceChildren();
    updateProfile();
    device.classList.remove('down', 'long');
    boot.removeAttribute('aria-pressed');
    byId('led').style.fill = 'black';
    panel.clearRect(0, 0, 160, 80);
    statusLine.textContent = 'Reconnecting';
    statusLine.classList.remove('online');
    setTimeout(connect, retryDelay);
  };
}
connect();

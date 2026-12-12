// Soundpad for Earshot: fetch audio, pick a span, write the mod's WAV files.
// Everything runs in the page; no upload. A CORS proxy can be set for sites that
// refuse direct reads (YouTube etc. only ever work through such a bridge).
'use strict';

const $ = (id) => document.getElementById(id);
const RATE = 48000;
const MAX_SECONDS = 30 * 60;
const FRAME = 960;

const state = { buffer: null, name: '', start: 0, end: 0, dragging: null };


// The mod's archives: served by serve.py (a page opened from it), else the GitHub branch.
const GITHUB = 'https://github.com/abaundorune-tech/starling/raw/arena/e5132275-starling/standalone/earshot-soundpad/';

function downloads() {
  const names = ['Earshot-Soundpad.hmod', 'Earshot-Soundpad.smod'];
  for (const name of names) {
    const a = document.getElementById(name.endsWith('.hmod') ? 'dl-hmod' : 'dl-smod');
    if (!a) continue;
    a.href = GITHUB + name;
    a.setAttribute('download', name);
  }
  if (location.protocol !== 'file:') {
    fetch('/downloads')
      .then((r) => (r.ok ? r.json() : Promise.reject()))
      .then((data) => {
        if (!data.files || !data.files.length) return;
        for (const name of data.files) {
          const a = document.getElementById(name.endsWith('.hmod') ? 'dl-hmod' : 'dl-smod');
          if (a) a.href = `/download/${name}`;
        }
        const hint = document.getElementById('dl-hint');
        if (hint) hint.textContent = `Скачивание через serve.py: ${data.files.join(', ')}`;
      })
      .catch(() => {});
  }
}

function status(text, kind) {
  const el = $('status');
  el.textContent = text;
  el.className = kind || '';
}

function seconds(value) {
  if (!Number.isFinite(value) || value < 0) return '0:00';
  const m = Math.floor(value / 60);
  const s = Math.floor(value % 60);
  return `${m}:${String(s).padStart(2, '0')}`;
}

async function decode(arrayBuffer) {
  const ctx = new OfflineAudioContext(1, 1, RATE);
  return await ctx.decodeAudioData(arrayBuffer);
}

function use(buffer, name) {
  state.buffer = buffer;
  state.name = name;
  state.start = 0;
  state.end = Math.min(buffer.duration, MAX_SECONDS);
  $('start').value = '0';
  $('end').value = state.end.toFixed(1);
  status(`${name}: ${seconds(buffer.duration)}, ${buffer.numberOfChannels} кан., ${Math.round(buffer.sampleRate)} Гц`, 'ok');
  draw();
  updateSize();
  $('player').removeAttribute('src');
}

async function fromFile(file) {
  status(`Читаю ${file.name}…`);
  try {
    use(await decode(await file.arrayBuffer()), file.name);
  } catch (e) {
    status(`Не удалось прочитать файл: ${e.message || e}`, 'err');
  }
}

async function fetchAudio(url) {
  const bridge = $('bridge').value.trim();
  status('Скачиваю…');
  try {
    const target = bridge ? bridge + encodeURIComponent(url) : url;
    const response = await fetch(target, { mode: 'cors', credentials: 'omit' });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    const type = response.headers.get('content-type') || '';
    if (/text\/html/i.test(type)) throw new Error('вернулась страница, а не аудио');
    const name = decodeURIComponent(new URL(url, location.href).pathname.split('/').pop() || 'audio');
    use(await decode(await response.arrayBuffer()), name);
  } catch (e) {
    status(`Ссылка не открылась (${e.message || e}). Скачайте файл вручную или укажите мост.`, 'err');
  }
}

/** AudioBuffer -> PCM 16-bit WAV between two seconds, at 48 kHz, mono by default. */
function toWav(buffer, start, end, stereo) {
  const from = Math.max(0, Math.floor(start * buffer.sampleRate));
  const to = Math.min(buffer.length, Math.ceil(end * buffer.sampleRate));
  const frames = Math.max(1, Math.round(((to - from) / buffer.sampleRate) * RATE));
  const channels = stereo ? 2 : 1;
  const rate = RATE;
  const block = channels * 2;
  const out = new ArrayBuffer(44 + frames * block);
  const view = new DataView(out);
  const text = (at, s) => { for (let i = 0; i < s.length; i++) view.setUint8(at + i, s.charCodeAt(i)); };
  text(0, 'RIFF');
  view.setUint32(4, 36 + frames * block, true);
  text(8, 'WAVE');
  text(12, 'fmt ');
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, channels, true);
  view.setUint32(24, rate, true);
  view.setUint32(28, rate * block, true);
  view.setUint16(32, block, true);
  view.setUint16(34, 16, true);
  text(36, 'data');
  view.setUint32(40, frames * block, true);

  // Channel data, linearly resampled. A slow source is read by reading the next sample
  // and interpolating; the channels are mixed to mono unless stereo was asked for.
  const data = [];
  for (let c = 0; c < buffer.numberOfChannels; c++) data.push(buffer.getChannelData(c));
  let at = 44;
  const ratio = buffer.sampleRate / rate;
  for (let i = 0; i < frames; i++) {
    const source = from + i * ratio;
    const index = Math.floor(source);
    const next = Math.min(index + 1, buffer.length - 1);
    const mix = (c) => {
      const a = data[Math.min(c, data.length - 1)][Math.min(index, buffer.length - 1)];
      const b = data[Math.min(c, data.length - 1)][next];
      const t = source - index;
      return a * (1 - t) + b * t;
    };
    if (stereo) {
      for (let c = 0; c < 2; c++) {
        const v = Math.max(-1, Math.min(1, mix(c)));
        view.setInt16(at, v < 0 ? v * 0x8000 : v * 0x7fff, true);
        at += 2;
      }
    } else {
      const v = Math.max(-1, Math.min(1, (mix(0) + mix(Math.min(1, data.length - 1))) / 2));
      view.setInt16(at, v < 0 ? v * 0x8000 : v * 0x7fff, true);
      at += 2;
    }
  }
  return out;
}

function updateSize() {
  const p = $('preview');
  const span = Math.max(0, state.end - state.start);
  const bytes = 44 + Math.round(span * RATE) * (($('stereo').checked ? 2 : 1) * 2);
  const warning = span > MAX_SECONDS
    ? ' — дольше 30 мин мод не примет'
    : span > 600
      ? ' — длинный клип: на телефоне может не хватить памяти, лучше нарезать'
      : '';
  $('size').textContent = state.buffer ? `${seconds(span)} → ${(bytes / 1024 / 1024).toFixed(1)} МБ${warning}` : '';
  p.disabled = !state.buffer;
}

function draw() {
  const canvas = $('wave');
  const ctx = canvas.getContext('2d');
  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);
  if (!state.buffer) {
    ctx.fillStyle = '#55556a';
    ctx.font = '14px system-ui';
    ctx.fillText('Здесь появится волна', 16, h / 2);
    return;
  }
  const data = state.buffer.getChannelData(0);
  const step = Math.max(1, Math.floor(data.length / w));
  // Peaks per column.
  const peaks = new Float32Array(w);
  for (let x = 0; x < w; x++) {
    let peak = 0;
    const from = x * step;
    const to = Math.min(from + step, data.length);
    for (let i = from; i < to; i += 64) peak = Math.max(peak, Math.abs(data[i]));
    peaks[x] = peak;
  }
  const dur = state.buffer.duration || 1;
  const x0 = (state.start / dur) * w;
  const x1 = (state.end / dur) * w;
  ctx.fillStyle = 'rgba(74,111,208,.25)';
  ctx.fillRect(x0, 0, Math.max(1, x1 - x0), h);
  ctx.strokeStyle = '#7c93e8';
  ctx.beginPath();
  for (let x = 0; x < w; x++) {
    const y = h / 2 - peaks[x] * (h / 2 - 4);
    x === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y);
    const y2 = h / 2 + peaks[x] * (h / 2 - 4);
    ctx.lineTo(x, y2);
  }
  ctx.stroke();
  ctx.fillStyle = '#e7a8ff';
  for (const x of [x0, x1]) {
    ctx.fillRect(x - 1, 0, 3, h);
  }
  ctx.fillStyle = '#c9d2ff';
  ctx.font = '12px system-ui';
  ctx.fillText(`0:00`, 4, h - 6);
  ctx.fillText(seconds(dur), w - 40, h - 6);
}

function pointerTime(event) {
  const rect = $('wave').getBoundingClientRect();
  const t = (event.clientX - rect.left) / rect.width;
  return Math.max(0, Math.min(1, t)) * (state.buffer ? state.buffer.duration : 0);
}

function setEdge(t) {
  const value = Math.max(0, Math.min(state.buffer.duration, t));
  if (state.dragging === 'start') {
    state.start = Math.min(value, state.end - 0.1);
    $('start').value = state.start.toFixed(1);
  } else if (state.dragging === 'end') {
    state.end = Math.max(value, state.start + 0.1);
    $('end').value = state.end.toFixed(1);
  }
  updateSize();
  draw();
}

function download(bytes, name) {
  const url = URL.createObjectURL(new Blob([bytes], { type: 'audio/wav' }));
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 4000);
}

function spanProblem() {
  if (!state.buffer) return 'Сначала откройте ссылку или файл';
  if (state.end - state.start < 0.05) return 'Отрезок пустой';
  if (state.end - state.start > MAX_SECONDS) return 'Отрезок длиннее 30 минут';
  return '';
}

$('resolve').addEventListener('click', () => {
  const url = $('url').value.trim();
  if (!url) return status('Вставьте ссылку', 'err');
  fetchAudio(url);
});
$('url').addEventListener('keydown', (e) => { if (e.key === 'Enter') $('resolve').click(); });
$('file').addEventListener('change', (e) => { const f = e.target.files[0]; if (f) fromFile(f); });

$('start').addEventListener('change', () => { state.start = Math.max(0, parseFloat($('start').value) || 0); draw(); updateSize(); });
$('end').addEventListener('change', () => { state.end = Math.max(0, parseFloat($('end').value) || 0); draw(); updateSize(); });
$('whole').addEventListener('click', () => {
  if (!state.buffer) return status('Сначала откройте трек', 'err');
  state.start = 0;
  state.end = Math.min(state.buffer.duration, MAX_SECONDS);
  $('start').value = '0';
  $('end').value = state.end.toFixed(1);
  draw();
  updateSize();
});

$('wave').addEventListener('pointerdown', (e) => {
  if (!state.buffer) return;
  const t = pointerTime(e);
  const dur = state.buffer.duration;
  state.dragging = Math.abs(t - state.start) <= Math.abs(t - state.end) ? 'start' : 'end';
  $('wave').setPointerCapture(e.pointerId);
  setEdge(t);
});
$('wave').addEventListener('pointermove', (e) => { if (state.dragging) setEdge(pointerTime(e)); });
$('wave').addEventListener('pointerup', () => { state.dragging = null; });

$('download').addEventListener('click', () => {
  const problem = spanProblem();
  if (problem) return status(problem, 'err');
  const bytes = toWav(state.buffer, state.start, state.end, $('stereo').checked);
  download(bytes, `${$('slot').value}.wav`);
  status(`Скачан ${$('slot').value}.wav (${(bytes.byteLength / 1024 / 1024).toFixed(1)} МБ) — в папку Soundpad`, 'ok');
});

$('all').addEventListener('click', () => {
  const problem = spanProblem();
  if (problem) return status(problem, 'err');
  for (let i = 0; i < 3; i++) {
    const a = state.start + ((state.end - state.start) * i) / 3;
    const b = state.start + ((state.end - state.start) * (i + 1)) / 3;
    download(toWav(state.buffer, a, b, $('stereo').checked), `${i + 1}.wav`);
  }
  status('Скачаны 1.wav, 2.wav, 3.wav — три равные части', 'ok');
});

$('preview').addEventListener('click', async () => {
  const problem = spanProblem();
  if (problem) return status(problem, 'err');
  const audio = $('player');
  audio.src = URL.createObjectURL(new Blob([toWav(state.buffer, state.start, state.end, false)], { type: 'audio/wav' }));
  audio.currentTime = 0;
  try { await audio.play(); } catch (e) { status(`Браузер не дал проиграть: ${e.message || e}`, 'err'); }
});

$('stereo').addEventListener('change', updateSize);

// The optional local helper (site/serve.py) can write the files into the game's Soundpad
// folder, so the player doesn't have to move them. It works only when the page itself is
// served by that helper, on the same origin.
async function saveLocally(files) {
  try {
    const response = await fetch('/save', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ files: files.map((f) => ({ name: f.name, data: btoa(String.fromCharCode(...f.data)) })) }),
    });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    status(`В папке Soundpad (браузер мода увидит после Rescan): ${files.map((f) => f.name).join(', ')}`, 'ok');
    return true;
  } catch (e) {
    status(`Браузер не дал сохранить в папку (${e.message}); файл скачан как обычно`, 'err');
    return false;
  }
}

// The ZIP is written by hand: one stored entry per file, no library.
$('zip').addEventListener('click', () => {
  const problem = spanProblem();
  if (problem) return status(problem, 'err');
  const files = [];
  for (let i = 0; i < 3; i++) {
    const a = state.start + ((state.end - state.start) * i) / 3;
    const b = state.start + ((state.end - state.start) * (i + 1)) / 3;
    files.push({ name: `${i + 1}.wav`, data: new Uint8Array(toWav(state.buffer, a, b, $('stereo').checked)) });
  }
  download(zip(files), 'soundpad-clips.zip');
  status('Скачан ZIP с 1.wav, 2.wav, 3.wav', 'ok');
});

// A file name the game side accepts: letters, digits, spaces, a few punctuation marks; no
// path parts. Empty or too long falls back to "Track".
function safeName(raw) {
  const clean = (raw || '').replace(/[\\/:*?"<>|]/g, '_').replace(/[^\p{L}\p{N} _\-().]/gu, '').trim().slice(0, 60);
  return clean || 'Track';
}

// "Send to the Soundpad folder": the browser's list finds these by name. Works when the
// page is served by serve.py (the same origin); otherwise the files are downloaded.
$('send').addEventListener('click', async () => {
  const problem = spanProblem();
  if (problem) return status(problem, 'err');
  const name = safeName($('name').value);
  const data = new Uint8Array(toWav(state.buffer, state.start, state.end, $('stereo').checked));
  const file = { name: `${name}${name.toLowerCase().endsWith('.wav') ? '' : '.wav'}`, data };
  const saved = await saveLocally([file]);
  if (!saved) download(file.data, file.name);
});

$('save').addEventListener('click', async () => {
  const problem = spanProblem();
  if (problem) return status(problem, 'err');
  const files = [];
  for (let i = 0; i < 3; i++) {
    const a = state.start + ((state.end - state.start) * i) / 3;
    const b = state.start + ((state.end - state.start) * (i + 1)) / 3;
    files.push({ name: `${i + 1}.wav`, data: new Uint8Array(toWav(state.buffer, a, b, $('stereo').checked)) });
  }
  await saveLocally(files);
});

function crc32(bytes) {
  let crc = 0xffffffff;
  for (const b of bytes) {
    crc ^= b;
    for (let k = 0; k < 8; k++) crc = (crc >>> 1) ^ (0xedb88320 & -(crc & 1));
  }
  return (crc ^ 0xffffffff) >>> 0;
}

/** A ZIP with stored (uncompressed) entries: WAV is already close to incompressible. */
function zip(files) {
  const encoder = new TextEncoder();
  const local = [];
  const central = [];
  let offset = 0;
  for (const file of files) {
    const name = encoder.encode(file.name);
    const sum = crc32(file.data);
    const size = file.data.length;
    const head = new DataView(new ArrayBuffer(30));
    head.setUint32(0, 0x04034b50, true);
    head.setUint16(4, 20, true);
    head.setUint16(6, 0, true);
    head.setUint16(8, 0, true);
    head.setUint16(10, 0, true);
    head.setUint16(12, 0, true);
    head.setUint32(14, sum, true);
    head.setUint32(18, size, true);
    head.setUint32(22, size, true);
    head.setUint16(26, name.length, true);
    head.setUint16(28, 0, true);
    local.push(new Uint8Array(head.buffer), name, file.data);
    const dir = new DataView(new ArrayBuffer(46));
    dir.setUint32(0, 0x02014b50, true);
    dir.setUint16(4, 20, true);
    dir.setUint16(6, 20, true);
    dir.setUint16(8, 0, true);
    dir.setUint16(10, 0, true);
    dir.setUint16(12, 0, true);
    dir.setUint16(14, 0, true);
    dir.setUint32(16, sum, true);
    dir.setUint32(20, size, true);
    dir.setUint32(24, size, true);
    dir.setUint16(28, name.length, true);
    dir.setUint32(42, offset, true);
    central.push(new Uint8Array(dir.buffer), name);
    offset += 30 + name.length + size;
  }
  const centralSize = central.reduce((n, b) => n + b.length, 0);
  const end = new DataView(new ArrayBuffer(22));
  end.setUint32(0, 0x06054b50, true);
  end.setUint16(8, files.length, true);
  end.setUint16(10, files.length, true);
  end.setUint32(12, centralSize, true);
  end.setUint32(16, offset, true);
  return new Blob([...local, ...central, new Uint8Array(end.buffer)]);
}

fetch('/folder', { method: 'GET' })
  .then((r) => (r.ok ? r.json() : Promise.reject()))
  .then((info) => {
    $('save').hidden = false;
    $('local-hint').textContent = `Клипы сохранятся прямо в ${info.folder}`;
  })
  .catch(() => {});

draw();
updateSize();

downloads();

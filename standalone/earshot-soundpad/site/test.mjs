// Tests for the site's own code, no browser needed: the WAV writer, the ZIP writer,
// and the page's early behaviour. Run: node site/test.mjs
import fs from 'node:fs';
import vm from 'node:vm';
import zlib from 'node:zlib';

const source = fs.readFileSync(new URL('./app.js', import.meta.url), 'utf8');

// Extract the pure functions by their names, so the test doesn't copy the code.
function grab(name) {
  const at = source.indexOf('function ' + name + '(');
  if (at < 0) throw new Error(`no ${name} in app.js`);
  let depth = 0;
  for (let i = source.indexOf('{', at); i < source.length; i++) {
    if (source[i] === '{') depth++;
    if (source[i] === '}' && --depth === 0) return source.slice(at, i + 1);
  }
  throw new Error(`${name} is not closed`);
}

const RATE = 48000;
const sandbox = { RATE, console, Blob, DataView, Uint8Array, ArrayBuffer, Float32Array, Math, Number, String, TextEncoder };
sandbox.toWav = vm.runInNewContext(`(${grab('toWav')})`, sandbox);
sandbox.zip = vm.runInNewContext(`(${grab('zip')})`, sandbox);
sandbox.crc32 = vm.runInNewContext(`(${grab('crc32')})`, sandbox);
sandbox.safeName = vm.runInNewContext(`(${grab('safeName')})`, sandbox);

function tone(seconds, rate, channels = 1) {
  const length = Math.round(seconds * rate);
  const data = Array.from({ length: channels }, () => {
    const a = new Float32Array(length);
    for (let i = 0; i < length; i++) a[i] = Math.sin((i / rate) * 2 * Math.PI * 440) * 0.5;
    return a;
  });
  return { numberOfChannels: channels, length, sampleRate: rate, duration: length / rate, getChannelData: (c) => data[c] };
}

let failures = 0;
function check(name, ok, detail = '') {
  if (!ok) failures++;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}${ok ? '' : ' — ' + detail}`);
}

function header(bytes) {
  const v = new DataView(bytes);
  const tag = (at) => String.fromCharCode(v.getUint8(at), v.getUint8(at + 1), v.getUint8(at + 2), v.getUint8(at + 3));
  return { riff: tag(0), wave: tag(8), fmt: tag(12), kind: v.getUint16(20, true), channels: v.getUint16(22, true), rate: v.getUint32(24, true), block: v.getUint16(32, true), bits: v.getUint16(34, true), data: tag(36), dataLen: v.getUint32(40, true), size: v.getUint32(4, true) };
}

for (const [rate, seconds] of [[48000, 1], [44100, 1.5], [22050, 0.7], [8000, 0.01]]) {
  const bytes = sandbox.toWav(tone(seconds, rate), 0, seconds, false);
  const h = header(bytes);
  const expect = Math.round(seconds * 48000) * 2;
  check(`${rate} Hz ${seconds}s: header`, h.riff === 'RIFF' && h.wave === 'WAVE' && h.fmt === 'fmt ' && h.data === 'data' && h.rate === 48000 && h.bits === 16 && h.channels === 1 && h.block === 2, JSON.stringify(h));
  check(`${rate} Hz ${seconds}s: length`, h.dataLen === expect && h.size === bytes.byteLength - 8, `${h.dataLen} vs ${expect}`);
}

const stereoBytes = sandbox.toWav(tone(0.5, 48000, 2), 0, 0.5, true);
check('stereo interleaved', header(stereoBytes).channels === 2 && header(stereoBytes).block === 4 && header(stereoBytes).dataLen === 48000 * 2);

// A span in the middle of the track, not from the start.
const long = tone(3, 48000);
const middle = sandbox.toWav(long, 1, 2, false);
check('a middle span is one second', header(middle).dataLen === 96000, String(header(middle).dataLen));

// Samples're done: the peak of the tone should still be about 0.5.
const v = new DataView(sandbox.toWav(long, 0, 0.1, false));
let peak = 0;
for (let at = 44; at < v.byteLength; at += 2) peak = Math.max(peak, Math.abs(v.getInt16(at, true) / 32768));
check('amplitude survives', peak > 0.45 && peak < 0.55, peak.toFixed(3));

// CRC-32 against a known value ("123456789" -> 0xCBF43926).
check('crc32 known vector', sandbox.crc32(new TextEncoder().encode('123456789')) === 0xcbf43926);

// The ZIP opens with a real unzip: check structure and CRCs ourselves.
const files = [sandbox.toWav(long, 0, 0.2, false), sandbox.toWav(long, 0.2, 0.4, false), sandbox.toWav(long, 0.4, 0.6, false)]
  .map((b, i) => ({ name: `${i + 1}.wav`, data: new Uint8Array(b) }));
const zipped = sandbox.zip(files);
zipped.arrayBuffer().then((ab) => {
  const view = new DataView(ab);
  check('zip local header', view.getUint32(0, true) === 0x04034b50);
  const end = ab.byteLength - 22;
  check('zip end record', view.getUint32(end, true) === 0x06054b50 && view.getUint16(end + 10, true) === 3, view.getUint32(end, true).toString(16));
  // Walk the local entries: name, size and CRC must match each WAV.
  let at = 0;
  for (const file of files) {
    if (view.getUint32(at, true) !== 0x04034b50) { check('zip entry header', false, String(at)); break; }
    const crc = view.getUint32(at + 14, true);
    const size = view.getUint32(at + 18, true);
    const nameLen = view.getUint16(at + 26, true);
    const name = Buffer.from(ab, at + 30, nameLen).toString();
    check(`zip ${file.name}`, name === file.name && size === file.data.length && crc === sandbox.crc32(file.data), `${name} ${size} ${crc.toString(16)}`);
    at += 30 + nameLen + size;
  }
// The name the helper and the game accept: no paths, nothing exotic, never empty.
check('safeName strips paths', sandbox.safeName('../../etc/passwd').indexOf('/') < 0, sandbox.safeName('../../etc/passwd'));
check('safeName strips these', !/[<>:"|?*]/.test(sandbox.safeName('a<b>c:d"e|f?g*h')), sandbox.safeName('a<b>c:d"e|f?g*h'));
check('safeName keeps Russian', sandbox.safeName('Моя песня (2)') === 'Моя песня (2)', sandbox.safeName('Моя песня (2)'));
check('safeName falls back', sandbox.safeName('   ') === 'Track' && sandbox.safeName('') === 'Track');
check('safeName caps the length', sandbox.safeName('x'.repeat(200)).length <= 60);

  return import('node:fs').then(({ writeFileSync }) => writeFileSync('/tmp/site-test.zip', Buffer.from(ab)));
}).then(() => {
  console.log(`\n${failures ? failures + ' failed' : 'all site tests passed'}`);
  process.exit(failures ? 1 : 0);
}).catch((e) => { console.error(e); process.exit(1); });

'use strict';
const assert = require('node:assert/strict');
const {spawnSync} = require('node:child_process');
const api = require('../bedrock-webview-probe/framing.js');
const executable = process.argv[2];
if (!executable) throw new Error('provide compiled crosscheck executable');
function run(...args) { return spawnSync(executable, args.map(String), {encoding:'utf8'}); }
for (const frame of [2, 17, 128, 1024]) for (const length of [0, 1, frame-1, frame, frame+1, 400, 1024]) {
  const data = Uint8Array.from({length}, (_,i) => i % 251), limit = 4096;
  for (const reliable of [true,false]) {
    let encoded, jsError = null;
    try { encoded = reliable ? api.encodeReliable(data,frame,limit) : api.encodeUnreliable(data,frame,limit); }
    catch (e) { jsError = e; }
    const rust = run('encode',frame,limit,reliable?'r':'u',length);
    if (jsError) { assert.notEqual(rust.status,0); continue; }
    assert.equal(rust.status,0);
    const expected = encoded.map(f => Buffer.from(f).toString('hex')).join(',');
    assert.equal(rust.stdout.trim(),expected);
    const decoded = run('decode',frame,limit,reliable?'r':'u',expected);
    assert.equal(decoded.status,0);
    assert.equal(decoded.stdout.trim(),Buffer.from(data).toString('hex'));
    if (reliable) {
      const r = new api.ReliableReceiver(frame,limit,10000); let assembled;
      for (const f of encoded) assembled = r.accept(f,1);
      assert.deepEqual(assembled,data);
    } else assert.deepEqual(api.decodeUnreliable(encoded[0],frame,limit),data);
  }
}
assert.notEqual(run('decode',128,1024,'r','0261,0062').status,0);
assert.notEqual(run('decode',128,1024,'u','0161').status,0);
console.log('Rust/WebView framing cross-check passed');

'use strict';
const assert = require('node:assert/strict');
const settings = require('./bedrock-settings.js');
assert.deepEqual([...settings.request(2225)], [0xfe,6,0xc1,1,0,0,8,0xb1]);
const bytes = Uint8Array.from([0xfe,12,0x8f,1,0,2,1,0,1,5,0,0,0x80,0x3f]);
assert.deepEqual(settings.parseResponse(bytes), {kind:'settings',threshold:512,algorithm:1,throttle:true,throttleThreshold:5,throttleScalar:1});
assert.deepEqual(settings.parseResponse(Uint8Array.from([0xfe,5,2,0,0,0,1])), {kind:'rejected',status:1});
for (let n=0;n<bytes.length;n++) assert.throws(() => settings.parseResponse(bytes.slice(0,n)));
for (const invalid of [
  [0xfe,0], [0xfe,0x80], [0xfe,0xff,0xff,0xff,0xff,0x10],
  [0xfe,2,0x82,8], [0xfe,5,2,0,0,0,1,1,2], [0xfe,2,0x8f,1],
  [0xfe,12,0x8f,1,0,2,2,0,1,5,0,0,0x80,0x3f],
  [0xfe,12,0x8f,1,0,2,1,0,2,5,0,0,0x80,0x3f],
  [0xfe,12,0x8f,1,0,2,1,0,1,5,0,0,0xc0,0x7f]
]) assert.throws(() => settings.parseResponse(Uint8Array.from(invalid)));
assert.throws(() => settings.parseResponse(new Uint8Array(65537)));
assert.throws(() => settings.request(-1));
assert.throws(() => settings.request(2147483648));
console.log('Synthetic protocol 2225 settings codec and negative cases passed');

'use strict';
// Exercises gathering completion, timeout and event listener cleanup without a network.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const path = require('node:path');
const source = fs.readFileSync(path.join(__dirname,'../cross-process/peer.js'),'utf8');
async function check(complete) {
  let instance;
  class PC {
    constructor() { this.iceGatheringState='new'; this.handlers=new Set(); this.localDescription={sdp:'synthetic'}; instance=this; }
    async setLocalDescription() { this.iceGatheringState='gathering'; if (complete) setTimeout(() => { this.iceGatheringState='complete'; for (const f of this.handlers) f(); }, 1); }
    addEventListener(name, f) { if (name === 'icegatheringstatechange') this.handlers.add(f); }
    removeEventListener(name, f) { if (name === 'icegatheringstatechange') this.handlers.delete(f); }
  }
  const context = { RTCPeerConnection: PC, Uint8Array, performance, console,
    NethernetFrames: require('../framing.js'),
    setTimeout: (fn, ms) => setTimeout(fn, ms === 20000 ? 15 : ms), clearTimeout };
  vm.createContext(context);
  const promise = vm.runInContext(`${source}\ncreatePeer(); gather({type:'offer'});`,context);
  if (complete) assert.equal(await promise,'synthetic');
  else await assert.rejects(promise, /ICE gathering timeout/);
  assert.equal(instance.handlers.size,0);
}
(async () => { await check(true); await check(false); console.log('Full ICE gathering completion and timeout cleanup passed'); })().catch(e => { console.error(e); process.exitCode=1; });

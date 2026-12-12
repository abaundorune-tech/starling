'use strict';
// Test-only WebRTC peer controlled by the local CI harness. No production API.
let rtc;
const channels = [];
let reliable;
let unreliable;
const expected = Uint8Array.from({length: 400}, (_, i) => i % 251);
const receiveState = {reliable: false, unreliable: false, error: null};
const reassembler = new NethernetFrames.ReliableReceiver(128, 1024, 10000);

function createPeer() {
  if (rtc) throw new Error('peer already created');
  rtc = new RTCPeerConnection({iceServers: []});
  if (typeof globalThis.syntheticTrace === 'function') {
    rtc.addEventListener('icecandidate', event => globalThis.syntheticTrace(event.candidate ? 'candidate-found' : 'candidate-end'));
  }
  return rtc;
}
async function gather(description) {
  if (typeof globalThis.syntheticTrace === 'function') globalThis.syntheticTrace('local-start');
  await rtc.setLocalDescription(description);
  if (typeof globalThis.syntheticTrace === 'function') globalThis.syntheticTrace('local-set');
  if (rtc.iceGatheringState !== 'complete') await new Promise((resolve, reject) => {
    let timer;
    const cleanup = () => { clearTimeout(timer); rtc.removeEventListener('icegatheringstatechange', handler); };
    const handler = () => {
      if (typeof globalThis.syntheticTrace === 'function') globalThis.syntheticTrace('ice-' + rtc.iceGatheringState);
      if (rtc.iceGatheringState === 'complete') { cleanup(); resolve(); }
    };
    timer = setTimeout(() => { cleanup(); reject(new Error('ICE gathering timeout')); }, 20000);
    rtc.addEventListener('icegatheringstatechange', handler);
    handler();
  });
  if (typeof globalThis.syntheticTrace === 'function') globalThis.syntheticTrace('gather-done');
  return rtc.localDescription.sdp;
}
function watchChannel(ch, echoBack) {
  channels.push(ch);
  ch.binaryType = 'arraybuffer';
  ch.onmessage = message => {
    try {
      if (!(message.data instanceof ArrayBuffer)) throw new Error('not binary');
      if (ch.label === 'ReliableDataChannel' && ch.ordered && ch.maxRetransmits === null) {
        const frame = new Uint8Array(message.data);
        // Only the isolated Android fixture installs this hook. It lets Rust
        // receive the exact data-channel frames, including fragment headers.
        if (typeof globalThis.syntheticRawFrame === 'function' && globalThis.syntheticRawFrame(ch, frame)) return;
        const data = reassembler.accept(frame, performance.now());
        if (data !== null) {
          if (data.length !== expected.length || data.some((x, i) => x !== expected[i])) {
            if (typeof globalThis.syntheticExtraMessage === 'function') { globalThis.syntheticExtraMessage(ch, data); return; }
            throw new Error('reassembly mismatch');
          }
          receiveState.reliable = true;
          if (echoBack) for (const frame of NethernetFrames.encodeReliable(data, 128, 1024)) {
            if (typeof globalThis.syntheticNativeEcho === 'function') globalThis.syntheticNativeEcho(ch, frame);
            else ch.send(frame);
          }
        }
      } else if (ch.label === 'UnreliableDataChannel' && !ch.ordered && ch.maxRetransmits === 0) {
        const data = NethernetFrames.decodeUnreliable(new Uint8Array(message.data), 128, 1024);
        if (data.length !== 3 || data[0] !== 8 || data[1] !== 7 || data[2] !== 6) throw new Error('unreliable mismatch');
        receiveState.unreliable = true;
        if (echoBack) {
          const frame = NethernetFrames.encodeUnreliable(data, 128, 1024)[0];
          if (typeof globalThis.syntheticNativeEcho === 'function') globalThis.syntheticNativeEcho(ch, frame);
          else ch.send(frame);
        }
      } else throw new Error('unexpected channel');
    } catch (e) { receiveState.error = e.message; }
  };
  ch.onerror = () => { receiveState.error = 'channel error'; };
}
async function makeOffer() {
  const pc = createPeer();
  reliable = pc.createDataChannel('ReliableDataChannel', {ordered: true});
  unreliable = pc.createDataChannel('UnreliableDataChannel', {ordered: false, maxRetransmits: 0});
  watchChannel(reliable, false);
  watchChannel(unreliable, false);
  return await gather(await pc.createOffer());
}
async function acceptOffer(sdp) {
  const pc = createPeer();
  pc.ondatachannel = event => watchChannel(event.channel, true);
  await pc.setRemoteDescription({type: 'offer', sdp});
  return await gather(await pc.createAnswer());
}
async function acceptAnswer(sdp) { await rtc.setRemoteDescription({type: 'answer', sdp}); }
async function sendProbe() {
  const end = performance.now() + 15000;
  while (reliable.readyState !== 'open' || unreliable.readyState !== 'open') {
    if (performance.now() >= end || rtc.connectionState === 'failed') throw new Error('channels failed to open');
    await new Promise(resolve => setTimeout(resolve, 50));
  }
  const frames = NethernetFrames.encodeReliable(expected, 128, 1024);
  for (const f of frames) reliable.send(f);
  unreliable.send(NethernetFrames.encodeUnreliable(Uint8Array.of(8, 7, 6), 128, 1024)[0]);
  return {fragments: frames.length};
}
async function waitReceived() {
  const end = performance.now() + 15000;
  while (!(receiveState.reliable && receiveState.unreliable)) {
    if (receiveState.error) throw new Error(receiveState.error);
    reassembler.checkTimeout(performance.now());
    if (performance.now() >= end || rtc.connectionState === 'failed') throw new Error('receive timeout');
    await new Promise(resolve => setTimeout(resolve, 50));
  }
  return {reliableBytes: expected.length, unreliableBytes: 3};
}
function closePeer() {
  for (const ch of channels) ch.close();
  if (rtc) rtc.close();
}

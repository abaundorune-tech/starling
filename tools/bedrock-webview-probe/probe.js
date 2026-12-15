'use strict';

// This probe is self-contained: both signaling endpoints are local objects.
// Never connect it to a real peer or pass credentials to it.
async function probeLocalDataChannel() {
  if (typeof RTCPeerConnection !== 'function') throw new Error('WebRTC unavailable');
  const peers = [];
  let timer;
  let outbound;
  let inbound;
  try {
    const sender = new RTCPeerConnection({iceServers: []});
    peers.push(sender);
    const receiver = new RTCPeerConnection({iceServers: []});
    peers.push(receiver);
    const dataReceived = new Promise((resolve, reject) => {
      receiver.ondatachannel = event => {
        inbound = event.channel;
        if (inbound.label !== 'probe' || !inbound.ordered) return reject(new Error('unexpected channel'));
        inbound.binaryType = 'arraybuffer';
        let count = 0;
        inbound.onmessage = event => {
          if (!(event.data instanceof ArrayBuffer)) return reject(new Error('non-binary message'));
          const expected = count === 0 ? [0, 127, 128, 255] : [3, 1, 4, 1, 5];
          const actual = [...new Uint8Array(event.data)];
          if (actual.length !== expected.length || actual.some((x, i) => x !== expected[i])) {
            return reject(new Error('message mismatch or out of order'));
          }
          if (++count === 2) resolve({messages: count, bytes: 9});
        };
        inbound.onerror = () => reject(new Error('incoming channel error'));
      };
    });
    outbound = sender.createDataChannel('probe', {ordered: true});
    const opened = new Promise((resolve, reject) => {
      outbound.onopen = resolve;
      outbound.onerror = () => reject(new Error('outgoing channel error'));
    });
    // Non-trickle ICE: exchange SDP only after each side has finished gathering.
    async function gather(peer, description) {
      await peer.setLocalDescription(description);
      if (peer.iceGatheringState !== 'complete') {
        await new Promise(resolve => {
          const listener = () => {
            if (peer.iceGatheringState === 'complete') {
              peer.removeEventListener('icegatheringstatechange', listener);
              resolve();
            }
          };
          peer.addEventListener('icegatheringstatechange', listener);
          listener();
        });
      }
      return peer.localDescription;
    }
    const run = async () => {
      const offer = await gather(sender, await sender.createOffer());
      await receiver.setRemoteDescription(offer);
      const answer = await gather(receiver, await receiver.createAnswer());
      await sender.setRemoteDescription(answer);
      await opened;
      outbound.send(new Uint8Array([0, 127, 128, 255]));
      outbound.send(new Uint8Array([3, 1, 4, 1, 5]));
      return await dataReceived;
    };
    const deadline = new Promise((_, reject) => {
      timer = setTimeout(() => reject(new Error('local probe timed out')), 15000);
    });
    return await Promise.race([run(), deadline]);
  } finally {
    clearTimeout(timer);
    if (outbound) outbound.close();
    if (inbound) inbound.close();
    for (const peer of peers) peer.close();
  }
}

const button = document.getElementById('run');
const status = document.getElementById('status');
button.addEventListener('click', async () => {
  button.disabled = true;
  status.textContent = 'Проверка…';
  try {
    const result = await probeLocalDataChannel();
    status.textContent = `Успешно: ${result.messages} сообщения, ${result.bytes} байт.`;
  } catch (error) {
    status.textContent = `Не удалось: ${error.message}`;
  } finally {
    button.disabled = false;
  }
});

// Synthetic two-channel check only: two local peers, no identity or real server.
async function probeNetherNetFraming() {
  if (typeof RTCPeerConnection !== 'function' || !globalThis.NethernetFrames) throw new Error('WebRTC или кодек недоступен');
  const F = globalThis.NethernetFrames;
  const peers = [];
  const channels = [];
  let timer;
  try {
    const a = new RTCPeerConnection({iceServers: []}); peers.push(a);
    const b = new RTCPeerConnection({iceServers: []}); peers.push(b);
    const payload = Uint8Array.from({length: 400}, (_, i) => i % 251);
    const unreliablePayload = Uint8Array.of(8, 7, 6);
    const receiver = new F.ReliableReceiver(128, 1024, 10000);
    let resolveReliable, rejectReliable, resolveUnreliable, rejectUnreliable;
    const incoming = Promise.all([
      new Promise((resolve, reject) => { resolveReliable = resolve; rejectReliable = reject; }),
      new Promise((resolve, reject) => { resolveUnreliable = resolve; rejectUnreliable = reject; }),
    ]);
    b.ondatachannel = event => {
      const ch = event.channel; channels.push(ch); ch.binaryType = 'arraybuffer';
      if (ch.label === 'ReliableDataChannel' && ch.ordered && ch.maxRetransmits === null) {
        ch.onmessage = event => {
          try {
            if (!(event.data instanceof ArrayBuffer)) throw new Error('non-binary reliable frame');
            const message = receiver.accept(new Uint8Array(event.data), performance.now());
            if (message !== null) {
              if (message.length !== payload.length || message.some((b, i) => b !== payload[i])) throw new Error('reassembly mismatch');
              resolveReliable();
            }
          } catch (e) { rejectReliable(e); }
        };
        ch.onerror = () => rejectReliable(new Error('reliable channel error'));
      } else if (ch.label === 'UnreliableDataChannel' && !ch.ordered && ch.maxRetransmits === 0) {
        ch.onmessage = event => {
          try {
            if (!(event.data instanceof ArrayBuffer)) throw new Error('non-binary unreliable frame');
            const message = F.decodeUnreliable(new Uint8Array(event.data), 128, 1024);
            if (message.length !== unreliablePayload.length || message.some((b, i) => b !== unreliablePayload[i])) throw new Error('unreliable mismatch');
            resolveUnreliable();
          } catch (e) { rejectUnreliable(e); }
        };
        ch.onerror = () => rejectUnreliable(new Error('unreliable channel error'));
      } else {
        rejectReliable(new Error('unexpected channel properties'));
      }
    };
    const reliable = a.createDataChannel('ReliableDataChannel', {ordered: true}); channels.push(reliable);
    const unreliable = a.createDataChannel('UnreliableDataChannel', {ordered: false, maxRetransmits: 0}); channels.push(unreliable);
    const opened = Promise.all([reliable, unreliable].map(ch => new Promise((resolve, reject) => {
      ch.onopen = resolve;
      ch.onerror = () => reject(new Error('channel open error'));
    })));
    async function gather(peer, desc) {
      await peer.setLocalDescription(desc);
      if (peer.iceGatheringState !== 'complete') await new Promise(resolve => {
        const listener = () => {
          if (peer.iceGatheringState === 'complete') { peer.removeEventListener('icegatheringstatechange', listener); resolve(); }
        };
        peer.addEventListener('icegatheringstatechange', listener); listener();
      });
      return peer.localDescription;
    }
    const run = async () => {
      await b.setRemoteDescription(await gather(a, await a.createOffer()));
      await a.setRemoteDescription(await gather(b, await b.createAnswer()));
      await opened;
      const frames = F.encodeReliable(payload, 128, 1024);
      for (const frame of frames) reliable.send(frame);
      unreliable.send(F.encodeUnreliable(unreliablePayload, 128, 1024)[0]);
      await incoming;
      return {channels: 2, fragments: frames.length, bytes: payload.length};
    };
    const deadline = new Promise((_, reject) => { timer = setTimeout(() => reject(new Error('тайм-аут')), 15000); });
    return await Promise.race([run(), deadline]);
  } finally {
    clearTimeout(timer);
    for (const ch of channels) ch.close();
    for (const peer of peers) peer.close();
  }
}

const frameButton = document.getElementById('run-framing');
const frameStatus = document.getElementById('framing-status');
frameButton.addEventListener('click', async () => {
  frameButton.disabled = true;
  frameStatus.textContent = 'Проверка…';
  try {
    const result = await probeNetherNetFraming();
    frameStatus.textContent = `Успешно: ${result.channels} канала, ${result.fragments} фрагмента, ${result.bytes} байт.`;
  } catch (error) {
    frameStatus.textContent = `Не удалось: ${error.message}`;
  } finally { frameButton.disabled = false; }
});

// One-shot synthetic path: local WebRTC -> Android port -> WebRTC echo.
// The Android app validates a single fixed payload; this is not a general bridge.
const bridgeButton = document.getElementById('run-bridge');
const bridgeStatus = document.getElementById('bridge-status');
let testBridge = null;
let bridgeStarted = false;
window.addEventListener('message', event => {
  if (testBridge || event.data !== 'starling-synthetic-bridge-v1' || event.ports.length !== 1) return;
  testBridge = event.ports[0];
  bridgeStatus.textContent = 'Готово к проверке';
  bridgeButton.disabled = false;
});

async function probeWebRtcAndroidBridge(port) {
  const F = globalThis.NethernetFrames;
  if (typeof RTCPeerConnection !== 'function' || !F) throw new Error('WebRTC недоступен');
  const payload = Uint8Array.from({length: 512}, (_, i) => i % 251);
  const encoded = btoa(String.fromCharCode(...payload));
  const peers = [], channels = [];
  const toNative = new F.ReliableReceiver(128, 1024, 10000);
  const fromNative = new F.ReliableReceiver(128, 1024, 10000);
  let deadline, checkTimer;
  try {
    const a = new RTCPeerConnection({iceServers: []}); peers.push(a);
    const b = new RTCPeerConnection({iceServers: []}); peers.push(b);
    let inputArrived = false, nativeResponded = false, receiverChannel;
    let finish, fail;
    const received = new Promise((resolve, reject) => { finish = resolve; fail = reject; });
    received.catch(() => {}); // The negotiation promise may still be pending.
    const validate = data => data.length === payload.length && !data.some((x, i) => x !== payload[i]);
    b.ondatachannel = event => {
      const ch = event.channel; channels.push(ch); receiverChannel = ch; ch.binaryType = 'arraybuffer';
      if (ch.label !== 'ReliableDataChannel' || !ch.ordered || ch.maxRetransmits !== null) return fail(new Error('неверный канал'));
      ch.onmessage = event => {
        try {
          if (!(event.data instanceof ArrayBuffer) || inputArrived) throw new Error('неверные данные WebRTC');
          const message = toNative.accept(new Uint8Array(event.data), performance.now());
          if (message !== null) {
            if (!validate(message)) throw new Error('данные WebRTC изменились');
            inputArrived = true;
            port.postMessage('bytes:' + btoa(String.fromCharCode(...message)));
          }
        } catch (e) { fail(e); }
      };
      ch.onerror = () => fail(new Error('ошибка канала WebRTC'));
    };
    const outgoing = a.createDataChannel('ReliableDataChannel', {ordered: true}); channels.push(outgoing);
    outgoing.binaryType = 'arraybuffer';
    outgoing.onmessage = event => {
      try {
        if (!(event.data instanceof ArrayBuffer) || !nativeResponded) throw new Error('неожиданный ответ WebRTC');
        const message = fromNative.accept(new Uint8Array(event.data), performance.now());
        if (message !== null) {
          if (!validate(message)) throw new Error('данные ответа изменились');
          finish({bytes: message.length});
        }
      } catch (e) { fail(e); }
    };
    const opened = new Promise((resolve, reject) => {
      outgoing.onopen = resolve;
      outgoing.onerror = () => reject(new Error('канал WebRTC не открылся'));
    });
    opened.catch(() => {});
    port.onmessage = reply => {
      try {
        if (!inputArrived || nativeResponded || reply.ports.length !== 0 || reply.data !== 'echo:' + encoded || !receiverChannel) throw new Error('неверный ответ Android');
        nativeResponded = true;
        for (const frame of F.encodeReliable(payload, 128, 1024)) receiverChannel.send(frame);
      } catch (e) { fail(e); }
    };
    async function gather(peer, description) {
      await peer.setLocalDescription(description);
      if (peer.iceGatheringState !== 'complete') await new Promise(resolve => {
        const listener = () => {
          if (peer.iceGatheringState === 'complete') { peer.removeEventListener('icegatheringstatechange', listener); resolve(); }
        };
        peer.addEventListener('icegatheringstatechange', listener); listener();
      });
      return peer.localDescription;
    }
    const run = async () => {
      await b.setRemoteDescription(await gather(a, await a.createOffer()));
      await a.setRemoteDescription(await gather(b, await b.createAnswer()));
      await opened;
      for (const frame of F.encodeReliable(payload, 128, 1024)) outgoing.send(frame);
      return await received;
    };
    checkTimer = setInterval(() => {
      try { toNative.checkTimeout(performance.now()); fromNative.checkTimeout(performance.now()); }
      catch (e) { fail(e); }
    }, 100);
    const timeout = new Promise((_, reject) => { deadline = setTimeout(() => reject(new Error('тайм-аут')), 20000); });
    return await Promise.race([run(), timeout]);
  } finally {
    clearTimeout(deadline); clearInterval(checkTimer);
    for (const ch of channels) ch.close();
    for (const peer of peers) peer.close();
    port.close();
  }
}

bridgeButton.addEventListener('click', async () => {
  if (!testBridge || bridgeStarted) return;
  bridgeStarted = true;
  bridgeButton.disabled = true;
  bridgeStatus.textContent = 'Проверка…';
  try {
    const result = await probeWebRtcAndroidBridge(testBridge);
    bridgeStatus.textContent = `Успешно: ${result.bytes} байт через WebRTC и Android.`;
  } catch (error) {
    bridgeStatus.textContent = `Не удалось: ${error.message}`;
  }
});

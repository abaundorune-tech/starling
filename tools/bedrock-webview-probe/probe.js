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

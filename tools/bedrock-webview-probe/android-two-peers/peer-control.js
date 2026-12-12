'use strict';
// Bundled, fixed test only. SDP never leaves the device or enters logs.
window.addEventListener('message', event => {
  if (event.data !== 'synthetic-peer-v1' || event.ports.length !== 1) return;
  const port = event.ports[0];
  let role = null;
  let stage = 0;
  let operator = null, expectedPin = null;
  let phase = 'init';
  const pending = new Map();
  let settingsChannel = null, settingsDone = false, settingsVerified = false, settingsRequested = false, nativeRequest = null;
  let plainChannel = null, plainRequested = false, plainFrame = null, plainVerified = false;
  let receivedPlainFrames = 0;
  globalThis.syntheticRawFrame = (channel, frame) => {
    if (role !== 'A' || channel !== reliable) return false;
    if (settingsRequested && !settingsVerified) {
      if (settingsDone || frame.length === 0 || frame.length > 128) throw new Error('settings frame');
      settingsDone = true;
      port.postMessage('settings-response:' + toBase64(frame)); return true;
    }
    if (plainRequested && !plainVerified) {
      if (++receivedPlainFrames > 2 || frame.length === 0 || frame.length > 128) throw new Error('plain frame');
      port.postMessage('plain-response:' + toBase64(frame)); return true;
    }
    return false;
  };
  function toBase64(bytes) { let s = ''; for (const b of bytes) s += String.fromCharCode(b); return btoa(s); }
  function fromBase64(text) { return Uint8Array.from(atob(text), c => c.charCodeAt(0)); }
  globalThis.syntheticExtraMessage = (channel, data) => {
    if (role === 'B' && !settingsRequested) {
      settingsRequested = true; settingsChannel = channel;
      port.postMessage('settings:' + toBase64(data));
    } else if (role === 'B' && settingsRequested && !plainRequested) {
      plainRequested = true; plainChannel = channel;
      port.postMessage('batch:' + toBase64(data));
    } else throw new Error('unexpected settings message');
  };
  let sequence = 0;
  globalThis.syntheticNativeEcho = (channel, frame) => {
    if (role !== 'B' || pending.size >= 8) throw new Error('echo gate');
    const id = sequence++;
    let raw = '';
    for (const byte of frame) raw += String.fromCharCode(byte);
    const value = btoa(raw);
    pending.set(id, {channel, value});
    port.postMessage(`frame:${id}:${value}`);
  };
  function trace(name) { port.postMessage('trace:' + name); }
  globalThis.syntheticTrace = trace;
  window.addEventListener('error', () => trace('script-error'));
  window.addEventListener('unhandledrejection', () => trace('rejection'));
  function fail() { try { port.postMessage('fail:' + phase); } finally { closePeer(); port.close(); } }
  async function handle(data) {
    try {
      if (data === 'settings-verified' && role === 'A' && stage === 2 && settingsDone && !settingsVerified) {
        settingsVerified = true;
      } else if (data.startsWith('plain-request:') && role === 'A' && stage === 2 && plainRequested && !plainFrame) {
        const value = data.substring('plain-request:'.length);
        if (!/^[A-Za-z0-9+/]+={0,2}$/.test(value) || toBase64(fromBase64(value)) !== value) throw new Error('plain encoding');
        plainFrame = fromBase64(value);
        if (toBase64(plainFrame) !== 'AP7/AlUB') throw new Error('plain frame');
      } else if (data === 'plain-verified' && role === 'A' && stage === 2 && plainRequested && !plainVerified) {
        plainVerified = true;
      } else if (data.startsWith('batch-result:') && role === 'B' && stage === 2 && plainChannel) {
        const value = data.substring('batch-result:'.length);
        const batch = fromBase64(value);
        if (toBase64(batch) !== value || batch.length !== 204 || batch[0] !== 0xfe || batch[1] !== 0xff || batch[2] !== 0xc8 || batch[3] !== 1 || batch[4] !== 0x55 || batch.some((b,i) => i >= 5 && b !== i - 4)) throw new Error('batch fixture');
        const frames = NethernetFrames.encodeReliable(batch,128,1024);
        if (frames.length !== 2 || frames[0][0] !== 1 || frames[1][0] !== 0) throw new Error('batch fragments');
        for (const frame of frames) plainChannel.send(frame);
        plainChannel = null;
      } else if (data.startsWith('native-request:') && role === 'A' && stage === 2 && !nativeRequest) {
        const value = data.substring('native-request:'.length);
        if (!/^[A-Za-z0-9+/]+={0,2}$/.test(value) || toBase64(fromBase64(value)) !== value) throw new Error('native request encoding');
        nativeRequest = fromBase64(value);
        const expected = BedrockSettings.request(2225);
        if (nativeRequest.length !== expected.length+1 || nativeRequest[0] !== 0 || expected.some((v,i) => nativeRequest[i+1] !== v)) throw new Error('native request');
      } else if (data.startsWith('settings-result:') && role === 'B' && stage === 2 && settingsChannel) {
        const value = data.substring('settings-result:'.length);
        if (!/^[A-Za-z0-9+/]+={0,2}$/.test(value) || toBase64(fromBase64(value)) !== value) throw new Error('settings encoding');
        for (const frame of NethernetFrames.encodeReliable(fromBase64(value), 128, 1024)) settingsChannel.send(frame);
        settingsChannel = null;
      } else if (data.startsWith('echo:') && role === 'B' && stage === 2) {
        const match = /^echo:(\d{1,2}):([A-Za-z0-9+/]+={0,2})$/.exec(data);
        if (!match) throw new Error('echo shape');
        const id = Number(match[1]), original = pending.get(id);
        if (!original || original.value !== match[2]) throw new Error('echo mismatch');
        pending.delete(id);
        original.channel.send(Uint8Array.from(atob(match[2]), x => x.charCodeAt(0)));
      } else if (stage === 0 && data.startsWith('start:A:') && /^[A-Za-z0-9_-]{43}$/.test(data.substring(8))) {
        role = 'A'; stage = 1; expectedPin = data.substring(8); trace('start-a');
        phase = 'gather-offer';
        port.postMessage('offer:' + await makeOffer());
      } else if (stage === 0 && data === 'start:B') {
        role = 'B'; stage = 1;
        phase = 'create-key'; trace('create-key');
        operator = await SyntheticIdentity.createOperator();
        // Native test harness transfers this pin separately from the SDP relay.
        // Both are local test components; this does not establish real trust.
        trace('key-created'); port.postMessage('started:' + operator.pin);
      } else if (role === 'B' && stage === 1 && data.startsWith('offer:')) {
        stage = 2;
        phase = 'make-answer'; trace('make-answer');
        const answer = await acceptOffer(data.substring(6));
        const now = Math.floor(Date.now() / 1000);
        phase = 'sign-answer'; trace('sign-answer');
        port.postMessage('answer:' + await operator.issue(answer, now, now + 60));
        phase = 'wait-data';
        const result = await waitReceived();
        if (result.reliableBytes !== 400 || result.unreliableBytes !== 3) throw new Error('payload');
        port.postMessage('done');
      } else if (role === 'A' && stage === 1 && data.startsWith('answer:')) {
        stage = 2;
        phase = 'verify-answer'; trace('verify-answer');
        const signed = data.substring(7);
        const now = Math.floor(Date.now() / 1000);
        const badPin = (expectedPin[0] === 'A' ? 'B' : 'A') + expectedPin.substring(1);
        let rejects = 0;
        for (const [answer, pin, time] of [
          [signed, badPin, now],
          [signed.replace(/a=fingerprint:sha-256 [0-9A-F]/, m => m.slice(0, -1) + (m.endsWith('A') ? 'B' : 'A')), expectedPin, now],
          [signed.replace(/a=identity:[^\r\n]*\r\n/, ''), expectedPin, now],
          [signed, expectedPin, now + 61]
        ]) {
          try { await SyntheticIdentity.verifyAnswer(answer, pin, time); }
          catch (_) { rejects++; }
        }
        if (rejects !== 4) throw new Error('negative identity case accepted');
        // Only the verified, stripped answer is ever handed to WebRTC.
        const verifiedAnswer = await SyntheticIdentity.verifyAnswer(signed, expectedPin, now);
        port.postMessage('verified'); // test-only signal, not independent trust
        await acceptAnswer(verifiedAnswer);
        phase = 'wait-echo'; trace('wait-echo');
        const sent = await sendProbe();
        const result = await waitReceived();
        if (sent.fragments !== 4 || result.reliableBytes !== 400 || result.unreliableBytes !== 3) throw new Error('payload');
        phase = 'wait-settings'; trace('wait-settings'); settingsRequested = true;
        const end = performance.now() + 15000;
        while (!nativeRequest) {
          if (receiveState.error || performance.now() >= end) throw new Error('native request timeout');
          await new Promise(resolve => setTimeout(resolve, 50));
        }
        reliable.send(nativeRequest); // local admission; not remote delivery
        port.postMessage('request-sent');
        while (!settingsVerified) {
          if (receiveState.error || performance.now() >= end) throw new Error('settings timeout');
          await new Promise(resolve => setTimeout(resolve, 50));
        }
        phase = 'wait-plain'; trace('wait-plain'); plainRequested = true;
        port.postMessage('plain-start');
        while (!plainFrame) {
          if (receiveState.error || performance.now() >= end) throw new Error('plain request timeout');
          await new Promise(resolve => setTimeout(resolve, 50));
        }
        reliable.send(plainFrame); port.postMessage('plain-sent');
        while (!plainVerified) {
          if (receiveState.error || performance.now() >= end) throw new Error('plain response timeout');
          await new Promise(resolve => setTimeout(resolve, 50));
        }
        port.postMessage('done');
      } else if (data === 'close') { closePeer(); port.close(); }
      else throw new Error('order');
    } catch (_) { fail(); }
  }
  port.onmessage = event => { if (typeof event.data !== 'string' || event.ports.length) fail(); else handle(event.data); };
  port.start();
  port.postMessage('ready');
}, {once: true});

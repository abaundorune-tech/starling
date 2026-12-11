'use strict';
// Bundled, fixed test only. SDP never leaves the device or enters logs.
window.addEventListener('message', event => {
  if (event.data !== 'synthetic-peer-v1' || event.ports.length !== 1) return;
  const port = event.ports[0];
  let role = null;
  let stage = 0;
  function fail() { try { port.postMessage('fail'); } finally { closePeer(); port.close(); } }
  async function handle(data) {
    try {
      if (stage === 0 && data === 'start:A') {
        role = 'A'; stage = 1;
        port.postMessage('offer:' + await makeOffer());
      } else if (stage === 0 && data === 'start:B') {
        role = 'B'; stage = 1;
        port.postMessage('started');
      } else if (role === 'B' && stage === 1 && data.startsWith('offer:')) {
        stage = 2;
        const answer = await acceptOffer(data.substring(6));
        port.postMessage('answer:' + answer);
        const result = await waitReceived();
        if (result.reliableBytes !== 400 || result.unreliableBytes !== 3) throw new Error('payload');
        port.postMessage('done');
      } else if (role === 'A' && stage === 1 && data.startsWith('answer:')) {
        stage = 2;
        await acceptAnswer(data.substring(7));
        const sent = await sendProbe();
        const result = await waitReceived();
        if (sent.fragments !== 4 || result.reliableBytes !== 400 || result.unreliableBytes !== 3) throw new Error('payload');
        port.postMessage('done');
      } else if (data === 'close') { closePeer(); port.close(); }
      else throw new Error('order');
    } catch (_) { fail(); }
  }
  port.onmessage = event => { if (typeof event.data !== 'string' || event.ports.length) fail(); else handle(event.data); };
  port.start();
  port.postMessage('ready');
}, {once: true});

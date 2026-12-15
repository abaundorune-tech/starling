'use strict';
// Synthetic fixed-shape identity laboratory. Not a production verifier, trust
// store, login mechanism, or a general JWT/SDP implementation. No real keys.
// Wire reference: https://mojang.github.io/bedrock-protocol-docs/guides/nether-net-onboarding-guide/
(function (root) {
  const enc = new TextEncoder();
  const dec = new TextDecoder('utf-8', {fatal: true});
  const JWT_HEAD = url(enc.encode('{"alg":"ES384","typ":"JWT"}'));
  const JWS_HEAD = url(enc.encode('{"alg":"ES384"}'));
  const MAX_SDP = 65536;
  function base(bytes) { let s = ''; for (const b of bytes) s += String.fromCharCode(b); return btoa(s); }
  function url(bytes) { return base(bytes).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, ''); }
  function unbase(text, mode, max) {
    if (typeof text !== 'string' || !text || text.length > max) throw new Error('encoding');
    if (mode === 'base64' ? (!/^[A-Za-z0-9+/]*={0,2}$/.test(text) || text.length % 4 !== 0)
                          : (!/^[A-Za-z0-9_-]+$/.test(text) || text.length % 4 === 1)) throw new Error('encoding');
    const padded = mode === 'base64' ? text : text.replace(/-/g, '+').replace(/_/g, '/') + '='.repeat((4 - text.length % 4) % 4);
    const raw = atob(padded);
    const bytes = Uint8Array.from(raw, x => x.charCodeAt(0));
    if ((mode === 'base64' ? base(bytes) : url(bytes)) !== text) throw new Error('noncanonical encoding');
    return bytes;
  }
  function object(text) {
    const o = JSON.parse(text);
    if (!o || typeof o !== 'object' || Array.isArray(o) || JSON.stringify(o) !== text) throw new Error('unsupported JSON');
    return o;
  }
  function shape(o, keys) {
    if (!o || typeof o !== 'object' || Array.isArray(o) || Object.keys(o).sort().join(',') !== keys) throw new Error('fields');
  }
  function publicKey(jwk) {
    shape(jwk, 'crv,kty,x,y');
    if (jwk.kty !== 'EC' || jwk.crv !== 'P-384' || unbase(jwk.x, 'url', 128).length !== 48 || unbase(jwk.y, 'url', 128).length !== 48) throw new Error('key');
    return {crv: jwk.crv, kty: jwk.kty, x: jwk.x, y: jwk.y};
  }
  async function pinFor(jwk) {
    return url(new Uint8Array(await crypto.subtle.digest('SHA-256', enc.encode(JSON.stringify(publicKey(jwk))))));
  }
  function linesFor(sdp) {
    if (typeof sdp !== 'string' || enc.encode(sdp).length > MAX_SDP || !sdp.endsWith('\r\n') || /\r(?!\n)|(?<!\r)\n/.test(sdp)) throw new Error('sdp');
    const lines = sdp.split('\r\n');
    const media = lines.findIndex(line => line.startsWith('m='));
    if (media < 0) throw new Error('media');
    return {lines, media};
  }
  function fingerprintPayload(sdp) {
    const {lines} = linesFor(sdp);
    const f = [];
    for (const line of lines) {
      if (!line.startsWith('a=fingerprint:')) continue;
      const m = /^a=fingerprint:(sha-256) ((?:[0-9A-F]{2}:){31}[0-9A-F]{2})$/.exec(line);
      if (!m || f.length >= 8) throw new Error('fingerprint');
      f.push({algorithm: m[1], digest: m[2]});
    }
    if (!f.length) throw new Error('fingerprint');
    return enc.encode(JSON.stringify({fingerprint: f}));
  }
  async function sign(privateKey, input) {
    const sig = new Uint8Array(await crypto.subtle.sign({name:'ECDSA', hash:'SHA-384'}, privateKey, enc.encode(input)));
    if (sig.length !== 96) throw new Error('signature format');
    return url(sig);
  }
  async function verifySig(key, signature, input) {
    const bytes = unbase(signature, 'url', 256);
    if (bytes.length !== 96 || !await crypto.subtle.verify({name:'ECDSA', hash:'SHA-384'}, key, bytes, enc.encode(input))) throw new Error('signature');
  }
  async function createOperator() {
    const pair = await crypto.subtle.generateKey({name:'ECDSA', namedCurve:'P-384'}, true, ['sign','verify']);
    const exported = await crypto.subtle.exportKey('jwk', pair.publicKey);
    const key = publicKey({crv:exported.crv, kty:exported.kty, x:exported.x, y:exported.y});
    const pin = await pinFor(key);
    return {
      pin,
      async issue(sdp, iat, exp) {
        if (!Number.isSafeInteger(iat) || !Number.isSafeInteger(exp)) throw new Error('time');
        const {lines, media} = linesFor(sdp);
        if (lines.some(x => x.startsWith('a=identity:'))) throw new Error('identity');
        const body = url(enc.encode(JSON.stringify({cpk:key, exp, iat})));
        const tokenInput = `${JWT_HEAD}.${body}`;
        const token = `${tokenInput}.${await sign(pair.privateKey, tokenInput)}`;
        const payload = url(fingerprintPayload(sdp));
        const signature = await sign(pair.privateKey, `${JWS_HEAD}.${payload}`);
        const assertion = JSON.stringify({fingerprints:`${JWS_HEAD}..${signature}`, token});
        const envelope = base(enc.encode(JSON.stringify({assertion,idp:{domain:'synthetic.invalid',protocol:'default'}})));
        lines.splice(media, 0, `a=identity:${envelope}`);
        const signed = lines.join('\r\n');
        if (enc.encode(signed).length > MAX_SDP) throw new Error('sdp');
        return signed;
      },
    };
  }
  async function verifyAnswer(sdp, expectedPin, now) {
    if (!Number.isSafeInteger(now) || now < 0 || unbase(expectedPin, 'url', 128).length !== 32) throw new Error('pin/time');
    const {lines, media} = linesFor(sdp);
    const found = lines.map((line, index) => ({line,index})).filter(x => x.line.startsWith('a=identity:'));
    if (found.length !== 1 || found[0].index >= media) throw new Error('identity');
    const envelope = object(dec.decode(unbase(found[0].line.slice(11), 'base64', 24576)));
    shape(envelope, 'assertion,idp'); shape(envelope.idp, 'domain,protocol');
    if (envelope.idp.domain !== 'synthetic.invalid' || envelope.idp.protocol !== 'default' || typeof envelope.assertion !== 'string') throw new Error('idp');
    const assertion = object(envelope.assertion); shape(assertion, 'fingerprints,token');
    if (typeof assertion.token !== 'string' || assertion.token.length > 8192) throw new Error('token');
    const parts = assertion.token.split('.');
    if (parts.length !== 3 || parts[0] !== JWT_HEAD) throw new Error('jwt');
    const claims = object(dec.decode(unbase(parts[1], 'url', 4096))); shape(claims, 'cpk,exp,iat');
    const jwk = publicKey(claims.cpk);
    if (!Number.isSafeInteger(claims.iat) || !Number.isSafeInteger(claims.exp) || claims.iat < 0 || claims.iat > now+30 || claims.exp <= now || claims.exp < claims.iat || claims.exp-claims.iat > 300) throw new Error('lifetime');
    if (await pinFor(jwk) !== expectedPin) throw new Error('pin mismatch');
    const key = await crypto.subtle.importKey('jwk', jwk, {name:'ECDSA',namedCurve:'P-384'}, false, ['verify']);
    await verifySig(key, parts[2], `${parts[0]}.${parts[1]}`);
    if (typeof assertion.fingerprints !== 'string' || assertion.fingerprints.length > 1024) throw new Error('proof');
    const proof = assertion.fingerprints.split('.');
    if (proof.length !== 3 || proof[0] !== JWS_HEAD || proof[1] !== '') throw new Error('proof');
    await verifySig(key, proof[2], `${JWS_HEAD}.${url(fingerprintPayload(sdp))}`);
    lines.splice(found[0].index, 1);
    return lines.join('\r\n');
  }
  const api = Object.freeze({createOperator, verifyAnswer});
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  else root.SyntheticIdentity = api;
})(globalThis);

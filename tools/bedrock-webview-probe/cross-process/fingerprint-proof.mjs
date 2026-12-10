// TEST LAB ONLY: a deliberately narrow ES384 detached fingerprint proof.
// This is not a NetherNet identity verifier or a production trust API.
// Format reference: public NetherNet HTTP Signaling guide, section 5.1.
import {createPublicKey, verify} from 'node:crypto';

const MAX_SDP_BYTES = 65536;
const MAX_FINGERPRINTS = 8;
const HEADER = Buffer.from('{"alg":"ES384"}', 'utf8').toString('base64url');

function decodeCanonical(text, expectedSize) {
  if (typeof text !== 'string' || !/^[A-Za-z0-9_-]+$/.test(text) || text.length % 4 === 1) throw new Error('invalid base64url');
  const data = Buffer.from(text, 'base64url');
  if (data.length !== expectedSize || data.toString('base64url') !== text) throw new Error('invalid base64url length or encoding');
  return data;
}

// Accept only ASCII sha-256 fingerprint lines and preserve their exact order
// and case; rejecting other legitimate SDP variants is intentional here.
export function fingerprintPayload(sdp) {
  if (typeof sdp !== 'string' || Buffer.byteLength(sdp, 'utf8') > MAX_SDP_BYTES || /\r(?!\n)/.test(sdp)) throw new Error('invalid SDP');
  const fingerprints = [];
  for (const line of sdp.split(/\r?\n/)) {
    if (!line.startsWith('a=fingerprint:')) continue;
    const match = /^a=fingerprint:(sha-256) ((?:[0-9A-F]{2}:){31}[0-9A-F]{2})$/.exec(line);
    if (!match || fingerprints.length >= MAX_FINGERPRINTS) throw new Error('unsupported fingerprint');
    fingerprints.push({algorithm: match[1], digest: match[2]});
  }
  if (!fingerprints.length) throw new Error('no fingerprint');
  return Buffer.from(JSON.stringify({fingerprint: fingerprints}), 'utf8');
}

// `pinnedJwk` is supplied out-of-band by the local test, not extracted from
// an untrusted token. Signature validity does not establish server trust.
export function verifyTestProof(sdp, detachedJws, pinnedJwk) {
  if (!pinnedJwk || Object.keys(pinnedJwk).sort().join(',') !== 'crv,kty,x,y' || pinnedJwk.kty !== 'EC' || pinnedJwk.crv !== 'P-384') throw new Error('invalid test key');
  decodeCanonical(pinnedJwk.x, 48);
  decodeCanonical(pinnedJwk.y, 48);
  if (typeof detachedJws !== 'string' || detachedJws.length > 1024) throw new Error('invalid proof');
  const parts = detachedJws.split('.');
  if (parts.length !== 3 || parts[0] !== HEADER || parts[1] !== '') throw new Error('unsupported proof header');
  const signature = decodeCanonical(parts[2], 96);
  const payload = fingerprintPayload(sdp).toString('base64url');
  const input = Buffer.from(`${HEADER}.${payload}`, 'ascii');
  const key = createPublicKey({key: pinnedJwk, format: 'jwk'});
  return verify('sha384', input, {key, dsaEncoding: 'ieee-p1363'}, signature);
}

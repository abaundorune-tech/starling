// SYNTHETIC TEST LAB ONLY. Not a production identity parser, trust store,
// authorization flow, or Minecraft-compatible implementation.
// Wire-format reference: public NetherNet HTTP Signaling guide, section 5.2.
import {createHash, createPublicKey, generateKeyPairSync, sign, timingSafeEqual, verify} from 'node:crypto';
import {fingerprintPayload, verifyTestProof} from './fingerprint-proof.mjs';

const JWT_HEADER = Buffer.from('{"alg":"ES384","typ":"JWT"}').toString('base64url');
const JWS_HEADER = Buffer.from('{"alg":"ES384"}').toString('base64url');
const MAX_SDP = 65536;
const utf8 = new TextDecoder('utf-8', {fatal: true});

function decode64(text, kind, max) {
  if (typeof text !== 'string' || !text || text.length > max) throw new Error('invalid encoding');
  if (kind === 'base64' && (!/^[A-Za-z0-9+/]*={0,2}$/.test(text) || text.length % 4 !== 0)) throw new Error('invalid base64');
  if (kind === 'base64url' && (!/^[A-Za-z0-9_-]+$/.test(text) || text.length % 4 === 1)) throw new Error('invalid base64url');
  const bytes = Buffer.from(text, kind);
  if (bytes.toString(kind) !== text) throw new Error('noncanonical encoding');
  return bytes;
}
function canonicalObject(text) {
  const value = JSON.parse(text);
  // For the deliberately fixed synthetic fixtures this also rejects duplicate
  // JSON members. It is NOT a general canonical-JSON or JWT implementation.
  if (!value || typeof value !== 'object' || Array.isArray(value) || JSON.stringify(value) !== text) throw new Error('unsupported JSON');
  return value;
}
function shape(object, keys) {
  if (!object || typeof object !== 'object' || Array.isArray(object) || Object.keys(object).sort().join(',') !== keys) throw new Error('unexpected fields');
}
function validatePublicJwk(jwk) {
  shape(jwk, 'crv,kty,x,y');
  if (jwk.kty !== 'EC' || jwk.crv !== 'P-384' || decode64(jwk.x, 'base64url', 128).length !== 48 || decode64(jwk.y, 'base64url', 128).length !== 48) throw new Error('invalid test key');
  // Use the JWK thumbprint key order (RFC 7638), independent of input order.
  return {crv: jwk.crv, kty: jwk.kty, x: jwk.x, y: jwk.y};
}
function thumbprint(jwk) {
  return createHash('sha256').update(JSON.stringify(validatePublicJwk(jwk))).digest('base64url');
}
function splitSdp(sdp) {
  if (typeof sdp !== 'string' || Buffer.byteLength(sdp, 'utf8') > MAX_SDP || !sdp.endsWith('\r\n') || /\r(?!\n)|(?<!\r)\n/.test(sdp)) throw new Error('unsupported SDP');
  const lines = sdp.split('\r\n');
  const firstMedia = lines.findIndex(line => line.startsWith('m='));
  if (firstMedia < 0) throw new Error('missing media');
  return {lines, firstMedia};
}
function signedParts(privateKey, payload) {
  const input = `${JWS_HEADER}.${payload.toString('base64url')}`;
  const sig = sign('sha384', Buffer.from(input, 'ascii'), {key: privateKey, dsaEncoding: 'ieee-p1363'});
  return `${JWS_HEADER}..${sig.toString('base64url')}`;
}

// Generates one throwaway key inside the test process. The pin is passed via
// the harness, never trusted from HTTP. No real keys or tokens are supported.
export function createSyntheticOperator() {
  const pair = generateKeyPairSync('ec', {namedCurve: 'secp384r1'});
  const key = validatePublicJwk(pair.publicKey.export({format: 'jwk'}));
  const pin = thumbprint(key);
  return {
    pin,
    issue(sdp, issuedAt, expiresAt) {
      if (!Number.isSafeInteger(issuedAt) || !Number.isSafeInteger(expiresAt)) throw new Error('invalid synthetic time');
      const {lines, firstMedia} = splitSdp(sdp);
      if (lines.some(line => line.startsWith('a=identity:'))) throw new Error('unexpected existing identity');
      const body = Buffer.from(JSON.stringify({cpk: key, exp: expiresAt, iat: issuedAt})).toString('base64url');
      const sig = sign('sha384', Buffer.from(`${JWT_HEADER}.${body}`, 'ascii'), {key: pair.privateKey, dsaEncoding: 'ieee-p1363'});
      const token = `${JWT_HEADER}.${body}.${sig.toString('base64url')}`;
      const fingerprints = signedParts(pair.privateKey, fingerprintPayload(sdp));
      const assertion = JSON.stringify({fingerprints, token});
      const envelope = Buffer.from(JSON.stringify({assertion, idp: {domain: 'synthetic.invalid', protocol: 'default'}})).toString('base64');
      lines.splice(firstMedia, 0, `a=identity:${envelope}`);
      const answer = lines.join('\r\n');
      if (Buffer.byteLength(answer) > MAX_SDP) throw new Error('answer too large');
      return answer;
    },
  };
}

// Returns a cleaned SDP only after every deliberately narrow check and a
// caller-supplied pin match. Self-signatures or display names are not trust.
export function verifySyntheticAnswer(sdp, expectedPin, now) {
  if (!Number.isSafeInteger(now) || now < 0) throw new Error('invalid synthetic time');
  const expectedPinBytes = decode64(expectedPin, 'base64url', 128);
  if (expectedPinBytes.length !== 32) throw new Error('invalid pin');
  const {lines, firstMedia} = splitSdp(sdp);
  const identities = lines.map((line, index) => ({line,index})).filter(({line}) => line.startsWith('a=identity:'));
  if (identities.length !== 1 || identities[0].index >= firstMedia) throw new Error('invalid identity position/count');
  const encoded = identities[0].line.slice('a=identity:'.length);
  const envelope = canonicalObject(utf8.decode(decode64(encoded, 'base64', 24576)));
  shape(envelope, 'assertion,idp');
  shape(envelope.idp, 'domain,protocol');
  if (envelope.idp.domain !== 'synthetic.invalid' || envelope.idp.protocol !== 'default' || typeof envelope.assertion !== 'string') throw new Error('unexpected identity provider');
  const assertion = canonicalObject(envelope.assertion);
  shape(assertion, 'fingerprints,token');
  if (typeof assertion.token !== 'string' || assertion.token.length > 8192) throw new Error('invalid token');
  const parts = assertion.token.split('.');
  if (parts.length !== 3 || parts[0] !== JWT_HEADER) throw new Error('unexpected JWT header');
  const claims = canonicalObject(utf8.decode(decode64(parts[1], 'base64url', 4096)));
  shape(claims, 'cpk,exp,iat');
  const key = validatePublicJwk(claims.cpk);
  if (!Number.isSafeInteger(claims.iat) || !Number.isSafeInteger(claims.exp) || claims.iat < 0 || claims.iat > now + 30 || claims.exp <= now || claims.exp < claims.iat || claims.exp - claims.iat > 300) throw new Error('invalid lifetime');
  const actualPin = decode64(thumbprint(key), 'base64url', 128);
  if (!timingSafeEqual(actualPin, expectedPinBytes)) throw new Error('pin mismatch');
  const signature = decode64(parts[2], 'base64url', 256);
  if (signature.length !== 96 || !verify('sha384', Buffer.from(`${parts[0]}.${parts[1]}`, 'ascii'), {key: createPublicKey({key, format:'jwk'}), dsaEncoding:'ieee-p1363'}, signature)) throw new Error('invalid synthetic JWT signature');
  if (!verifyTestProof(sdp, assertion.fingerprints, key)) throw new Error('invalid fingerprint signature');
  lines.splice(identities[0].index, 1);
  return lines.join('\r\n');
}

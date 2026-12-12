// Ephemeral synthetic fixtures only; not real accounts, tokens, or server keys.
import assert from 'node:assert/strict';
import {createSyntheticOperator, verifySyntheticAnswer} from './synthetic-identity.mjs';

const digest = Array.from({length:32}, (_,i) => i.toString(16).padStart(2,'0').toUpperCase()).join(':');
const base = `v=0\r\na=fingerprint:sha-256 ${digest}\r\nm=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\n`;
const now = 2000000000;
const operator = createSyntheticOperator();
const other = createSyntheticOperator();
const signed = operator.issue(base, now, now + 60);
assert.equal(verifySyntheticAnswer(signed, operator.pin, now), base);
// Token rotation does not change the synthetic operator's key pin.
const rotated = operator.issue(base, now + 1, now + 61);
assert.equal(verifySyntheticAnswer(rotated, operator.pin, now + 1), base);
assert.notEqual(rotated, signed);
assert.throws(() => verifySyntheticAnswer(signed, other.pin, now), /pin mismatch/);
assert.throws(() => verifySyntheticAnswer(signed, '', now));
assert.throws(() => verifySyntheticAnswer(base, operator.pin, now));
assert.throws(() => verifySyntheticAnswer(signed, operator.pin, now + 60), /lifetime/);
assert.throws(() => verifySyntheticAnswer(operator.issue(base, now + 31, now + 100), operator.pin, now), /lifetime/);
assert.throws(() => verifySyntheticAnswer(operator.issue(base, now, now + 301), operator.pin, now), /lifetime/);
assert.throws(() => verifySyntheticAnswer(signed.replace('00:01:', '01:01:'), operator.pin, now), /fingerprint/);
assert.throws(() => verifySyntheticAnswer(signed, operator.pin, NaN));
assert.throws(() => operator.issue(signed, now, now + 60));

const identity = signed.match(/a=identity:([^\r\n]+)\r\n/)[1];
const envelope = () => JSON.parse(Buffer.from(identity, 'base64').toString('utf8'));
const writeEnvelope = obj => signed.replace(identity, Buffer.from(JSON.stringify(obj)).toString('base64'));
const mutate = change => {
  const obj = envelope();
  const assertion = JSON.parse(obj.assertion);
  change(obj, assertion);
  obj.assertion = JSON.stringify(assertion);
  return writeEnvelope(obj);
};
const alter = text => (text[0] === 'A' ? 'B' : 'A') + text.slice(1);
assert.throws(() => verifySyntheticAnswer(mutate((_, a) => {
  const p = a.token.split('.'); p[2] = alter(p[2]); a.token = p.join('.');
}), operator.pin, now), /signature/);
assert.throws(() => verifySyntheticAnswer(mutate((_, a) => {
  const p = a.token.split('.'); p[0] = Buffer.from('{"alg":"none"}').toString('base64url'); a.token = p.join('.');
}), operator.pin, now));
assert.throws(() => verifySyntheticAnswer(mutate((_, a) => {
  const p = a.token.split('.');
  const claims = JSON.parse(Buffer.from(p[1], 'base64url').toString('utf8'));
  claims.exp += 1;
  p[1] = Buffer.from(JSON.stringify(claims)).toString('base64url');
  a.token = p.join('.');
}), operator.pin, now), /signature/);
assert.throws(() => verifySyntheticAnswer(mutate((_, a) => {
  const p = a.token.split('.');
  const claims = JSON.parse(Buffer.from(p[1], 'base64url').toString('utf8'));
  const duplicate = JSON.stringify(claims).replace('"iat":', '"iat":0,"iat":');
  p[1] = Buffer.from(duplicate).toString('base64url');
  a.token = p.join('.');
}), operator.pin, now), /JSON/);
assert.throws(() => verifySyntheticAnswer(mutate((_, a) => {
  const p = a.fingerprints.split('.'); p[2] = alter(p[2]); a.fingerprints = p.join('.');
}), operator.pin, now), /fingerprint/);
assert.throws(() => verifySyntheticAnswer(mutate((obj) => { obj.idp.domain = 'other.invalid'; }), operator.pin, now));
assert.throws(() => verifySyntheticAnswer(signed.replace(`a=identity:${identity}`, 'a=identity:!!!'), operator.pin, now));
assert.throws(() => verifySyntheticAnswer(signed.replace(`a=identity:${identity}\r\n`, `a=identity:${identity}\r\na=identity:${identity}\r\n`), operator.pin, now));
assert.throws(() => verifySyntheticAnswer(signed.replace(`a=identity:${identity}\r\n`, '').replace(/(m=[^\r]+\r\n)/, `$1a=identity:${identity}\r\n`), operator.pin, now));
const duplicatedJson = Buffer.from(`{"assertion":"x","assertion":"x","idp":{}}`).toString('base64');
assert.throws(() => verifySyntheticAnswer(signed.replace(identity, duplicatedJson), operator.pin, now));
assert.throws(() => verifySyntheticAnswer(signed.replace(/\r\n/g, '\n'), operator.pin, now));
assert.throws(() => verifySyntheticAnswer(signed + 'x'.repeat(65536), operator.pin, now));
console.log('Synthetic pinned operator assertion and negative cases passed');

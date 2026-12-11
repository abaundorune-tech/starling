'use strict';
// Initial unencrypted protocol-2225 RequestNetworkSettings experiment only.
// Not Login, compression framing, a game codec, or a compatibility guarantee.
// Format: https://minecraft.wiki/w/Bedrock_Edition_protocol/Packets
(function (root) {
  const MAX = 65536;
  function varint(value, out) {
    do { let byte = value & 0x7f; value >>>= 7; out.push(byte | (value ? 0x80 : 0)); } while (value);
  }
  function readVar(bytes, cursor) {
    let n = 0;
    for (let i = 0; i < 5; i++) {
      if (cursor.pos >= bytes.length) throw new Error('truncated varint');
      const b = bytes[cursor.pos++];
      if (i === 4 && (b & 0xf0)) throw new Error('varint overflow');
      n = (n | ((b & 0x7f) << (i * 7))) >>> 0;
      if (!(b & 0x80)) return n;
    }
    throw new Error('varint overflow');
  }
  function request(version) {
    if (!Number.isInteger(version) || version < 0 || version > 0x7fffffff) throw new Error('protocol version');
    const packet = []; varint(0xc1, packet);
    packet.push((version >>> 24) & 255, (version >>> 16) & 255, (version >>> 8) & 255, version & 255);
    const out = [0xfe]; varint(packet.length, out); out.push(...packet);
    return Uint8Array.from(out);
  }
  function parseResponse(bytes) {
    if (!(bytes instanceof Uint8Array) || bytes.length < 2 || bytes.length > MAX || bytes[0] !== 0xfe) throw new Error('batch');
    const cursor = {pos: 1};
    const size = readVar(bytes, cursor);
    if (!size || size !== bytes.length - cursor.pos) throw new Error('packet size/count');
    const id = readVar(bytes, cursor);
    if (id > 0x3ff) throw new Error('subclient');
    const left = bytes.length - cursor.pos;
    const view = new DataView(bytes.buffer, bytes.byteOffset + cursor.pos, left);
    if (id === 2 && left === 4) return {kind:'rejected', status:view.getInt32(0, false)};
    if (id !== 0x8f || left !== 10) throw new Error('response');
    const enabled = view.getUint8(4), scalar = view.getFloat32(6, true);
    if (enabled > 1 || !Number.isFinite(scalar)) throw new Error('settings value');
    const algorithm = view.getUint16(2, true);
    if (algorithm !== 0 && algorithm !== 1 && algorithm !== 65535) throw new Error('unsupported compression');
    return {kind:'settings', threshold:view.getUint16(0, true), algorithm,
      throttle:enabled === 1, throttleThreshold:view.getUint8(5), throttleScalar:scalar};
  }
  const api = Object.freeze({request, parseResponse});
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  else root.BedrockSettings = api;
})(globalThis);

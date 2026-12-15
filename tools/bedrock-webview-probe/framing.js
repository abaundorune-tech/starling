'use strict';

// Experimental framing based on the public NetherNet onboarding guide:
// https://mojang.github.io/bedrock-protocol-docs/guides/nether-net-onboarding-guide/
// No authentication, transport, Bedrock packet codec, or trust policy is here.
// These conservative limits are probe limits, not negotiated protocol limits.
(function (root) {
  const HARD_FRAME_BYTES = 65536;
  const HARD_MESSAGE_BYTES = 4 * 1024 * 1024;
  const HARD_TIMEOUT_MS = 30000;

  function positiveInt(value, max, name) {
    if (!Number.isSafeInteger(value) || value < 1 || value > max) throw new RangeError(name);
  }
  function limits(frameBytes, messageBytes) {
    positiveInt(frameBytes, HARD_FRAME_BYTES, 'frame limit');
    if (frameBytes < 2) throw new RangeError('frame must leave space for payload');
    positiveInt(messageBytes, HARD_MESSAGE_BYTES, 'message limit');
  }
  function bytes(value) {
    if (!(value instanceof Uint8Array)) throw new TypeError('expected Uint8Array');
  }
  function encode(payload, frameBytes, messageBytes, reliable) {
    limits(frameBytes, messageBytes);
    bytes(payload);
    if (payload.length > messageBytes) throw new RangeError('message too large');
    const capacity = frameBytes - 1;
    const count = Math.max(1, Math.ceil(payload.length / capacity));
    if (count > 256 || (!reliable && count !== 1)) throw new RangeError('too many fragments');
    const frames = [];
    for (let i = 0; i < count; i++) {
      const start = i * capacity;
      const part = payload.subarray(start, Math.min(start + capacity, payload.length));
      const frame = new Uint8Array(part.length + 1);
      frame[0] = count - 1 - i;
      frame.set(part, 1);
      frames.push(frame);
    }
    return frames;
  }
  function decodeUnreliable(frame, frameBytes, messageBytes) {
    limits(frameBytes, messageBytes);
    bytes(frame);
    if (frame.length < 1 || frame.length > frameBytes || frame[0] !== 0 || frame.length - 1 > messageBytes) {
      throw new RangeError('invalid unreliable frame');
    }
    return frame.slice(1);
  }

  class ReliableReceiver {
    constructor(frameBytes, messageBytes, timeoutMs) {
      limits(frameBytes, messageBytes);
      positiveInt(timeoutMs, HARD_TIMEOUT_MS, 'fragment timeout');
      this.frameBytes = frameBytes;
      this.messageBytes = messageBytes;
      this.timeoutMs = timeoutMs;
      this.parts = [];
      this.total = 0;
      this.expected = null;
      this.deadline = null;
      this.lastTime = null;
      this.poisoned = false;
    }
    fail(reason) {
      this.poisoned = true;
      this.parts = [];
      this.total = 0;
      this.expected = null;
      this.deadline = null;
      throw new Error(reason);
    }
    // The owner must call checkTimeout even if no frames arrive. `now` must
    // come from the same monotonic millisecond clock for the whole session.
    checkTimeout(now) {
      if (this.poisoned) throw new Error('receiver poisoned');
      if (!Number.isFinite(now) || now < 0 || (this.lastTime !== null && now < this.lastTime)) this.fail('invalid clock');
      this.lastTime = now;
      if (this.deadline !== null && now >= this.deadline) this.fail('fragment timeout');
    }
    accept(frame, now) {
      this.checkTimeout(now);
      if (!(frame instanceof Uint8Array) || frame.length < 1 || frame.length > this.frameBytes) this.fail('invalid frame');
      const remaining = frame[0];
      if (this.expected !== null && remaining !== this.expected) this.fail('fragment countdown mismatch');
      const length = frame.length - 1;
      if (this.total + length > this.messageBytes) this.fail('message too large');
      // Copy bytes: callers cannot mutate a partially assembled message.
      this.parts.push(frame.slice(1));
      this.total += length;
      if (remaining > 0) {
        if (this.deadline === null) this.deadline = now + this.timeoutMs;
        this.expected = remaining - 1;
        return null;
      }
      const output = new Uint8Array(this.total);
      let offset = 0;
      for (const part of this.parts) { output.set(part, offset); offset += part.length; }
      this.parts = [];
      this.total = 0;
      this.expected = null;
      this.deadline = null;
      return output;
    }
  }
  const api = Object.freeze({encodeReliable: (p, f, m) => encode(p, f, m, true),
    encodeUnreliable: (p, f, m) => encode(p, f, m, false), decodeUnreliable, ReliableReceiver});
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  else root.NethernetFrames = api;
})(globalThis);

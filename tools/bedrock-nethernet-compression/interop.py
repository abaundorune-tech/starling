#!/usr/bin/env python3
"""Independent stdlib zlib cross-check of raw DEFLATE and the batch envelope."""
import random
import subprocess
import sys
import zlib

binary = sys.argv[1]
def call(mode, data, valid=True):
    p = subprocess.run([binary, mode], input=data.hex(), text=True, capture_output=True)
    if not valid:
        assert p.returncode != 0
        return None
    assert p.returncode == 0, p.stderr
    return bytes.fromhex(p.stdout)

def varint(n):
    result = bytearray()
    while n >= 128:
        result.append((n & 127) | 128)
        n >>= 7
    return bytes(result + bytes([n]))

rng = random.Random(2225)
for size in [1, 127, 128, 200, 1000]:
    for data in [bytes([0x55])*size, rng.randbytes(size)]:
        batch = varint(len(data)) + data
        compressed = call('encode', data)
        assert compressed[0] == 0
        assert zlib.decompress(compressed[1:], wbits=-15) == batch
        z = zlib.compressobj(wbits=-15)
        foreign = bytes([0]) + z.compress(batch) + z.flush()
        assert call('decode', foreign) == data
        call('decode', foreign[:-1], False)
        call('decode', foreign + b'\x00', False)
        call('decode', bytes([0])+zlib.compress(batch), False)  # wrapped zlib, not raw
# Expands beyond the 2048-byte budget without allocating an unbounded output.
z = zlib.compressobj(wbits=-15)
call('decode', b'\x00' + z.compress(b'\xff'*8192) + z.flush(), False)
print('Python zlib and Rust raw-DEFLATE agree; truncation, trailer and expansion rejected.')

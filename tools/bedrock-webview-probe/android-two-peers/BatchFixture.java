package io.github.juanluci.starling.splitprobe;
import java.util.Arrays;
import java.util.Base64;
/** One fixed harmless request and a larger synthetic response; no player data. */
final class BatchFixture {
    private static final byte[] EXPECTED = {(byte)0xff,2,0x55,1};
    private boolean used;
    String reply(String text) {
        if (used || text == null || !text.startsWith("batch:") || text.length()>32) return null;
        try {
            String value = text.substring(6);
            byte[] bytes = Base64.getDecoder().decode(value);
            if (!Base64.getEncoder().encodeToString(bytes).equals(value) || !Arrays.equals(bytes,EXPECTED)) return null;
            // One 200-byte packet with canonical varint length 0xc8 0x01.
            byte[] reply = new byte[203];
            reply[0] = (byte)0xff; reply[1] = (byte)0xc8; reply[2] = 1; reply[3] = 0x55;
            for (int i = 1; i < 200; i++) reply[i + 3] = (byte)i;
            // Independent Java raw DEFLATE, without a zlib wrapper or RakNet marker.
            java.util.zip.Deflater deflater = new java.util.zip.Deflater(1, true);
            try {
                deflater.setInput(reply, 1, reply.length - 1); deflater.finish();
                byte[] compressed = new byte[512];
                int count = deflater.deflate(compressed, 1, compressed.length - 1);
                if (!deflater.finished() || count <= 0) return null;
                compressed[0] = 0; // negotiated DEFLATE algorithm
                used = true; return "batch-result:" + Base64.getEncoder().encodeToString(Arrays.copyOf(compressed, count + 1));
            } finally { deflater.end(); }
        } catch (IllegalArgumentException e) { return null; }
    }
    boolean complete() { return used; }
}

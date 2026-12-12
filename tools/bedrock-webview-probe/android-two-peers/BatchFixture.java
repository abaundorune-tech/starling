package io.github.juanluci.starling.splitprobe;
import java.util.Arrays;
import java.util.Base64;
/** One fixed harmless request and a larger synthetic response; no player data. */
final class BatchFixture {
    private static final byte[] EXPECTED = {(byte)0xfe,(byte)0xff,2,0x55,1};
    private boolean used;
    String reply(String text) {
        if (used || text == null || !text.startsWith("batch:") || text.length()>32) return null;
        try {
            String value = text.substring(6);
            byte[] bytes = Base64.getDecoder().decode(value);
            if (!Base64.getEncoder().encodeToString(bytes).equals(value) || !Arrays.equals(bytes,EXPECTED)) return null;
            // One 200-byte packet with canonical varint length 0xc8 0x01.
            byte[] reply = new byte[204];
            reply[0] = (byte)0xfe; reply[1] = (byte)0xff;
            reply[2] = (byte)0xc8; reply[3] = 1; reply[4] = 0x55;
            for (int i = 1; i < 200; i++) reply[i + 4] = (byte)i;
            used = true; return "batch-result:" + Base64.getEncoder().encodeToString(reply);
        } catch (IllegalArgumentException e) { return null; }
    }
    boolean complete() { return used; }
}

package io.github.juanluci.starling.splitprobe;
import java.util.Arrays;
import java.util.Base64;
/** A single fixed, harmless batch echo; not an account or gameplay API. */
final class BatchFixture {
    private static final byte[] EXPECTED = {(byte)0xfe,(byte)0xff,2,0x55,1};
    private boolean used;
    String reply(String text) {
        if (used || text == null || !text.startsWith("batch:") || text.length()>32) return null;
        try {
            String value = text.substring(6);
            byte[] bytes = Base64.getDecoder().decode(value);
            if (!Base64.getEncoder().encodeToString(bytes).equals(value) || !Arrays.equals(bytes,EXPECTED)) return null;
            used = true; return "batch-result:" + value;
        } catch (IllegalArgumentException e) { return null; }
    }
    boolean complete() { return used; }
}

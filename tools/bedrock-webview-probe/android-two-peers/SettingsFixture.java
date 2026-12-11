package io.github.juanluci.starling.splitprobe;

import java.util.Arrays;
import java.util.Base64;

/** One fake protocol-2225 settings exchange; never accepts account or game data. */
final class SettingsFixture {
    private static final byte[] REQUEST = {(byte)0xfe,6,(byte)0xc1,1,0,0,8,(byte)0xb1};
    private static final byte[] RESPONSE = {(byte)0xfe,12,(byte)0x8f,1,0,2,(byte)0xff,(byte)0xff,1,5,0,0,(byte)0x80,0x3f};
    interface SettingsCheck { boolean check(byte[] request, byte[] response); }
    private final SettingsCheck nativeCheck;
    SettingsFixture() { this(null); }
    SettingsFixture(SettingsCheck nativeCheck) { this.nativeCheck = nativeCheck; }
    private boolean used, failed;
    String reply(String message) {
        if (used || failed || message == null || !message.startsWith("settings:") || message.length() > 64) return fail();
        try {
            String body = message.substring(9);
            byte[] decoded = Base64.getDecoder().decode(body);
            if (!Base64.getEncoder().encodeToString(decoded).equals(body) || !Arrays.equals(decoded, REQUEST)) return fail();
            if (nativeCheck != null && !nativeCheck.check(decoded, RESPONSE)) return fail();
            used = true;
            return "settings-result:" + Base64.getEncoder().encodeToString(RESPONSE);
        } catch (IllegalArgumentException e) { return fail(); }
    }
    boolean complete() { return used && !failed; }
    private String fail() { failed = true; return null; }
}

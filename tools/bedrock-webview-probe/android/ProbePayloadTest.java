package io.github.juanluci.starling.webviewprobe;

import java.util.Base64;

/** Host-JDK negative tests, not packaged in the diagnostic APK. */
public final class ProbePayloadTest {
    private static void require(boolean condition) { if (!condition) throw new AssertionError(); }
    public static void main(String[] args) {
        byte[] good = new byte[512];
        for (int i = 0; i < good.length; i++) good[i] = (byte) (i % 251);
        String base = Base64.getEncoder().encodeToString(good);
        require(ProbePayload.validate("bytes:" + base) != null);
        require(ProbePayload.validate(null) == null);
        require(ProbePayload.validate("") == null);
        require(ProbePayload.validate("bytes:") == null);
        require(ProbePayload.validate("bytes:" + base.substring(0, base.length() - 1)) == null);
        require(ProbePayload.validate("bytes:" + base + "=") == null);
        require(ProbePayload.validate("bytes:" + base + "\n") == null);
        require(ProbePayload.validate("bytes:" + new String(new char[701]).replace('\0', 'A')) == null);
        require(ProbePayload.validate("wrong:" + base) == null);
        good[250] ^= 1;
        require(ProbePayload.validate("bytes:" + Base64.getEncoder().encodeToString(good)) == null);
        require(ProbePayload.validate("bytes:" + Base64.getEncoder().encodeToString(new byte[511])) == null);
        System.out.println("Fixed diagnostic payload validation passed");
    }
}

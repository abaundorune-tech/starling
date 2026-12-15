package io.github.juanluci.starling.webviewprobe;

import java.util.Base64;

/** Strict validator for one known diagnostic value, not a general data protocol. */
final class ProbePayload {
    private ProbePayload() {}
    static byte[] validate(String data) {
        if (data == null || data.length() > 700 || !data.startsWith("bytes:")) return null;
        String encoded = data.substring(6);
        if (!encoded.matches("[A-Za-z0-9+/]+={0,2}")) return null;
        try {
            byte[] decoded = Base64.getDecoder().decode(encoded);
            if (decoded.length != 512 || !Base64.getEncoder().encodeToString(decoded).equals(encoded)) return null;
            for (int i = 0; i < decoded.length; i++) {
                if ((decoded[i] & 0xff) != i % 251) return null;
            }
            return decoded;
        } catch (IllegalArgumentException error) { return null; }
    }
}

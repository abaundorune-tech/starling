package io.github.juanluci.starling.splitprobe;

import java.util.Base64;

/** Accept exactly one known synthetic traffic fixture, never arbitrary game data. */
final class FrameEcho {
    interface FrameCheck { boolean matches(int part, boolean unreliable, byte[] frame); }
    private final FrameCheck nativeCheck;
    FrameEcho() { this(null); }
    FrameEcho(FrameCheck nativeCheck) { this.nativeCheck = nativeCheck; }
    private int next;
    private boolean poisoned;
    // Fragment sends are ordered within the reliable channel; unordered traffic
    // may arrive before or after the complete reliable fixture.
    private int reliablePart;
    private boolean unreliable;
    String echo(String message) {
        if (poisoned || message == null || message.length() > 210) return reject();
        String[] parts = message.split(":", -1);
        if (parts.length != 3 || !parts[0].equals("frame") || !parts[1].equals(Integer.toString(next))) return reject();
        try {
            byte[] bytes = Base64.getDecoder().decode(parts[2]);
            if (!Base64.getEncoder().encodeToString(bytes).equals(parts[2])) return reject();
            if (bytes.length == 4 && bytes[0] == 0 && bytes[1] == 8 && bytes[2] == 7 && bytes[3] == 6 && !unreliable) {
                if (nativeCheck != null && !nativeCheck.matches(0, true, bytes)) return reject();
                unreliable = true;
            } else {
                if (reliablePart >= 4) return reject();
                int start = reliablePart * 127;
                int payload = Math.min(127, 400 - start);
                if (bytes.length != payload + 1 || (bytes[0] & 0xff) != 3 - reliablePart) return reject();
                for (int i = 0; i < payload; i++) if ((bytes[i + 1] & 0xff) != (start + i) % 251) return reject();
                if (nativeCheck != null && !nativeCheck.matches(reliablePart, false, bytes)) return reject();
                reliablePart++;
            }
            next++;
            return "echo:" + parts[1] + ":" + parts[2];
        } catch (IllegalArgumentException error) { return reject(); }
    }
    boolean complete() { return !poisoned && reliablePart == 4 && unreliable && next == 5; }
    private String reject() { poisoned = true; return null; }
}

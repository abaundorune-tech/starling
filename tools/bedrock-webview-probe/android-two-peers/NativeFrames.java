package io.github.juanluci.starling.splitprobe;

import java.util.Arrays;
/** JNI is linked only into this disposable CI fixture, never the game APK. */
final class NativeFrames {
    static { System.loadLibrary("nethernet_fixture"); }
    static native boolean settings(byte[] request, byte[] response);
    private static native byte[] encode(byte[] payload, int frame, int message, boolean reliable);
    private static byte[] segment(byte[] packed, int wanted) {
        if (packed == null) return null;
        int at = 0, index = 0;
        while (at <= packed.length - 4) {
            int n = ((packed[at]&255)<<24) | ((packed[at+1]&255)<<16) | ((packed[at+2]&255)<<8) | (packed[at+3]&255);
            at += 4;
            if (n < 1 || n > packed.length-at) return null;
            if (index++ == wanted) return Arrays.copyOfRange(packed, at, at+n);
            at += n;
        }
        return null;
    }
    static boolean matches(int part, boolean unreliable, byte[] frame) {
        byte[] data;
        if (unreliable) data = new byte[]{8,7,6};
        else { data = new byte[400]; for (int i=0;i<data.length;i++) data[i]=(byte)(i%251); }
        return Arrays.equals(frame, segment(encode(data,128,1024,!unreliable), unreliable ? 0 : part));
    }
}

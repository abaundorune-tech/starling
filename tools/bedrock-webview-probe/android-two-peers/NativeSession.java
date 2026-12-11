package io.github.juanluci.starling.splitprobe;
/** CI-only bounded fixture. No production trust, accounts, or game data. */
final class NativeSession {
    static { System.loadLibrary("nethernet_fixture"); }
    static native long open();
    static native byte[] request(long handle);
    static native boolean admit(long handle);
    static native boolean receive(long handle, byte[] frame);
    static native byte[] plainRequest(long handle);
    static native boolean plainAdmit(long handle);
    static native boolean plainReceive(long handle, byte[] frame);
    static native void close(long handle);
}

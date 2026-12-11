package io.github.juanluci.starling;

import android.content.Context;
import android.os.Handler;
import android.os.Looper;

/** Serializes developer-only service starts against Activity lifecycle and release.
 * Call lifecycle methods on the Android main thread; request/valid/release may be
 * called from the game thread. Pausing cancels pending starts, not an active service.
 */
final class VisibleServiceGate {
    private final Context context;
    private final Handler main = new Handler(Looper.getMainLooper());
    private boolean resumed;
    private long generation;
    private long pending;
    private long accepted;

    VisibleServiceGate(Context context) { this.context = context; }

    synchronized void resume() { resumed = true; }
    synchronized void pause() { resumed = false; ++generation; pending = 0; }

    synchronized boolean valid(long serial) {
        return serial > 0 && (pending == serial || accepted == serial);
    }

    synchronized void request(long serial) {
        if (!resumed || serial <= 0 || valid(serial)) return;
        pending = serial;
        accepted = 0;
        final long ticket = ++generation;
        if (!main.post(() -> {
            synchronized (VisibleServiceGate.this) {
                if (!resumed || ticket != generation || pending != serial) return;
                pending = 0;
                // This call and onPause run on the same main thread. release is
                // synchronized with it so a stale posted request cannot revive a session.
                GameBackgroundService.request(context, serial);
                accepted = serial; // even a refused request is not automatically retried
            }
        })) {
            pending = 0;
        }
    }

    synchronized void release() {
        ++generation;
        pending = 0;
        accepted = 0;
        GameBackgroundService.release();
    }
}

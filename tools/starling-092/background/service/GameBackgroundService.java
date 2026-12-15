package io.github.juanluci.starling;

import android.Manifest;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.util.Log;

/** Experimental service, compiled only in the isolated background experiment.
 * A service is not a wake lock or a guarantee Android keeps the process alive.
 */
public final class GameBackgroundService extends Service {
    static final String ACTION_STOP = "io.github.juanluci.starling.background.STOP";
    private static final String TAG = "StarlingBgExperiment";
    private static final String CHANNEL = "starling_background_experiment";
    private static final int NOTIFICATION = 0x5A21;
    private static final Object LOCK = new Object();
    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    private static long wanted;
    private static long blocked;
    private static boolean starting;
    private static boolean foreground;
    // A process-wide admission lease: a stop closes new admissions immediately,
    // but it cannot cancel the work already holding this lease.
    private static long nextTurn;
    private static long activeTurn;
    private static GameBackgroundService service;

    /** Called only while the activity is visible. Requests are idempotent. */
    static void request(Context context, long serial) {
        if (serial <= 0) return;
        Context app = context.getApplicationContext();
        synchronized (LOCK) {
            if (blocked == serial) return; // Explicit stop or failed start: no automatic retry.
            wanted = serial;
            if (foreground || starting) return;
            starting = true;
        }
        try {
            NotificationManager manager = (NotificationManager) app.getSystemService(Context.NOTIFICATION_SERVICE);
            // This experiment requires a visible notification. Do not run silently if denied.
            if (Build.VERSION.SDK_INT < 34 || manager == null || !manager.areNotificationsEnabled()
                    || app.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
                failed(serial);
                return;
            }
            NotificationChannel existing = manager.getNotificationChannel(CHANNEL);
            if (existing != null && existing.getImportance() == NotificationManager.IMPORTANCE_NONE) {
                failed(serial);
                return;
            }
            app.startForegroundService(new Intent(app, GameBackgroundService.class));
        } catch (RuntimeException error) {
            Log.w(TAG, "Foreground service request was refused", error);
            failed(serial);
        }
    }

    private static void failed(long serial) {
        synchronized (LOCK) {
            starting = false;
            if (wanted == serial) { blocked = serial; wanted = 0; }
        }
    }

    /** Becomes true only after startForeground has succeeded for the desired session. */
    static boolean ready(long serial) {
        synchronized (LOCK) {
            if (serial <= 0 || serial != wanted || !foreground || blocked == serial || service == null) return false;
            try {
                NotificationManager manager = (NotificationManager) service.getSystemService(Context.NOTIFICATION_SERVICE);
                if (manager == null || !manager.areNotificationsEnabled()
                        || service.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) return false;
                NotificationChannel channel = manager.getNotificationChannel(CHANNEL);
                return channel != null && channel.getImportance() != NotificationManager.IMPORTANCE_NONE;
            } catch (RuntimeException error) {
                return false;
            }
        }
    }

    /** Admit one background turn under the same lock as STOP and release.
     * Returns an opaque positive token, or zero when admission is denied.
     * Never wait here for a previous turn: this may be called through JNI.
     */
    static long beginTurn(long serial) {
        synchronized (LOCK) {
            if (activeTurn != 0 || nextTurn == Long.MAX_VALUE || !ready(serial)) return 0;
            activeTurn = ++nextTurn;
            return activeTurn;
        }
    }

    /** Complete only the matching turn; a stale completion cannot release a new one. */
    static void endTurn(long token) {
        synchronized (LOCK) {
            if (token > 0 && token == activeTurn) activeTurn = 0;
        }
    }

    /** Diagnostic snapshot; it is not a cancellation or permanent teardown barrier. */
    static boolean drained() {
        synchronized (LOCK) { return wanted == 0 && activeTurn == 0; }
    }

    /** Stop if the game disconnected or is shutting down; pending starts self-stop. */
    static void release() {
        synchronized (LOCK) { wanted = 0; }
        MAIN.post(() -> {
            synchronized (LOCK) {
                if (wanted == 0 && service != null) service.stopSelf();
            }
        });
    }

    private CharSequence label(String name) {
        int id = getResources().getIdentifier(name, "string", getPackageName());
        return id == 0 ? getApplicationInfo().loadLabel(getPackageManager()) : getText(id);
    }

    @Override public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent != null && ACTION_STOP.equals(intent.getAction())) {
            synchronized (LOCK) { blocked = wanted; wanted = 0; foreground = false; starting = false; }
            stopSelfResult(startId);
            return START_NOT_STICKY;
        }
        try {
            NotificationManager manager = (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
            if (manager == null) throw new IllegalStateException("NotificationManager missing");
            manager.createNotificationChannel(new NotificationChannel(CHANNEL,
                    label("starling_bg_channel"), NotificationManager.IMPORTANCE_LOW));
            NotificationChannel channel = manager.getNotificationChannel(CHANNEL);
            if (channel == null || channel.getImportance() == NotificationManager.IMPORTANCE_NONE) {
                throw new IllegalStateException("Background notification channel is blocked");
            }
            Intent open = getPackageManager().getLaunchIntentForPackage(getPackageName());
            Intent stop = new Intent(this, GameBackgroundService.class).setAction(ACTION_STOP);
            int immutable = PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE;
            Notification.Builder builder = new Notification.Builder(this, CHANNEL)
                    .setSmallIcon(getApplicationInfo().icon)
                    .setContentTitle(label("starling_bg_title"))
                    .setContentText(label("starling_bg_body"))
                    .setOngoing(true)
                    .addAction(new Notification.Action.Builder(null, label("starling_bg_stop"),
                            PendingIntent.getService(this, 1, stop, immutable)).build());
            if (open != null) builder.setContentIntent(PendingIntent.getActivity(this, 0, open, immutable));
            startForeground(NOTIFICATION, builder.build(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
            synchronized (LOCK) {
                service = this;
                starting = false;
                foreground = wanted != 0 && wanted != blocked;
                if (!foreground) stopSelfResult(startId);
            }
        } catch (RuntimeException error) {
            Log.w(TAG, "Foreground promotion failed", error);
            synchronized (LOCK) { blocked = wanted; wanted = 0; starting = false; foreground = false; }
            stopSelfResult(startId);
        }
        return START_NOT_STICKY;
    }

    @Override public void onTaskRemoved(Intent intent) {
        synchronized (LOCK) { blocked = wanted; wanted = 0; foreground = false; }
        stopSelf();
    }
    @Override public void onDestroy() {
        synchronized (LOCK) {
            if (service == this) service = null;
            if (wanted != 0) blocked = wanted;
            wanted = 0; starting = false; foreground = false;
        }
        super.onDestroy();
    }
    @Override public IBinder onBind(Intent intent) { return null; }
}

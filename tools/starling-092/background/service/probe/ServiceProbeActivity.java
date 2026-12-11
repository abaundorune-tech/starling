package io.github.juanluci.starling;

import android.app.Activity;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.content.Intent;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import android.widget.TextView;

/** CI-only harness for the real experimental service. No network, accounts or game data. */
public final class ServiceProbeActivity extends Activity {
    private static final String TAG = "StarlingServiceProbe";
    private VisibleServiceGate gate;
    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        gate = new VisibleServiceGate(this);
        TextView view = new TextView(this);
        view.setText("Synthetic background service test");
        setContentView(view);
        handle(getIntent());
    }
    @Override protected void onResume() { super.onResume(); gate.resume(); }
    @Override protected void onPause() { gate.pause(); super.onPause(); }
    @Override public void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        // Android delivers a new intent while the activity is paused; exercise
        // the gate only after the subsequent onResume, as the game does.
        new Handler(Looper.getMainLooper()).postDelayed(() -> handle(intent), 250);
    }
    private void handle(Intent intent) {
        String mode = intent.getStringExtra("mode");
        if (mode == null) mode = "check";
        final String op = mode;
        final long serial = op.startsWith("gate-") ? 201 : "new".equals(op) || "block-channel".equals(op) ? 102 : 101;
        if ("start".equals(op) || "same".equals(op) || "new".equals(op) || "denied".equals(op)) {
            GameBackgroundService.request(this, serial);
        } else if ("stop".equals(op)) {
            startService(new Intent(this, GameBackgroundService.class).setAction(GameBackgroundService.ACTION_STOP));
        } else if ("release".equals(op)) {
            GameBackgroundService.release();
        } else if ("gate-cancel".equals(op)) {
            gate.request(serial);
            Log.i(TAG, "gate-cancel pending=" + gate.valid(serial));
            gate.pause(); // queued request must not start after pause
            gate.resume();
            Log.i(TAG, "gate-cancel after=" + gate.valid(serial));
        } else if ("gate-release".equals(op)) {
            gate.request(serial);
            Log.i(TAG, "gate-release pending=" + gate.valid(serial));
            gate.release(); // queued request must not revive a released session
            Log.i(TAG, "gate-release after=" + gate.valid(serial));
        } else if ("gate-start".equals(op)) {
            gate.request(serial);
        } else if ("gate-stop".equals(op)) {
            gate.release();
        } else if ("block-channel".equals(op)) {
            NotificationManager manager = getSystemService(NotificationManager.class);
            NotificationChannel blocked = new NotificationChannel("starling_background_experiment", "test", NotificationManager.IMPORTANCE_NONE);
            manager.createNotificationChannel(blocked);
            NotificationChannel actual = manager.getNotificationChannel("starling_background_experiment");
            Log.i(TAG, "channel importance=" + (actual == null ? -1 : actual.getImportance()));
        }
        new Handler(Looper.getMainLooper()).postDelayed(() -> Log.i(TAG,
                "result mode=" + op + " ready=" + GameBackgroundService.ready(serial)), 1000);
    }
}

package io.github.juanluci.starling;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import android.widget.TextView;

/** CI-only harness for the real experimental service. No network, accounts or game data. */
public final class ServiceProbeActivity extends Activity {
    private static final String TAG = "StarlingServiceProbe";
    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        TextView view = new TextView(this);
        view.setText("Synthetic background service test");
        setContentView(view);
        handle(getIntent());
    }
    @Override public void onNewIntent(Intent intent) { super.onNewIntent(intent); handle(intent); }
    private void handle(Intent intent) {
        String mode = intent.getStringExtra("mode");
        if (mode == null) mode = "check";
        final String op = mode;
        final long serial = "new".equals(op) ? 102 : 101;
        if ("start".equals(op) || "same".equals(op) || "new".equals(op) || "denied".equals(op)) {
            GameBackgroundService.request(this, serial);
        } else if ("stop".equals(op)) {
            startService(new Intent(this, GameBackgroundService.class).setAction(GameBackgroundService.ACTION_STOP));
        } else if ("release".equals(op)) {
            GameBackgroundService.release();
        }
        new Handler(Looper.getMainLooper()).postDelayed(() -> Log.i(TAG,
                "result mode=" + op + " ready=" + GameBackgroundService.ready(serial)), 1000);
    }
}

package io.github.juanluci.starling.splitprobe;

import android.app.Activity;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.WebMessage;
import android.webkit.WebMessagePort;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.Collections;
import java.util.Locale;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.CompletableFuture;

/** CI-only, local test: two independent WebViews, one native in-memory relay. */
public final class SplitProbeActivity extends Activity {
    private static final String ORIGIN = "https://appassets.androidplatform.net/";
    private static final String TAG = "SplitPeerProbe";
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final WebView[] views = new WebView[2];
    private final WebMessagePort[] ports = new WebMessagePort[2];
    private final boolean[] ready = new boolean[2];
    private final MockRelay relay = new MockRelay();
    private final FrameEcho frameEcho = new FrameEcho(NativeFrames::matches);
    private final SettingsFixture settingsFixture = new SettingsFixture(NativeFrames::settings);
    private final BatchFixture batchFixture = new BatchFixture();
    private LoopbackSignaling signaling;
    private CompletableFuture<String> pendingAnswer;
    private long nativeSession;
    private boolean nativeAdmitted, nativeReady, nativePlainStarted, nativePlainAdmitted, nativePlainDone;
    private int nativePlainFrames;
    private String pendingSettings;
    private boolean startsSent, bStarted, ended;
    private TextView status;

    private String asset(String name) throws Exception {
        try (InputStream in = getAssets().open(name); ByteArrayOutputStream out = new ByteArrayOutputStream()) {
            byte[] buf = new byte[4096]; int n;
            while ((n = in.read(buf)) != -1) out.write(buf, 0, n);
            String content = new String(out.toByteArray(), StandardCharsets.UTF_8);
            if (content.toLowerCase(Locale.ROOT).contains("</script")) throw new IllegalArgumentException("script");
            return content;
        }
    }
    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        status = new TextView(this); status.setText("Synthetic two-WebView test running");
        root.addView(status); setContentView(root);
        try {
            // The mock socket binds 127.0.0.1 only. No user data or remote endpoints.
            signaling = new LoopbackSignaling(offer -> {
                CompletableFuture<String> answer = new CompletableFuture<>();
                handler.post(() -> {
                    if (ended || pendingAnswer != null || ports[1] == null) {
                        answer.completeExceptionally(new IllegalStateException("test stopped")); return;
                    }
                    pendingAnswer = answer;
                    ports[1].postMessage(new WebMessage("offer:" + offer));
                });
                return answer;
            });
            String html = "<!doctype html><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; script-src 'unsafe-inline'; connect-src 'none'; base-uri 'none'; form-action 'none'\">"
                    + "<script>" + asset("framing.js") + "</script><script>" + asset("peer.js")
                    + "</script><script>" + asset("synthetic-identity.js")
                    + "</script><script>" + asset("bedrock-settings.js")
                    + "</script><script>" + asset("peer-control.js") + "</script>";
            for (int i = 0; i < views.length; i++) {
                final int index = i;
                WebView web = new WebView(this); views[i] = web;
                WebSettings settings = web.getSettings();
                settings.setJavaScriptEnabled(true);
                settings.setAllowFileAccess(false); settings.setAllowContentAccess(false);
                settings.setAllowFileAccessFromFileURLs(false); settings.setAllowUniversalAccessFromFileURLs(false);
                settings.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
                web.setWebViewClient(new WebViewClient() {
                    final AtomicBoolean first = new AtomicBoolean(true);
                    @Override public boolean shouldOverrideUrlLoading(WebView w, WebResourceRequest r) { return true; }
                    @Override public WebResourceResponse shouldInterceptRequest(WebView w, WebResourceRequest r) {
                        if (r.isForMainFrame() && "data".equals(r.getUrl().getScheme()) && first.compareAndSet(true, false)) return null;
                        return new WebResourceResponse("text/plain", "UTF-8", 403, "Forbidden", Collections.emptyMap(), new ByteArrayInputStream(new byte[0]));
                    }
                    @Override public void onPageFinished(WebView w, String url) {
                        if (ended || views[index] != w || ports[index] != null || !ORIGIN.equals(url)) return;
                        Log.i(TAG, "page-ready-" + index);
                        WebMessagePort[] pair = w.createWebMessageChannel();
                        ports[index] = pair[0];
                        ports[index].setWebMessageCallback(new WebMessagePort.WebMessageCallback() {
                            @Override public void onMessage(WebMessagePort port, WebMessage message) { received(index, port, message); }
                        });
                        w.postWebMessage(new WebMessage("synthetic-peer-v1", new WebMessagePort[]{pair[1]}), Uri.parse(ORIGIN));
                    }
                    @Override public boolean onRenderProcessGone(WebView w, RenderProcessGoneDetail detail) { finishTest(false, "renderer"); return true; }
                });
                root.addView(web, new LinearLayout.LayoutParams(2, 2));
                web.loadDataWithBaseURL(ORIGIN, html, "text/html", null, null);
            }
            handler.postDelayed(() -> finishTest(false, "timeout"), 60000);
        } catch (Exception e) { finishTest(false, "setup"); }
    }
    private void received(int index, WebMessagePort port, WebMessage message) {
        if (ended || ports[index] != port) return;
        WebMessagePort[] extra = message.getPorts();
        if (extra != null && extra.length > 0) {
            for (WebMessagePort p : extra) p.close();
            finishTest(false, "transferred-port"); return;
        }
        String data = message.getData();
        if (data != null && data.matches("trace:[a-z-]{1,24}")) {
            Log.i(TAG, "peer-" + index + "-" + data.substring(6)); return;
        }
        if ("ready".equals(data) && !ready[index]) {
            Log.i(TAG, "port-ready-" + index);
            ready[index] = true;
            if (ready[0] && ready[1] && !startsSent) { startsSent = true; ports[1].postMessage(new WebMessage("start:B")); }
            return;
        }
        // Direct local test pin transfer, not the mock SDP relay and NOT a
        // real out-of-band trust mechanism or persistent pin store.
        if (data != null && data.matches("started:[A-Za-z0-9_-]{43}") && index == 1 && startsSent && !bStarted) {
            Log.i(TAG, "pin-delivered");
            bStarted = true; ports[0].postMessage(new WebMessage("start:A:" + data.substring(8))); return;
        }
        if (!bStarted) { finishTest(false, "order"); return; }
        if (data != null && data.matches("fail:[a-z-]{1,24}")) {
            finishTest(false, "peer-" + data.substring(5)); return;
        }
        if ("verified".equals(data) && index == 0 && relay.readyForFrames() && nativeSession == 0) {
            // Only a synthetic test assertion was checked, NOT real trust.
            nativeSession = NativeSession.open();
            byte[] request = nativeSession == 0 ? null : NativeSession.request(nativeSession);
            if (request == null) { finishTest(false, "native-open"); return; }
            port.postMessage(new WebMessage("native-request:" + java.util.Base64.getEncoder().encodeToString(request)));
            Log.i(TAG, "native-request"); return;
        }
        if ("request-sent".equals(data) && index == 0 && nativeSession != 0 && !nativeAdmitted) {
            if (!NativeSession.admit(nativeSession)) { finishTest(false, "native-admit"); return; }
            nativeAdmitted = true;
            if (pendingSettings != null) { String value = pendingSettings; pendingSettings = null; completeSettings(value); }
            return;
        }
        if (data != null && data.startsWith("settings-response:")) {
            if (index != 0 || !nativeAdmitted || nativeReady || !settingsFixture.complete()) { finishTest(false, "native-settings-order"); return; }
            try {
                String encoded = data.substring("settings-response:".length());
                if (encoded.length() > 172) { finishTest(false, "native-settings-size"); return; }
                byte[] frame = java.util.Base64.getDecoder().decode(encoded);
                if (!java.util.Base64.getEncoder().encodeToString(frame).equals(encoded) || frame.length == 0 || frame.length > 128) { finishTest(false, "native-settings-invalid"); return; }
                // Forward the exact WebRTC frame to the Rust session.
                if (!NativeSession.receive(nativeSession, frame)) { finishTest(false, "native-settings"); return; }
                nativeReady = true;
                port.postMessage(new WebMessage("settings-verified"));
                Log.i(TAG, "native-settings"); return;
            } catch (RuntimeException e) { finishTest(false, "native-response"); return; }
        }
        if ("plain-start".equals(data) && index == 0 && nativeReady && !nativePlainStarted) {
            byte[] request = NativeSession.plainRequest(nativeSession);
            if (request == null) { finishTest(false, "plain-open"); return; }
            nativePlainStarted = true;
            port.postMessage(new WebMessage("plain-request:" + java.util.Base64.getEncoder().encodeToString(request)));
            return;
        }
        if ("plain-sent".equals(data) && index == 0 && nativePlainStarted && !nativePlainAdmitted) {
            if (!NativeSession.plainAdmit(nativeSession)) { finishTest(false, "plain-admit"); return; }
            nativePlainAdmitted = true; return;
        }
        if (data != null && data.startsWith("batch:")) {
            if (index != 1 || !nativePlainStarted) { finishTest(false, "batch-order"); return; }
            String reply = batchFixture.reply(data);
            if (reply == null) { finishTest(false, "batch-invalid"); return; }
            port.postMessage(new WebMessage(reply)); return;
        }
        if (data != null && data.startsWith("plain-response:")) {
            if (index != 0 || !nativePlainAdmitted || nativePlainDone) { finishTest(false, "plain-order"); return; }
            try {
                String value = data.substring("plain-response:".length());
                if (value.length() > 172 || ++nativePlainFrames > 2) { finishTest(false, "plain-size"); return; }
                byte[] frame = java.util.Base64.getDecoder().decode(value);
                if (!java.util.Base64.getEncoder().encodeToString(frame).equals(value) || frame.length == 0 || frame.length > 128) { finishTest(false, "plain-invalid"); return; }
                int result = NativeSession.plainReceive(nativeSession, frame);
                if (nativePlainFrames == 1 && result == 0) { Log.i(TAG, "native-compressed-fragment"); return; }
                if (nativePlainFrames != 2 || result != 1) { finishTest(false, "plain-native"); return; }
                nativePlainDone = true; port.postMessage(new WebMessage("plain-verified"));
                Log.i(TAG, "native-compressed"); return;
            } catch (RuntimeException e) { finishTest(false, "plain-invalid"); return; }
        }
        if (data != null && data.startsWith("settings:")) {
            if (index != 1 || !relay.readyForFrames() || !frameEcho.complete()) { finishTest(false, "settings-order"); return; }
            String reply = settingsFixture.reply(data);
            if (reply == null) { finishTest(false, "settings-invalid"); return; }
            if (!nativeAdmitted) {
                if (nativeSession == 0 || pendingSettings != null) { finishTest(false, "native-order"); return; }
                pendingSettings = reply;
            } else completeSettings(reply);
            Log.i(TAG, "settings-fixture"); return;
        }
        if (data != null && data.startsWith("frame:")) {
            if (index != 1 || !relay.readyForFrames()) { finishTest(false, "frame-order"); return; }
            Log.i(TAG, "frame-received");
            String echo = frameEcho.echo(data);
            if (echo == null) { finishTest(false, "frame-invalid"); return; }
            port.postMessage(new WebMessage(echo));
            return;
        }
        MockRelay.Action action = relay.accept(index == 0, data);
        Log.i(TAG, "relay-" + action.name());
        switch (action) {
            case OFFER:
                signaling.exchange(data.substring(6)).whenComplete((answer, error) -> handler.post(() -> {
                    if (ended) return;
                    if (error != null || answer == null || ports[0] == null) { finishTest(false, "http"); return; }
                    ports[0].postMessage(new WebMessage("answer:" + answer));
                }));
                break;
            case ANSWER:
                if (pendingAnswer == null) { finishTest(false, "http-order"); break; }
                pendingAnswer.complete(data.substring(7));
                pendingAnswer = null;
                break;
            case DONE: break;
            case COMPLETE:
                if (!frameEcho.complete() || !settingsFixture.complete() || !nativeReady || !batchFixture.complete() || !nativePlainDone) { finishTest(false, "fixture-incomplete"); break; }
                finishTest(true, "identity-native-settings"); break;
            default: finishTest(false, "protocol");
        }
    }
    private void completeSettings(String reply) {
        // Only send the mock reply here; Rust accepts it after it returns over
        // the data channel, not directly from the in-process fixture.
        ports[1].postMessage(new WebMessage(reply));
    }
    private void finishTest(boolean ok, String reason) {
        if (ended) return;
        ended = true; handler.removeCallbacksAndMessages(null);
        if (pendingAnswer != null) { pendingAnswer.cancel(true); pendingAnswer = null; }
        if (signaling != null) { signaling.close(); signaling = null; }
        if (nativeSession != 0) { NativeSession.close(nativeSession); nativeSession = 0; }
        String result = ok ? "PASS" : "FAIL " + reason;
        Log.i(TAG, result);
        if (status != null) status.setText(result);
        for (int i = 0; i < ports.length; i++) {
            if (ports[i] != null) { ports[i].close(); ports[i] = null; }
            if (views[i] != null) { views[i].destroy(); views[i] = null; }
        }
    }
    @Override protected void onPause() { finishTest(false, "paused"); super.onPause(); }
    @Override protected void onDestroy() { finishTest(false, "destroyed"); super.onDestroy(); }
}

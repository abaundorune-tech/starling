package io.github.juanluci.starling.webviewprobe;

import android.app.Activity;
import android.content.pm.PackageInfo;
import android.os.Bundle;
import android.net.Uri;
import android.util.Base64;
import android.os.Build;
import android.graphics.Insets;
import android.view.WindowInsets;
import android.view.ViewGroup;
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

/** Isolated foreground-only diagnostic; no JNI, credentials, or external content. */
public final class ProbeActivity extends Activity {
    private static final String ORIGIN = "https://appassets.androidplatform.net/";
    private WebView view;
    private WebMessagePort testPort;
    private boolean testMessageReceived;

    // A one-shot diagnostic channel, never an account or generic native bridge.
    private void startTestChannel(WebView web, String url) {
        if (view != web || testPort != null || !ORIGIN.equals(url)) return;
        final WebMessagePort[] ports = web.createWebMessageChannel();
        testPort = ports[0];
        testPort.setWebMessageCallback(new WebMessagePort.WebMessageCallback() {
            @Override public void onMessage(WebMessagePort port, WebMessage message) {
                if (port != testPort || testMessageReceived) { port.close(); return; }
                testMessageReceived = true;
                String data = message.getData();
                WebMessagePort[] transferred = message.getPorts();
                if (data == null || data.length() > 700 || !data.startsWith("bytes:")) { port.close(); return; }
                if (transferred != null && transferred.length != 0) {
                    for (WebMessagePort extra : transferred) extra.close();
                    port.close(); return;
                }
                try {
                    String encoded = data.substring(6);
                    if (!encoded.matches("[A-Za-z0-9+/]+={0,2}")) { port.close(); return; }
                    byte[] decoded = Base64.decode(encoded, Base64.NO_WRAP);
                    if (decoded.length != 512 || !Base64.encodeToString(decoded, Base64.NO_WRAP).equals(encoded)) { port.close(); return; }
                    for (int i = 0; i < decoded.length; i++) {
                        if ((decoded[i] & 0xff) != i % 251) { port.close(); return; }
                    }
                    port.postMessage(new WebMessage("echo:" + Base64.encodeToString(decoded, Base64.NO_WRAP)));
                } catch (IllegalArgumentException error) { port.close(); }
            }
        });
        // The browser receives this port only when its page has this exact
        // origin. Never use a wildcard or addJavascriptInterface here.
        web.postWebMessage(new WebMessage("starling-synthetic-bridge-v1", new WebMessagePort[]{ports[1]}), Uri.parse(ORIGIN));
    }

    private String asset(String name) throws Exception {
        try (InputStream in = getAssets().open(name); ByteArrayOutputStream out = new ByteArrayOutputStream()) {
            byte[] buffer = new byte[4096];
            int n;
            while ((n = in.read(buffer)) != -1) out.write(buffer, 0, n);
            return new String(out.toByteArray(), StandardCharsets.UTF_8);
        }
    }

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        LinearLayout layout = new LinearLayout(this);
        layout.setOrientation(LinearLayout.VERTICAL);
        // Android 15 enforces edge-to-edge for target SDK 35. Keep the provider
        // label and the bottom of the page out of system status/navigation bars.
        if (Build.VERSION.SDK_INT >= 35) {
            layout.setOnApplyWindowInsetsListener((v, insets) -> {
                Insets bars = insets.getInsets(WindowInsets.Type.systemBars());
                v.setPadding(bars.left, bars.top, bars.right, bars.bottom);
                return insets;
            });
        }
        TextView provider = new TextView(this);
        PackageInfo info = WebView.getCurrentWebViewPackage();
        provider.setText(info == null ? "WebView: недоступен" : "WebView: " + info.packageName + " " + info.versionName);
        provider.setPadding(16, 16, 16, 16);
        layout.addView(provider);
        setContentView(layout);
        if (Build.VERSION.SDK_INT >= 35) layout.requestApplyInsets();
        try {
            String html = asset("index.html");
            for (String name : new String[]{"framing.js", "probe.js"}) {
                String script = asset(name);
                if (script.toLowerCase(java.util.Locale.ROOT).contains("</script")) throw new IllegalStateException("unsafe script");
                String tag = "<script src=\"" + name + "\"></script>";
                if (!html.contains(tag)) throw new IllegalStateException("missing local script");
                html = html.replace(tag, "<script>" + script + "</script>");
            }
            html = html.replace("<head>", "<head><meta http-equiv=\"Content-Security-Policy\" "
                + "content=\"default-src 'none'; script-src 'unsafe-inline'; connect-src 'none'; base-uri 'none'; form-action 'none'\">");
            view = new WebView(this);
            WebSettings settings = view.getSettings();
            settings.setJavaScriptEnabled(true); // Only the bundled diagnostic page is loaded.
            settings.setAllowFileAccess(false);
            settings.setAllowContentAccess(false);
            settings.setAllowFileAccessFromFileURLs(false);
            settings.setAllowUniversalAccessFromFileURLs(false);
            settings.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
            view.setWebViewClient(new WebViewClient() {
                private final java.util.concurrent.atomic.AtomicBoolean firstDataLoad = new java.util.concurrent.atomic.AtomicBoolean(true);
                @Override public boolean shouldOverrideUrlLoading(WebView web, WebResourceRequest request) { return true; }
                @Override public void onPageFinished(WebView web, String url) {
                    super.onPageFinished(web, url);
                    startTestChannel(web, url);
                }
                @Override public WebResourceResponse shouldInterceptRequest(WebView web, WebResourceRequest request) {
                    // loadDataWithBaseURL may internally load the supplied page as a
                    // main-frame data URL. Allow exactly that initial local load;
                    // every subsequent request remains blocked.
                    if (request.isForMainFrame() && "data".equals(request.getUrl().getScheme())
                        && firstDataLoad.compareAndSet(true, false)) return null;
                    return new WebResourceResponse("text/plain", "UTF-8", 403, "Forbidden", java.util.Collections.emptyMap(), new ByteArrayInputStream(new byte[0]));
                }
            });
            layout.addView(view, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1));
            // This origin is used only for bundled HTML and the scoped test port.
            view.loadDataWithBaseURL(ORIGIN, html, "text/html", null, null);
        } catch (Exception error) {
            TextView failure = new TextView(this);
            failure.setText("Не удалось запустить WebView: " + error.getClass().getSimpleName());
            layout.addView(failure);
        }
    }

    @Override protected void onDestroy() {
        if (testPort != null) { testPort.close(); testPort = null; }
        if (view != null) {
            ((ViewGroup) view.getParent()).removeView(view);
            view.destroy();
            view = null;
        }
        super.onDestroy();
    }
}

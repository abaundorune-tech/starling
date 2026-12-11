package io.github.juanluci.starling.splitprobe;

import java.io.ByteArrayOutputStream;
import java.io.Closeable;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.URL;
import java.nio.ByteBuffer;
import java.nio.charset.CodingErrorAction;
import java.nio.charset.StandardCharsets;
import java.util.Locale;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;

/** CI-only fixed-loopback HTTP mock. No real servers, tokens, redirects or persistence. */
final class LoopbackSignaling implements Closeable {
    interface Answerer { CompletableFuture<String> answer(String offer); }
    private static final int MAX_BODY = 65536, MAX_HEADERS = 16384;
    private final ServerSocket server;
    private final ExecutorService serverThread = Executors.newSingleThreadExecutor();
    private final ExecutorService clientThread = Executors.newSingleThreadExecutor();
    private final Answerer answerer;
    private final AtomicBoolean called = new AtomicBoolean();
    private volatile Socket active;
    private volatile HttpURLConnection activeClient;
    private volatile boolean closed;
    private boolean infoServed, offerServed;

    LoopbackSignaling(Answerer answerer) throws IOException {
        this.answerer = answerer;
        server = new ServerSocket();
        server.bind(new InetSocketAddress(InetAddress.getByName("127.0.0.1"), 0), 4);
        serverThread.execute(this::serve);
    }
    CompletableFuture<String> exchange(String offer) {
        CompletableFuture<String> future = new CompletableFuture<>();
        if (!called.compareAndSet(false, true) || closed || !validSdp(offer)) {
            future.completeExceptionally(new IOException("invalid test request")); return future;
        }
        clientThread.execute(() -> {
            try {
                String info = request("GET", "/v1/join", null, "application/json");
                if (!"{\"testOnly\":true}".equals(info)) throw new IOException("mock info");
                String answer = request("POST", "/v1/join/local-test-client", offer, "application/sdp");
                if (!validSdp(answer) || closed) throw new IOException("mock answer");
                future.complete(answer);
            } catch (Exception error) { future.completeExceptionally(error); }
        });
        return future;
    }
    private String request(String method, String path, String body, String expectedType) throws IOException {
        if (closed) throw new IOException("closed");
        URL url = new URL("http", "127.0.0.1", server.getLocalPort(), path);
        HttpURLConnection conn = (HttpURLConnection) url.openConnection();
        activeClient = conn;
        try {
            conn.setInstanceFollowRedirects(false); conn.setConnectTimeout(5000); conn.setReadTimeout(25000);
            conn.setRequestMethod(method); conn.setUseCaches(false);
            conn.setRequestProperty("Accept", expectedType);
            if (body != null) {
                byte[] bytes = body.getBytes(StandardCharsets.UTF_8);
                conn.setDoOutput(true); conn.setRequestProperty("Content-Type", "application/sdp");
                conn.setFixedLengthStreamingMode(bytes.length);
                try (OutputStream out = conn.getOutputStream()) { out.write(bytes); }
            }
            if (conn.getResponseCode() != 200 || !expectedType.equals(conn.getContentType())) throw new IOException("mock status/type");
            try (InputStream in = conn.getInputStream()) { return decode(readBounded(in, MAX_BODY)); }
        } finally { conn.disconnect(); activeClient = null; }
    }
    private void serve() {
        while (!closed) {
            try (Socket socket = server.accept()) {
                active = socket;
                socket.setSoTimeout(25000);
                if (!socket.getInetAddress().isLoopbackAddress()) throw new IOException("remote peer");
                handle(socket);
            } catch (Exception ignored) {
                // Test protocol deliberately reports only a generic failure; no SDP or IP logs.
            } finally { active = null; }
        }
    }
    private void handle(Socket socket) throws Exception {
        InputStream in = socket.getInputStream(); OutputStream out = socket.getOutputStream();
        String first = line(in, MAX_HEADERS);
        int remaining = MAX_HEADERS - first.length();
        int length = -1; boolean contentType = false, forbidden = false;
        for (;;) {
            String line = line(in, remaining); remaining -= line.length() + 2;
            if (remaining < 0) throw new IOException("headers too large");
            if (line.isEmpty()) break;
            int colon = line.indexOf(':'); if (colon < 1) throw new IOException("header");
            String name = line.substring(0, colon).toLowerCase(Locale.ROOT), value = line.substring(colon+1).trim();
            if (name.equals("authorization") || name.equals("cookie") || name.equals("transfer-encoding")) forbidden = true;
            if (name.equals("content-length")) { if (length >= 0) throw new IOException("duplicate length"); length = Integer.parseInt(value); }
            if (name.equals("content-type")) { if (contentType || !value.equals("application/sdp")) throw new IOException("content type"); contentType = true; }
        }
        if (forbidden) { reply(out, 403, "text/plain", ""); return; }
        if (first.equals("GET /v1/join HTTP/1.1") && !infoServed && !offerServed && (length == -1 || length == 0)) {
            infoServed = true; reply(out, 200, "application/json", "{\"testOnly\":true}"); return;
        }
        if (!first.equals("POST /v1/join/local-test-client HTTP/1.1") || !infoServed || offerServed || !contentType || length < 1 || length > MAX_BODY) {
            reply(out, 400, "text/plain", ""); return;
        }
        byte[] body = new byte[length]; int offset = 0;
        while (offset < length) { int n = in.read(body, offset, length-offset); if (n < 0) throw new IOException("body truncated"); offset += n; }
        String offer = decode(body);
        if (!validSdp(offer)) throw new IOException("invalid offer");
        offerServed = true;
        String answer = answerer.answer(offer).get(20, TimeUnit.SECONDS);
        if (closed || !validSdp(answer)) throw new IOException("invalid answer");
        reply(out, 200, "application/sdp", answer);
    }
    private static boolean validSdp(String sdp) {
        return sdp != null && sdp.startsWith("v=0\r\n") && sdp.getBytes(StandardCharsets.UTF_8).length <= MAX_BODY;
    }
    private static byte[] readBounded(InputStream in, int limit) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream(); byte[] buf = new byte[4096]; int n;
        while ((n = in.read(buf)) != -1) { if (out.size()+n > limit) throw new IOException("response too large"); out.write(buf, 0, n); }
        return out.toByteArray();
    }
    private static String decode(byte[] bytes) throws IOException {
        try { return StandardCharsets.UTF_8.newDecoder().onMalformedInput(CodingErrorAction.REPORT).onUnmappableCharacter(CodingErrorAction.REPORT).decode(ByteBuffer.wrap(bytes)).toString(); }
        catch (Exception e) { throw new IOException("UTF-8", e); }
    }
    private static String line(InputStream in, int limit) throws IOException {
        if (limit < 2) throw new IOException("header limit");
        ByteArrayOutputStream out = new ByteArrayOutputStream(); int previous = -1;
        while (out.size() <= limit) {
            int value = in.read(); if (value == -1) throw new IOException("truncated headers");
            if (value == '\n' && previous == '\r') {
                byte[] data = out.toByteArray();
                return new String(data, 0, data.length-1, StandardCharsets.US_ASCII);
            }
            if (value > 127 || (previous == '\r' && value != '\n') || (value == '\n' && previous != '\r')) throw new IOException("invalid header");
            out.write(value); previous = value;
        }
        throw new IOException("header too large");
    }
    private static void reply(OutputStream out, int status, String type, String body) throws IOException {
        byte[] data = body.getBytes(StandardCharsets.UTF_8);
        String head = "HTTP/1.1 " + status + (status == 200 ? " OK" : " Rejected") + "\r\nContent-Type: " + type + "\r\nContent-Length: " + data.length + "\r\nConnection: close\r\n\r\n";
        out.write(head.getBytes(StandardCharsets.US_ASCII)); out.write(data); out.flush();
    }
    @Override public void close() {
        closed = true;
        try { server.close(); } catch (IOException ignored) { }
        Socket socket = active;
        if (socket != null) try { socket.close(); } catch (IOException ignored) { }
        HttpURLConnection client = activeClient;
        if (client != null) client.disconnect();
        clientThread.shutdownNow(); serverThread.shutdownNow();
    }
}

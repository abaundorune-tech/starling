package io.github.juanluci.starling.splitprobe;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
/** Synthetic local-only HTTP client/server exercise. */
public final class LoopbackSignalingTest {
    private static void require(boolean v) { if (!v) throw new AssertionError(); }
    public static void main(String[] args) throws Exception {
        String offer = "v=0\r\nmock-offer\r\n", answer = "v=0\r\nmock-answer\r\n";
        AtomicInteger count = new AtomicInteger();
        try (LoopbackSignaling signal = new LoopbackSignaling(s -> {
            require(offer.equals(s)); count.incrementAndGet();
            return CompletableFuture.completedFuture(answer);
        })) {
            require(answer.equals(signal.exchange(offer).get(10, TimeUnit.SECONDS)));
            require(count.get() == 1);
            try { signal.exchange(offer).get(2, TimeUnit.SECONDS); throw new AssertionError("duplicate accepted"); }
            catch (java.util.concurrent.ExecutionException expected) { }
        }
        try (LoopbackSignaling signal = new LoopbackSignaling(s -> CompletableFuture.completedFuture(answer))) {
            try { signal.exchange("not-sdp").get(2, TimeUnit.SECONDS); throw new AssertionError("invalid offer accepted"); }
            catch (java.util.concurrent.ExecutionException expected) { }
        }
        try (LoopbackSignaling signal = new LoopbackSignaling(s -> CompletableFuture.completedFuture("not-sdp"))) {
            try { signal.exchange(offer).get(10, TimeUnit.SECONDS); throw new AssertionError("invalid answer accepted"); }
            catch (java.util.concurrent.ExecutionException expected) { }
        }
        System.out.println("One-shot localhost HTTP signaling and rejection cases passed");
    }
}

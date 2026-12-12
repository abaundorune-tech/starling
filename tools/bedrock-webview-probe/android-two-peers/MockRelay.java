package io.github.juanluci.starling.splitprobe;

/** One-shot in-memory SDP relay between exactly two synthetic local pages.
 * Not a NetherNet parser, network signaling client or authentication mechanism.
 */
final class MockRelay {
    enum Action { OFFER, ANSWER, DONE, COMPLETE, REJECT }
    private int stage; // 0=offer, 1=answer, 2=both may finish, 3=complete, -1=poisoned
    private boolean aDone, bDone;
    Action accept(boolean fromA, String data) {
        if (data == null || stage < 0 || stage >= 3) return reject();
        if (data.startsWith("offer:") && fromA && stage == 0 && validSdp(data.substring(6))) {
            stage = 1; return Action.OFFER;
        }
        if (data.startsWith("answer:") && !fromA && stage == 1 && validSdp(data.substring(7))) {
            stage = 2; return Action.ANSWER;
        }
        if (data.equals("done") && stage == 2 && !(fromA ? aDone : bDone)) {
            if (fromA) aDone = true; else bDone = true;
            if (aDone && bDone) { stage = 3; return Action.COMPLETE; }
            return Action.DONE;
        }
        return reject();
    }
    boolean readyForFrames() { return stage == 2; }
    private boolean validSdp(String sdp) {
        // Only a crude memory bound and marker for this test. No SDP validation/trust.
        return sdp.length() >= 32 && sdp.length() <= 65536 && sdp.startsWith("v=0\r\n");
    }
    private Action reject() { stage = -1; return Action.REJECT; }
}

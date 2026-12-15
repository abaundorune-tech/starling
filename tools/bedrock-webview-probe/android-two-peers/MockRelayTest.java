package io.github.juanluci.starling.splitprobe;

/** Host-JDK state-machine tests. No Android or real SDP needed. */
public final class MockRelayTest {
    private static void eq(Object a, Object b) { if (a != b) throw new AssertionError(a + " != " + b); }
    private static final String SDP = "v=0\r\n" + new String(new char[64]).replace('\0', 'x');
    public static void main(String[] args) {
        MockRelay r = new MockRelay();
        eq(r.accept(true, "offer:" + SDP), MockRelay.Action.OFFER);
        eq(r.accept(false, "answer:" + SDP), MockRelay.Action.ANSWER);
        eq(r.accept(false, "done"), MockRelay.Action.DONE);
        eq(r.accept(true, "done"), MockRelay.Action.COMPLETE);
        eq(r.accept(true, "done"), MockRelay.Action.REJECT);
        r = new MockRelay(); eq(r.accept(false, "offer:" + SDP), MockRelay.Action.REJECT);
        eq(r.accept(true, "offer:" + SDP), MockRelay.Action.REJECT); // poisoned
        r = new MockRelay(); eq(r.accept(true, "done"), MockRelay.Action.REJECT);
        r = new MockRelay(); eq(r.accept(true, "offer:" + new String(new char[65537]).replace('\0', 'x')), MockRelay.Action.REJECT);
        r = new MockRelay(); eq(r.accept(true, "offer:v=0\r\nx"), MockRelay.Action.REJECT);
        r = new MockRelay(); eq(r.accept(true, null), MockRelay.Action.REJECT);
        r = new MockRelay(); eq(r.accept(true, "offer:" + SDP), MockRelay.Action.OFFER);
        eq(r.accept(false, "answer:" + SDP), MockRelay.Action.ANSWER);
        eq(r.accept(true, "done"), MockRelay.Action.DONE);
        eq(r.accept(true, "done"), MockRelay.Action.REJECT);
        System.out.println("Synthetic relay state and limits passed");
    }
}

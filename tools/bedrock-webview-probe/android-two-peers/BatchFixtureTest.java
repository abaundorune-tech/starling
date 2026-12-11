package io.github.juanluci.starling.splitprobe;
public final class BatchFixtureTest {
    private static void require(boolean ok) { if (!ok) throw new AssertionError(); }
    public static void main(String[] args) {
        BatchFixture f=new BatchFixture();
        require(f.reply("batch:/v8CVQE=") != null); require(f.complete());
        require(f.reply("batch:/v8CVQE=") == null);
        f=new BatchFixture(); require(f.reply("batch:/v8CVQA=") == null);
        f=new BatchFixture(); require(f.reply("batch:/v8CVQE") == null);
        System.out.println("Synthetic batch fixture rejects replay and malformed data");
    }
}

package io.github.juanluci.starling.splitprobe;
public final class BatchFixtureTest {
    private static void require(boolean ok) { if (!ok) throw new AssertionError(); }
    public static void main(String[] args) {
        BatchFixture f=new BatchFixture();
        String reply = f.reply("batch:/v8CVQE=");
        require(reply != null && reply.startsWith("batch-result:"));
        byte[] bytes = java.util.Base64.getDecoder().decode(reply.substring(13));
        require(bytes.length == 204 && (bytes[0] & 255) == 254 && (bytes[2] & 255) == 200);
        require(bytes[3] == 1 && bytes[4] == 0x55);
        for (int i = 1; i < 200; i++) require((bytes[i + 4] & 255) == i);
        require(f.complete());
        require(f.reply("batch:/v8CVQE=") == null);
        f=new BatchFixture(); require(f.reply("batch:/v8CVQA=") == null);
        f=new BatchFixture(); require(f.reply("batch:/v8CVQE") == null);
        System.out.println("Synthetic batch fixture rejects replay and malformed data");
    }
}

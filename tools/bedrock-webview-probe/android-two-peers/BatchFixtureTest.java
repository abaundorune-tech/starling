package io.github.juanluci.starling.splitprobe;
public final class BatchFixtureTest {
    private static void require(boolean ok) { if (!ok) throw new AssertionError(); }
    public static void main(String[] args) {
        BatchFixture f=new BatchFixture();
        String reply = f.reply("batch:/wJVAQ==");
        require(reply != null && reply.startsWith("batch-result:"));
        byte[] bytes = java.util.Base64.getDecoder().decode(reply.substring(13));
        require(bytes.length == 203 && (bytes[0] & 255) == 255 && (bytes[1] & 255) == 200);
        require(bytes[2] == 1 && bytes[3] == 0x55);
        for (int i = 1; i < 200; i++) require((bytes[i + 3] & 255) == i);
        require(f.complete());
        require(f.reply("batch:/wJVAQ==") == null);
        f=new BatchFixture(); require(f.reply("batch:/wJVAA==") == null);
        f=new BatchFixture(); require(f.reply("batch:/wJVAQ") == null);
        System.out.println("Synthetic batch fixture rejects replay and malformed data");
    }
}

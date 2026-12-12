package io.github.juanluci.starling.splitprobe;
public final class BatchFixtureTest {
    private static void require(boolean ok) { if (!ok) throw new AssertionError(); }
    public static void main(String[] args) throws Exception {
        BatchFixture f=new BatchFixture();
        String reply = f.reply("batch:/wJVAQ==");
        require(reply != null && reply.startsWith("batch-result:"));
        byte[] bytes = java.util.Base64.getDecoder().decode(reply.substring(13));
        require(bytes.length > 127 && bytes[0] == 0);
        java.util.zip.Inflater inflater = new java.util.zip.Inflater(true);
        byte[] decoded = new byte[203];
        try {
            inflater.setInput(bytes, 1, bytes.length - 1);
            int len = inflater.inflate(decoded);
            require(inflater.finished() && inflater.getRemaining() == 0 && len == 202);
        } finally { inflater.end(); }
        require((decoded[0] & 255) == 200 && decoded[1] == 1 && decoded[2] == 0x55);
        for (int i = 1; i < 200; i++) require((decoded[i + 2] & 255) == i);
        require(f.complete());
        require(f.reply("batch:/wJVAQ==") == null);
        f=new BatchFixture(); require(f.reply("batch:/wJVAA==") == null);
        f=new BatchFixture(); require(f.reply("batch:/wJVAQ") == null);
        System.out.println("Synthetic batch fixture rejects replay and malformed data");
    }
}

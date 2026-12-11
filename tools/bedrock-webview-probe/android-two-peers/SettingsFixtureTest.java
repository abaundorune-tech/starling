package io.github.juanluci.starling.splitprobe;
public final class SettingsFixtureTest {
    private static void require(boolean x) { if (!x) throw new AssertionError(); }
    public static void main(String[] args) {
        SettingsFixture f = new SettingsFixture();
        require(f.reply("settings:/gbBAQAACLE=") != null);
        require(f.complete()); require(f.reply("settings:/gbBAQAACLE=") == null); require(!f.complete());
        f = new SettingsFixture(); require(f.reply("settings:/gbBAQAACLA=") == null); require(!f.complete());
        f = new SettingsFixture(); require(f.reply("settings:/gbBAQAACLE") == null);
        System.out.println("Synthetic Bedrock settings fixture rejects modifications and replay");
    }
}

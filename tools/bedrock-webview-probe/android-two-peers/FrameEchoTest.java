package io.github.juanluci.starling.splitprobe;
import java.util.Base64;
public final class FrameEchoTest {
    private static void require(boolean x) { if (!x) throw new AssertionError(); }
    private static String frame(int seq, int part) {
        int start = part * 127, len = Math.min(127, 400 - start);
        byte[] b = new byte[len+1]; b[0] = (byte)(3-part);
        for (int i=0;i<len;i++) b[i+1]=(byte)((start+i)%251);
        return "frame:"+seq+":"+Base64.getEncoder().encodeToString(b);
    }
    public static void main(String[] args) {
        FrameEcho e = new FrameEcho();
        require(e.echo(frame(0,0)) != null);
        require(e.echo("frame:1:AAgHBg==") != null); // unordered between reliable fragments
        for (int p=1;p<4;p++) require(e.echo(frame(p+1,p)) != null);
        require(e.complete()); require(e.echo(frame(5,0)) == null); require(!e.complete());
        e = new FrameEcho(); require(e.echo(frame(1,0)) == null); require(e.echo(frame(0,0)) == null);
        e = new FrameEcho(); require(e.echo("frame:0:AAgHBg") == null); // non-canonical
        e = new FrameEcho(); require(e.echo(frame(0,1)) == null); // wrong fragment
        e = new FrameEcho(); require(e.echo("frame:0:AAgHBg==") != null); require(e.echo("frame:1:AAgHBg==") == null);
        System.out.println("Fixed synthetic native frame echo bounds, ordering and rejection passed");
    }
}

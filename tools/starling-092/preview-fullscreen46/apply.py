#!/usr/bin/env python3
"""Remove phantom gesture-strip padding in immersive Android windows."""
import pathlib
import re
import subprocess
import sys
import tempfile

root = pathlib.Path(sys.argv[1])
java = sys.argv[2] if len(sys.argv) > 2 else "java"
path = root / "packaging/android/java/io/github/juanluci/starling/DisplayPreferences.java"
source = path.read_text()
def replace_once(old, new):
    global source
    if source.count(old) != 1:
        raise SystemExit(f"Expected exactly one source anchor: {old[:80]}")
    source = source.replace(old, new, 1)

replace_once("""            // The navigation gesture still takes priority in immersive mode. Ignore transient
            // status/navigation bar visibility: swiping once must not reflow an open menu.
            android.graphics.Insets edges = insets.getInsetsIgnoringVisibility(
                    WindowInsets.Type.mandatorySystemGestures() | WindowInsets.Type.captionBar()
                            | WindowInsets.Type.displayCutout());
            mandatory = new int[] { edges.left, edges.top, edges.right, edges.bottom };""",
"""            // Hidden status/navigation bars still advertise mandatory gesture regions.
            // Those regions are not occluded pixels: do not shrink fullscreen menus for them.
            // The system continues to own its gestures, and the display cutout is handled below.
            android.graphics.Insets edges = insets.getInsets(WindowInsets.Type.systemBars());
            mandatory = new int[] { edges.left, edges.top, edges.right, edges.bottom };""")
replace_once("""        // The frame fitted above can already exclude a notch or gesture strip. Report only
        // the overlap with the actual surface. IME height has a separate, focus-aware path.""",
"""        // The frame fitted above can already exclude a notch or visible system bar. Report
        // only the overlap with the actual surface. IME height has a separate path.""")
replace_once("""        if (Build.VERSION.SDK_INT == 29) {
            // Android 10 exposes gesture insets relative to the window, not the full display.
            WindowInsets root = window.getDecorView().getRootWindowInsets();
            if (root != null) {
                android.graphics.Insets g = root.getMandatorySystemGestureInsets();
                edges = remainingInsets(edges, new int[] { g.left, g.top, g.right, g.bottom }, new int[4]);
            }
        }
""", """        // Android 10 has no visibility-aware typed bar insets. In the immersive window,
        // preserve the physical cutout; do not reserve its always-on gesture strips or IME.
""")
replace_once("int[] mandatory = new int[4];", "int[] visibleBars = new int[4];")
replace_once("            mandatory = new int[]", "            visibleBars = new int[]")
replace_once("remainingInsets(safe, mandatory,", "remainingInsets(safe, visibleBars,")
replace_once("int[] notch, int[] mandatory, int[] cropped", "int[] notch, int[] visibleBars, int[] cropped")
replace_once("Math.max(notch[i], mandatory[i])", "Math.max(notch[i], visibleBars[i])")
if "getInsetsIgnoringVisibility" in source or "getMandatorySystemGestureInsets" in source:
    raise SystemExit("Always-on gesture reservation remained")
if "insets.getInsets(WindowInsets.Type.systemBars())" not in source:
    raise SystemExit("Visible bar source missing")

# Execute the exact production geometry function against Android's reported bounds,
# both cutout orientations, cropping, visible bars, and tiny/saturated input.
helper = re.search(r"    static int\[\] remainingInsets\(.*?\n    \}", source, re.S).group(0)
harness = """import java.util.Arrays;
class InsetRegression {
""" + helper + """
    static int count;
    static void check(int[] notch, int[] bars, int[] cropped, int[] expected) {
        int[] actual = remainingInsets(notch,bars,cropped);
        if (!Arrays.equals(actual,expected)) throw new AssertionError(Arrays.toString(actual));
        count++;
    }
    public static void main(String[] args) {
        int[] zero = {0,0,0,0};
        check(zero,zero,zero,zero); // observed 1280x720, hidden bars (old gesture regions 48/96)
        check(zero,new int[]{0,48,96,0},zero,new int[]{0,48,96,0});
        check(new int[]{90,0,0,0},zero,zero,new int[]{90,0,0,0});
        check(new int[]{0,0,90,0},zero,zero,new int[]{0,0,90,0});
        check(new int[]{0,65,0,0},zero,zero,new int[]{0,65,0,0});
        check(new int[]{90,0,0,0},zero,new int[]{90,0,0,0},zero);
        check(new int[]{0,0,90,0},new int[]{0,0,96,0},new int[]{0,0,90,0},new int[]{0,0,6,0});
        check(new int[]{90,0,0,0},new int[]{0,48,96,0},new int[]{30,12,20,0},new int[]{60,36,76,0});
        check(new int[]{1,2,3,4},zero,new int[]{20,20,20,20},zero);
        System.out.println("Insets regression: "+count+"/9 passed");
    }
}
"""
with tempfile.TemporaryDirectory() as temp:
    test = pathlib.Path(temp) / "InsetRegression.java"
    test.write_text(harness)
    subprocess.run([java, str(test)], check=True)
path.write_text(source)

# Last Preview step, shared by local preparation and the existing APK recipe.
profiles = pathlib.Path(__file__).resolve().parents[1] / "preview-profiles46" / "apply.py"
subprocess.run([sys.executable, str(profiles), str(root)], check=True)

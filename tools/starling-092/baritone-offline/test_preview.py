import json, math, tempfile, unittest, subprocess, sys, xml.etree.ElementTree as ET
from pathlib import Path
import preview
HELPER=Path(sys.argv.pop(1)).resolve()
class TestPreview(unittest.TestCase):
    def test_success(self):
        rows,s,g,data,points=preview.solve(HELPER,b"S...\n.##.\n...G\n")
        self.assertEqual(data["status"],"ok");self.assertEqual(points[0],s);self.assertEqual(points[-1],g)
        self.assertIsNotNone(ET.fromstring(preview.draw(rows,s,g,data,points)))
    def test_no_route(self):
        rows,s,g,data,points=preview.solve(HELPER,b"S#\n#G")
        self.assertEqual(data["status"],"no_route");self.assertFalse(points)
    def test_invalid(self):
        for raw in (b"SG\n.",b"SSG",b"S G",b"S..",b"\xff",b"x"*20001):
            with self.subTest(raw=raw[:10]),self.assertRaises(preview.InvalidPreview):preview.parse_map(raw)
    def test_reject_invalid_results(self):
        rows,s,g=preview.parse_map(b"S#\n.G")
        valid=dict(schema=1,status="ok",width=2,height=2,length=2.,expanded=2,points=[[0,0],[0,1],[1,1]])
        self.assertTrue(preview.verify(valid,rows,s,g))
        for patch in ({"schema":True},{"points":[[0,0],[1,1]],"length":math.sqrt(2)},{"points":[[0,0],[1,0],[1,1]]},{"points":[[0,0],[0,10],[1,1]]},{"length":float("nan")},{"length":2.1},{"expanded":16385},{"status":"no_route"},{"points":[[0,0],[0,1],[0,0],[1,1]]},{"width":3}):
            with self.subTest(patch=patch),self.assertRaises(preview.InvalidPreview): preview.verify(valid|patch,rows,s,g)
    def test_cli(self):
        with tempfile.TemporaryDirectory() as d:
            d=Path(d);(d/"map.txt").write_text("S...G")
            argv=[sys.executable,str(Path(preview.__file__)), "--helper",str(HELPER),"--map",str(d/"map.txt"),"--output",str(d/"route.svg")]
            a=subprocess.run(argv,capture_output=True);self.assertEqual(a.returncode,0,a.stderr);data=(d/"route.svg").read_bytes()
            self.assertIn(b"polyline",data);ET.fromstring(data)
            self.assertEqual(subprocess.run(argv,capture_output=True).returncode,2);self.assertEqual((d/"route.svg").read_bytes(),data)
if __name__=="__main__":unittest.main(verbosity=2)

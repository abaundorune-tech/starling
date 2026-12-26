"""Offline tests: no network or credentials."""
import base64
import contextlib
import io
import json
import unittest
import urllib.error
from unittest.mock import patch
import dispatcher as d

TASK = "T-0011-A7"
E = {"agent":"A7","task":TASK,"title":"fixture","assignment":"compare",
     "acceptance":"tests","depends_on":[],"state":"assigned",
     "result":f"docs/arena-team/inbox/A7/{TASK}-result.md",
     "patch":f"docs/arena-team/inbox/A7/{TASK}.patch",
     "ref":"arena/0123abcd-starling"}
REPORT = f"# {TASK} — result\nDone.".encode()

class MockResponse:
    def __init__(self, doc): self.raw = json.dumps(doc).encode()
    def __enter__(self): return self
    def __exit__(self, *args): pass
    def read(self, n): return self.raw[:n]

class MemoryOpener:
    def __init__(self):
        self.files = {(d.ROSTER_REF,d.ROSTER):json.dumps({"schema":1,"entries":[E]}).encode()}
        self.calls = []
        self.error = None
    def open(self, request, timeout):
        self.calls.append(request)
        if self.error:
            raise urllib.error.HTTPError(request.full_url,self.error,"hidden",{},None)
        self_path = request.full_url.split("/contents/",1)[1]
        path, _, query = self_path.partition("?")
        if request.method == "PUT":
            body = json.loads(request.data)
            key = body["branch"],path
            if key in self.files:
                raise urllib.error.HTTPError(request.full_url,422,"exists",{},None)
            self.files[key] = base64.b64decode(body["content"])
            return MockResponse({"content":{"sha":d.git_blob(self.files[key])}})
        from urllib.parse import parse_qs
        ref = parse_qs(query)["ref"][0]
        if (ref,path) not in self.files:
            raise urllib.error.HTTPError(request.full_url,404,"missing",{},None)
        data = self.files[(ref,path)]
        return MockResponse({"type":"file","encoding":"base64",
              "size":len(data),"content":base64.b64encode(data).decode(),
              "sha":d.git_blob(data)})

class DispatcherTests(unittest.TestCase):
    def setUp(self):
        self.mem = MemoryOpener()
        self.api = d.GitHub("test-fake-key",self.mem)

    def cli(self, args):
        out, err = io.StringIO(),io.StringIO()
        with contextlib.redirect_stdout(out),contextlib.redirect_stderr(err):
            status=d.main(args,self.api)
        return status, json.loads(out.getvalue()) if out.getvalue() else None,err.getvalue()

    def test_list_entry_point(self):
        status, rows, err = self.cli(["list"])
        self.assertEqual(status,0)
        self.assertEqual(rows[0]["agent"],"A7")
        self.assertEqual(err,"")

    def test_task(self):
        status, rows, err = self.cli(["task","--agent","A7"])
        self.assertEqual(status,0)
        self.assertEqual(rows[0]["assignment"],"compare")

    def test_missing_status(self):
        code, rows,_ = self.cli(["status","--agent","A7"])
        self.assertEqual(code,0)
        self.assertEqual(rows[0]["receipt"],"missing_or_inaccessible")

    def test_received_status_hashes(self):
        self.mem.files[(E["ref"],E["result"])]=REPORT
        self.mem.files[(E["ref"],E["patch"])]=b"patch"
        _, rows,_ = self.cli(["status"])
        self.assertEqual(rows[0]["receipt"],"received_unreviewed")
        self.assertEqual(rows[0]["report_blob"],d.git_blob(REPORT))
        self.assertEqual(len(rows[0]["patch_sha256"]),64)

    def test_wrong_report_task(self):
        self.mem.files[(E["ref"],E["result"])]=f"# {TASK}-EXTRA".encode()
        _, rows,_=self.cli(["status"])
        self.assertEqual(rows[0]["receipt"],"invalid_report_task")

    def test_report_only(self):
        self.mem.files[(E["ref"],E["result"])]=REPORT
        _, rows,_=self.cli(["status"])
        self.assertEqual(rows[0]["receipt"],"report_only_patch_missing_or_inaccessible")

    def test_submit_with_patch_and_idempotent(self):
        with patch("pathlib.Path.read_bytes",side_effect=[REPORT,b"x",REPORT,b"x"]):
            cli=["submit","--agent","A7","--task",TASK,"--report","r","--patch","p"]
            code, result, err=self.cli(cli)
            self.assertEqual((code,result["receipt"],err),(0,"received_unreviewed",""))
            self.assertEqual(self.cli(cli)[0],0)
        put=[r for r in self.mem.calls if r.method=="PUT"]
        self.assertEqual(len(put),2)
        self.assertTrue(all(r.full_url.startswith("https://api.github.com/") for r in put))
        self.assertEqual(self.mem.files[(E["ref"],E["result"])],REPORT)

    def test_no_overwrite(self):
        self.mem.files[(E["ref"],E["result"])]=b"old"
        with patch("pathlib.Path.read_bytes",return_value=REPORT):
            code,_,err=self.cli(["submit","--agent","A7","--task",TASK,"--report","r"])
        self.assertEqual(code,1)
        self.assertIn("not overwritten",err)

    def test_reject_bad_path(self):
        with self.assertRaises(d.DispatchError):
            d.check_entry({**E,"result":"../../secrets"})

    def test_reject_main_branch(self):
        code,_,err=self.cli(["--agent-ref","A7=main","status"])
        self.assertEqual(code,1)
        self.assertIn("exact arena/",err)

    def test_reject_other_agent_ref(self):
        code,_,err=self.cli(["--agent-ref","A7=arena/abcd1234-starling","status"])
        self.assertEqual(code,1)
        self.assertIn("differs from roster",err)

    def test_numbered_branch(self):
        self.assertEqual(d.validate_ref("arena/9ef119ab-a39","A39"),"arena/9ef119ab-a39")
        with self.assertRaises(d.DispatchError):
            d.validate_ref("arena/9ef119ab-a39","A7")
        with self.assertRaises(d.DispatchError):
            d.validate_ref("arena/9ef119ab-a43")

    def test_ref_reject_traversal_and_unrelated_branches(self):
        for ref in ("arena/../main","arena/9ef119ab-a39/../main","arena/9ef119ab-a00",
                    "arena/9ef119ab-a99","arena/9ef119ab-other", "arena/test-starling",
                    "arena-team","main","other/9ef119ab-starling"):
            with self.subTest(ref=ref),self.assertRaises(d.DispatchError):
                d.validate_ref(ref)

    def test_conflicting_report_no_partial_patch(self):
        self.mem.files[(E["ref"],E["result"])]=b"old"
        with patch("pathlib.Path.read_bytes",side_effect=[REPORT,b"x"]):
            code,_,_=self.cli(["submit","--agent","A7","--task",TASK,
                               "--report","r","--patch","p"])
        self.assertEqual(code,1)
        self.assertNotIn((E["ref"],E["patch"]),self.mem.files)

    def test_http_denial_not_swallowed_and_no_token(self):
        self.mem.error=403
        code,_,err=self.cli(["status"])
        self.assertEqual(code,1)
        self.assertEqual(err,"GitHub HTTP 403\n")
        self.assertNotIn("test-fake-key",err)

    def test_corrupted_blob_rejected(self):
        class Corrupt(MemoryOpener):
            def open(self,req,timeout):
                x=super().open(req,timeout)
                doc=json.loads(x.raw);doc["sha"]="0"*40
                return MockResponse(doc)
        with self.assertRaises(d.DispatchError):
            d.load_roster(d.GitHub(None,Corrupt()))

    def test_unknown_ref(self):
        self.mem.files[(d.ROSTER_REF,d.ROSTER)] = json.dumps(
            {"schema":1,"entries":[{k:v for k,v in E.items() if k!="ref"}]}).encode()
        _,rows,_=self.cli(["status"])
        self.assertEqual(rows[0]["receipt"],"branch_unknown")

if __name__=="__main__":
    unittest.main()

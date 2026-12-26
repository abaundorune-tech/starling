#!/usr/bin/env python3
"""Starling task/receipt CLI via the official GitHub Contents REST API."""
import argparse
import base64
import hashlib
import json
import os
import re
import sys
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

REPO = "abaundorune-tech/starling"
ROSTER_REF = "arena-team"
ROSTER = "docs/arena-team/dispatch/SHIFT-2026-12-26.json"
AGENT_RE = re.compile(r"A[1-9][0-9]{0,2}\Z")
TASK_RE = re.compile(r"[A-Z0-9][A-Z0-9-]{2,79}\Z")
BRANCH_RE = re.compile(r"arena/[0-9a-f]{8}-(?:starling|a([1-9]|[1-3][0-9]|4[0-2]))\Z")
MAX_BYTES = 950_000

class DispatchError(Exception):
    pass

class APIError(DispatchError):
    def __init__(self, status):
        self.status = status
        super().__init__(f"GitHub HTTP {status}")

def git_blob(data):
    return hashlib.sha1(f"blob {len(data)}\0".encode() + data).hexdigest()

def validate_ref(ref, agent=None):
    match = BRANCH_RE.fullmatch(ref) if isinstance(ref, str) else None
    if not match:
        raise DispatchError("Agent ref must be exact arena/<8 hex>-starling or arena/<8 hex>-a1..a42")
    if agent and match.group(1) and agent != "A" + match.group(1):
        raise DispatchError("Agent ref suffix does not match agent ID")
    return ref

class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None

class GitHub:
    def __init__(self, token=None, opener=None):
        self.token = token
        self.opener = opener or urllib.request.build_opener(NoRedirect())

    def request(self, method, path, ref, body=None):
        endpoint = f"https://api.github.com/repos/{REPO}/contents/{urllib.parse.quote(path, safe='/')}"
        if method == "GET":
            endpoint += "?" + urllib.parse.urlencode({"ref": ref})
        headers = {"Accept":"application/vnd.github+json",
                   "X-GitHub-Api-Version":"2022-11-28",
                   "User-Agent":"starling-dispatch/1"}
        if self.token:
            headers["Authorization"] = "Bearer " + self.token
        if body is not None:
            headers["Content-Type"] = "application/json"
        request = urllib.request.Request(endpoint,
            data=json.dumps(body).encode("utf-8") if body is not None else None,
            headers=headers, method=method)
        try:
            with self.opener.open(request, timeout=30) as resp:
                response = resp.read(MAX_BYTES * 2 + 4096)
            return json.loads(response)
        except urllib.error.HTTPError as ex:
            raise APIError(ex.code) from None
        except (urllib.error.URLError, TimeoutError, ValueError):
            raise DispatchError("GitHub request failed or invalid response") from None

    def read(self, path, ref):
        try:
            doc = self.request("GET", path, ref)
        except APIError as ex:
            if ex.status == 404:
                return None
            raise
        if not isinstance(doc, dict) or doc.get("type") != "file" or doc.get("encoding") != "base64":
            raise DispatchError("Expected ordinary base64 GitHub file below size limit")
        try:
            data = base64.b64decode("".join(doc["content"].split()), validate=True)
        except (ValueError, KeyError, TypeError):
            raise DispatchError("Invalid base64 response") from None
        if len(data) > MAX_BYTES or doc.get("size") != len(data):
            raise DispatchError("Invalid or oversized blob")
        if data.startswith(b"version https://git-lfs.github.com/spec/v1"):
            raise DispatchError("Git LFS pointer is not a receipt")
        if doc.get("sha") != git_blob(data):
            raise DispatchError("GitHub blob hash mismatch")
        return {"sha": doc["sha"], "sha256": hashlib.sha256(data).hexdigest(), "data": data}

    def create_once(self, path, ref, data):
        validate_ref(ref)
        if not self.token:
            raise DispatchError("GITHUB_TOKEN is required to submit")
        if len(data) > MAX_BYTES:
            raise DispatchError("File exceeds size limit")
        existing = self.read(path, ref)
        if existing:
            if existing["data"] == data:
                return existing["sha"]
            raise DispatchError("Receipt path already exists with different bytes; not overwritten")
        payload = {"message": f"Submit dispatcher receipt: {path.rsplit('/',1)[-1]}",
                   "branch":ref, "content":base64.b64encode(data).decode("ascii")}
        self.request("PUT", path, ref, payload)
        confirmed = self.read(path, ref)
        if not confirmed or confirmed["data"] != data:
            raise DispatchError("Submission not independently confirmed")
        return confirmed["sha"]

def check_entry(e):
    if not isinstance(e, dict):
        raise DispatchError("Invalid roster entry")
    agent, task = e.get("agent"), e.get("task")
    if not isinstance(agent, str) or not AGENT_RE.fullmatch(agent):
        raise DispatchError("Invalid agent ID")
    if not isinstance(task, str) or not TASK_RE.fullmatch(task):
        raise DispatchError("Invalid task ID")
    prefix = f"docs/arena-team/inbox/{agent}/{task}"
    if e.get("result") != prefix + "-result.md":
        raise DispatchError("Report path must be exact per-agent task path")
    if e.get("patch") not in (None, prefix + ".patch"):
        raise DispatchError("Patch path must be exact per-agent task path")
    if e.get("ref") is not None:
        validate_ref(e["ref"], agent)
    if not isinstance(e.get("state"), str):
        raise DispatchError("Invalid task state")
    return e

def load_roster(api):
    row = api.read(ROSTER, ROSTER_REF)
    if row is None:
        raise DispatchError("Roster missing or inaccessible")
    try:
        roster = json.loads(row["data"])
        if roster["schema"] != 1 or not isinstance(roster["entries"], list):
            raise ValueError()
    except (ValueError, KeyError, TypeError):
        raise DispatchError("Invalid roster schema") from None
    entries = [check_entry(e) for e in roster["entries"]]
    keys = [(e["agent"], e["task"]) for e in entries]
    if len(set(keys)) != len(keys):
        raise DispatchError("Duplicate roster task")
    return entries

def report_matches(data, task):
    try:
        line = next((l.strip() for l in data.decode("utf-8").splitlines() if l.strip()), "")
    except UnicodeError:
        return False
    return bool(re.match(r"^#{1,6}\s+" + re.escape(task) + r"(?![A-Z0-9-])", line))

def select(entries, agent=None, task=None):
    if agent and not AGENT_RE.fullmatch(agent):
        raise DispatchError("Invalid agent ID")
    return [e for e in entries if (not agent or e["agent"] == agent)
            and (not task or e["task"] == task)]

def receipts(api, e, ref):
    base = {"agent":e["agent"], "task":e["task"], "queue_state":e["state"]}
    if not ref:
        return {**base, "receipt":"branch_unknown"}
    validate_ref(ref, e["agent"])
    report = api.read(e["result"], ref)
    if report is None:
        return {**base, "ref":ref, "receipt":"missing_or_inaccessible"}
    if not report_matches(report["data"], e["task"]):
        return {**base,"ref":ref,"receipt":"invalid_report_task"}
    result = {**base,"ref":ref,"receipt":"received_unreviewed",
              "report_blob":report["sha"],"report_sha256":report["sha256"]}
    if e.get("patch"):
        patch = api.read(e["patch"],ref)
        if patch is None:
            result["receipt"] = "report_only_patch_missing_or_inaccessible"
        else:
            result["patch_blob"] = patch["sha"]
            result["patch_sha256"] = patch["sha256"]
    return result

def entry_ref(e, overrides):
    ref = e.get("ref")
    override = overrides.get(e["agent"])
    if ref and override and ref != override:
        raise DispatchError("Agent ref override differs from roster")
    return validate_ref(ref or override, e["agent"]) if (ref or override) else None

def parse_overrides(values):
    out = {}
    for value in values:
        agent, sep, ref = value.partition("=")
        if not sep or not AGENT_RE.fullmatch(agent) or agent in out:
            raise DispatchError("Use one --agent-ref AGENT=BRANCH per agent")
        out[agent] = validate_ref(ref, agent)
    return out

def submit(api, e, ref, report_path, patch_path):
    if not ref:
        raise DispatchError("Explicit agent branch required")
    validate_ref(ref, e["agent"])
    report = Path(report_path).read_bytes()
    if not report_matches(report,e["task"]):
        raise DispatchError("Report first nonempty line must be '# EXACT-TASK-ID ...'")
    if len(report) > MAX_BYTES:
        raise DispatchError("Report exceeds size limit")
    # Refuse a conflicting report before uploading any companion patch.
    old_report = api.read(e["result"], ref)
    if old_report and old_report["data"] != report:
        raise DispatchError("Receipt path already exists with different bytes; not overwritten")
    if patch_path:
        if not e.get("patch"):
            raise DispatchError("Roster has no patch output for this task")
        patch = Path(patch_path).read_bytes()
        if len(patch) > MAX_BYTES:
            raise DispatchError("Patch exceeds size limit")
        api.create_once(e["patch"], ref, patch)
    api.create_once(e["result"], ref, report)
    return receipts(api,e,ref)

def main(argv=None, api=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--agent-ref", action="append", default=[], metavar="AGENT=BRANCH",
                        help="Exact branch override (before subcommand)")
    subs = parser.add_subparsers(dest="cmd", required=True)
    for name in ("list","task","status"):
        sub = subs.add_parser(name)
        sub.add_argument("--agent", required=name=="task")
        sub.add_argument("--task", required=False)
    sub = subs.add_parser("submit")
    sub.add_argument("--agent", required=True)
    sub.add_argument("--task", required=True)
    sub.add_argument("--report",required=True)
    sub.add_argument("--patch")
    args = parser.parse_args(argv)
    try:
        overrides = parse_overrides(args.agent_ref)
        api = api or GitHub(os.environ.get("GITHUB_TOKEN"))
        entries = select(load_roster(api), args.agent, args.task)
        if not entries:
            raise DispatchError("No matching tasks")
        if args.cmd == "list":
            result = [{k:e.get(k) for k in ("agent","task","title","state","depends_on")} for e in entries]
        elif args.cmd == "task":
            result = entries
        elif args.cmd == "status":
            result = [receipts(api,e,entry_ref(e,overrides)) for e in entries]
        else:
            if len(entries) != 1:
                raise DispatchError("Submit requires exactly one roster task")
            e = entries[0]
            result = submit(api,e,entry_ref(e,overrides),args.report,args.patch)
        print(json.dumps(result,ensure_ascii=False,indent=2))
        return 0
    except (DispatchError, OSError):
        # Do not expose tokens, API response bodies, or arbitrary local exception paths.
        ex = sys.exc_info()[1]
        print(str(ex) if isinstance(ex, DispatchError) else "Local receipt file read failed",file=sys.stderr)
        return 1

if __name__ == "__main__":
    raise SystemExit(main())

import concurrent.futures, hashlib, json, pathlib, sys, urllib.request
r=pathlib.Path('.')
m={x['id']:x for x in json.loads((r/'version_manifest.json').read_bytes())['versions']}
def load(url,sha,limit):
    assert url.startswith(('https://piston-meta.mojang.com/','https://piston-data.mojang.com/'))
    with urllib.request.urlopen(url,timeout=60) as f:
        b=f.read(limit+1)
    assert len(b)<=limit and hashlib.sha1(b).hexdigest()==sha
    return b
def fetch(v):
    x=m[v]; p=r/v; p.mkdir(exist_ok=True)
    s=json.loads(load(x['url'],x['sha1'],2_000_000))['downloads']['server']
    b=load(s['url'],s['sha1'],s['size'])
    assert len(b)==s['size']
    (p/'server.jar').write_bytes(b)
    print(v,s['sha1'],flush=True)
with concurrent.futures.ThreadPoolExecutor(max_workers=4) as p: list(p.map(fetch,sys.argv[1:]))

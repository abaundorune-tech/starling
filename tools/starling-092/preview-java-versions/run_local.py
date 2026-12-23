"""Loopback only: a delegated probe tests ordinary joining and movement."""
import argparse, contextlib, gzip, hashlib, json, pathlib, re, socket, struct, subprocess, tempfile, time, uuid
p=argparse.ArgumentParser()
p.add_argument('version'); p.add_argument('--username',default='walker264')
p.add_argument('probe',nargs='+')
a=p.parse_intermixed_args()
root=pathlib.Path(__file__).parent.resolve()
jar=root/a.version/'server.jar'
if not re.fullmatch(r'[0-9]+\.[0-9]+(?:\.[0-9]+)?',a.version) or not jar.is_file() or not re.fullmatch(r'[A-Za-z0-9_]{3,16}',a.username):
    p.error('invalid test release or profile')
with contextlib.closing(socket.socket()) as s:
    s.bind(('127.0.0.1',0))
    port=s.getsockname()[1]
with tempfile.TemporaryDirectory(prefix='starling-loopback-',dir=root) as td:
    d=pathlib.Path(td)
    (d/'eula.txt').write_text('eula=true\n')
    offline=uuid.UUID(bytes=hashlib.md5(('OfflinePlayer:'+a.username).encode()).digest(),version=3)
    (d/'whitelist.json').write_text(json.dumps([{'uuid':str(offline),'name':a.username}]))
    (d/'server.properties').write_text(f'server-ip=127.0.0.1\nserver-port={port}\nonline-mode=false\nwhite-list=true\nenforce-whitelist=true\nenforce-secure-profile=false\nlevel-type=minecraft:flat\nlevel-seed=42\nview-distance=3\nsimulation-distance=3\nspawn-protection=0\nenable-query=false\nenable-rcon=false\nmax-players=1\nsync-chunk-writes=false\n')
    log=root/f'{a.version}-local.log'
    with log.open('wb') as out, subprocess.Popen([str(root/'jdk25/bin/java'),'-Xms256m','-Xmx1200m','-jar',str(jar),'nogui'],cwd=d,stdin=subprocess.PIPE,stdout=out,stderr=subprocess.STDOUT,text=True) as server:
        try:
            until=time.monotonic()+120
            while 'Done (' not in log.read_text(errors='replace'):
                if server.poll() is not None or time.monotonic()>until: raise RuntimeError(f'version {a.version} did not start; see {log}')
                time.sleep(.2)
            result=subprocess.run([x.replace('@PORT@',str(port)).replace('@VERSION@',a.version) for x in a.probe],capture_output=True,text=True,timeout=45,cwd=d)
            print(result.stdout,end='')
            print(result.stderr,end='')
            result.check_returncode()
            assert f'{a.username} joined the game' in log.read_text(errors='replace')
            server.stdin.write('save-all flush\n');server.stdin.flush()
        finally:
            if server.poll() is None:
                server.stdin.write('stop\n');server.stdin.flush()
                try: server.wait(timeout=30)
                except subprocess.TimeoutExpired: server.kill();server.wait()
    nbt=list(d.rglob(str(offline)+'.dat'))
    assert len(nbt)==1, 'no test player data persisted'
    matches=re.findall(r'movement expected x=([-+0-9.]+)',result.stdout)
    assert len(matches)==1, 'probe reported no requested motion'
    b=gzip.decompress(nbt[0].read_bytes())
    label=b'\x09\x00\x03Pos\x06\x00\x00\x00\x03'
    assert b.count(label)==1, 'test player NBT does not have a unique position'
    x,y,z=struct.unpack_from('>ddd',b,b.index(label)+len(label))
    assert abs(x-float(matches[0]))<0.0001, f'server stored X={x}, expected {matches[0]}'
    print(f'{a.version}: server persisted position {(x,y,z)} after ordinary movement')

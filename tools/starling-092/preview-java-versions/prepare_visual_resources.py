"""Generate native 26.3 client resource data for a real network/visual binding test."""
import io, json, pathlib, shutil, subprocess, zipfile
root=pathlib.Path(__file__).parent.resolve()
jar=root/'26.3'/'server.jar'
resources=root/'resources'
reports=root/'reports'
resources.mkdir(exist_ok=True)
reports.mkdir(exist_ok=True)
with zipfile.ZipFile(jar) as bundle:
    entry=next(n for n in bundle.namelist() if n.startswith('META-INF/versions/') and n.endswith('.jar'))
    with zipfile.ZipFile(io.BytesIO(bundle.read(entry))) as archive:
        for item in archive.infolist():
            if item.filename.startswith('data/') and not item.is_dir():
                assert '..' not in pathlib.PurePosixPath(item.filename).parts
                archive.extract(item, resources)
subprocess.run([str(root/'jdk25/bin/java'),'-Xmx1g','-DbundlerMainClass=net.minecraft.data.Main','-jar',str(jar),'--reports','--output','out'],cwd=reports,check=True)
generated=reports/'out/reports'
items={f'minecraft:{p.stem}':json.loads(p.read_bytes())['components'] for p in (generated/'minecraft/components/item').glob('*.json')}
assert len(items)>1000
(resources/'items.json').write_text(json.dumps(items))
for name in ('registries.json','commands.json'):
    shutil.copy(generated/name, resources/name)
print(f'Prepared {len(items)} native item definitions')

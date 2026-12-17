#!/usr/bin/env python3
"""Source/launcher gates and a standalone host test of the actual CPU terrain compiler."""
from pathlib import Path
import json
import os
import subprocess
import sys
import tempfile


def require(ok, detail):
    if not ok:
        raise SystemExit(detail)


a, b = map(Path, sys.argv[1:])
gfx = Path('crates/sunrise-client-render/src/gfx')
files = [(src / gfx / 'draw_frame.rs').read_text() for src in (a, b)]
new = files[1]
for left, right in [
    ('self.origins.clear();', 'self.draws.clear();'),
    ('self.translucent_draws.clear();', 'let section_draws = self.draws.len();'),
    ('match self.flat.as_ref().filter(|_| flat_frame) {', '// RenderLevelStageEvent.AfterTranslucentBlocks'),
]:
    stock, actual = [s[s.index(left):s.index(right, s.index(left))] for s in files]
    require(stock == actual, 'Unexpected change to ' + left)
order = [new.index(token) for token in (
    'self.origins.clear();', 'self.quarry.prepare(', 'let stock_near',
    'let stock_far', 'self.translucent_draws.clear();', 'self.quarry.draw(',
    'self.submit_and_present_frame(', 'self.quarry.submitted()',
)]
require(order == sorted(order), 'Unexpected preparation, water or submission order')
for token in (
    'pack: pack_terrain', 'self.external.is_some()', 'split: splits_solid(',
    'gpu_frame || sourced_frame || cull.is_some()', 'self.origins[index]',
    'visible.len() + i', 'storage: self.flat.is_some()', 'if quarry.is_none() && self.flat_on',
):
    require(token in new, 'Missing Quarry guard or input: ' + token)
for code in ('en_us', 'ru_ru', 'de_de'):
    lang = json.loads((b / 'crates/sunrise-client/assets/sunrise/lang' / (code+'.json')).read_text())
    require(lang.get('Quarry (experimental)'), 'Missing Quarry label in ' + code)
    require(lang.get('Vulkan. Disable Mali Fast Terrain. HDR and shader packs use standard terrain.'),
            'Missing Quarry hint in ' + code)
print('Origins, water, compatibility, submission order and EN/RU/DE labels checked.', flush=True)
src = (b / gfx / 'quarry.rs').read_text()
cpu = src[:src.index('struct Page {')]
frame = src[src.index('#[derive(Clone, Copy, Default)]\npub(super) struct Frame'):src.index('// One extra CPU vector')]
tests = (b / gfx / 'quarry_tests.rs').read_text()
unit = 'mod quarry {\n'+cpu+frame+'\n#[cfg(test)] mod tests {\n'+tests+'\n}\n}\n'
with tempfile.TemporaryDirectory(prefix='quarry-compiler-') as name:
    tmp = Path(name)
    (tmp / 'check.rs').write_text(unit)
    subprocess.run([os.environ.get('RUSTC', 'rustc'), '--edition=2024', '--test', '-A', 'dead_code',
                    'check.rs', '-o', 'check'], check=True, cwd=tmp)
    subprocess.run([tmp / 'check'], check=True, cwd=tmp)

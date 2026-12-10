#!/usr/bin/env python3
"""Characterize the 0.9.1 foreground refactor against its unpatched source.

This checks source equivalence and call ordering, not runtime behavior or
background safety. Pass a tree made by prepare.sh; it is never modified.
"""
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
PREFIX = Path('crates/sunrise-client-gameplay/src/game')
FILES = ['game_client.rs', 'runtime/client_tick_steps.rs', 'world/world_update.rs']


def compact(text):
    return re.sub(r'\s+', '', text)


def fragment(text, start, end):
    if text.count(start) != 1:
        raise AssertionError(f'expected exactly one {start!r}')
    return text.split(start, 1)[1].split(end, 1)[0]


def check(before, after):
    foreground = before['game_client.rs']
    moved = after['runtime/client_tick_steps.rs']
    start = 'let target = self.tick_target_millis();'
    final = 'self.client_tick_steps(steps, Some(event_loop))'
    old_tick = start + fragment(foreground, start, final) + final
    new_tick = start + fragment(moved, start, final) + final
    assert compact(old_tick) == compact(new_tick), 'tick ordering or conditions changed'
    assert compact(final + '?;') in compact(foreground), 'original tick call missing'
    updated = after['game_client.rs']
    anchor1 = 'self.report_activity();'
    anchor2 = 'self.extras_frame(elapsed);'
    moved_call = fragment(updated, anchor1, anchor2)
    assert compact(moved_call) == compact('self.advance_client_frame_ticks(elapsed, event_loop)?;')

    poll = '''if let Err(e) = sunrise_level::spans::time("poll_remote", || self.poll_remote()) {
        log::warn!("Sunrise: {e}");
    }'''
    assert compact(poll) in compact(before['world/world_update.rs']), 'original world poll missing'
    assert compact(poll) in compact(after['world/world_update.rs']), 'moved world poll changed'
    world = fragment(after['world/world_update.rs'], 'pub fn client_update_world(&mut self) {',
                     'self.poll_remote_light();')
    assert compact('self.poll_remote_for_frame();') in compact(world)
    assert compact('self.client.title.0.is_some() || self.client.remote.is_none()') in compact(world)
    title = fragment(updated, 'sunrise_level::spans::time("update_world", || self.client_update_world());',
                     'let updated = Instant::now();')
    assert compact(title) == compact('} else { self.poll_remote_for_frame(); }')


def main():
    if len(sys.argv) != 2:
        raise SystemExit(f'usage: {sys.argv[0]} PREPARED_091_TREE')
    root = Path(sys.argv[1]).resolve()
    after = {name: (root / PREFIX / name).read_text() for name in FILES}
    with tempfile.TemporaryDirectory() as temp:
        old = Path(temp)
        for name in FILES:
            dest = old / PREFIX / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(root / PREFIX / name, dest)
        with (HERE / 'foreground-tick-refactor.patch').open('rb') as patch:
            subprocess.run(['patch', '-d', str(old), '-p1', '--batch', '--fuzz=0', '--reverse'],
                           stdin=patch, check=True, stdout=subprocess.DEVNULL)
        before = {name: (old / PREFIX / name).read_text() for name in FILES}
    check(before, after)
    # Verify the check itself fails on a changed tick gate.
    altered = dict(after)
    altered['runtime/client_tick_steps.rs'] = altered['runtime/client_tick_steps.rs'].replace(
        'if steps > 0', 'if steps > 1', 1)
    try:
        check(before, altered)
    except AssertionError:
        pass
    else:
        raise AssertionError('negative check failed to detect an altered tick gate')
    print('Foreground refactor matches original ordering; negative gate check passed.')
    print('This is not a runtime test and does not enable background play.')


if __name__ == '__main__':
    main()

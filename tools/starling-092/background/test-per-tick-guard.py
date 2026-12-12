#!/usr/bin/env python3
"""Check integration shape against the prepared experiment, not runtime safety."""
import re
import sys
from pathlib import Path


def check(root):
    runtime = root / 'crates/sunrise-client-gameplay/src/game/runtime'
    ticks = (runtime / 'client_tick_steps.rs').read_text()
    window = (runtime / 'window_handler.rs').read_text()
    assert ticks.count('self.client_tick_steps_guarded(steps, event_loop, |_| true)') == 1
    assert ticks.count('if steps != 0 && !may_step(self) { return Ok(()); }') == 1
    preamble = ticks.split('pub(in crate::game) fn client_tick_steps_guarded', 1)[1].split('for _ in 0..steps {', 1)[0]
    assert preamble.index('if steps != 0 && !may_step(self) { return Ok(()); }') < preamble.index('self.common.join_world_rest()?;')
    assert ticks.count('if !may_step(self) { return Ok(()); }') == 1
    block = ticks.split('for _ in 0..steps {', 1)[1].split('let started = Instant::now();', 1)[0]
    assert re.sub(r'\s+', '', block) == 'if!may_step(self){returnOk(());}'
    adapter = window.split('fn tick(&mut self)', 1)[1].split('\n    }', 1)[0]
    for token in ['client_tick_steps_guarded', 'may_tick_after_poll',
                  'experimental_background_state()', 'expected', 'r.session.serial()']:
        assert token in adapter, token
    assert 'expected_session: session' in window


if __name__ == '__main__':
    if len(sys.argv) != 2:
        raise SystemExit('usage: test-per-tick-guard.py PREPARED_TREE')
    check(Path(sys.argv[1]))
    print('Prepared experiment checks session/service before world-rest work and each tick.')
    print('Structural test only: an in-flight tick or handler is not proven safe.')

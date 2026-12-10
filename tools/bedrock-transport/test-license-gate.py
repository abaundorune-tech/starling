#!/usr/bin/env python3
"""Exercise declared-license metadata filtering without downloading packages."""
import json
import subprocess
import sys
from pathlib import Path

checker = Path(__file__).with_name('check-licenses.py')
def decision(license_text):
    pkg = {'id': 'test@1', 'name': 'test', 'version': '1', 'license': license_text}
    metadata = {'packages': [pkg], 'resolve': {'nodes': [{'id': pkg['id']}]}}
    return subprocess.run([sys.executable, str(checker)], input=json.dumps(metadata),
                          text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE).returncode == 0

for expression in ['MIT', 'Apache-2.0 OR Unicode-3.0', 'MIT/Apache-2.0', 'Apache-2.0 / MIT']:
    assert decision(expression), expression
for expression in [None, 'Unicode-3.0', '(MIT OR Apache-2.0) AND Unicode-3.0',
                   'MPL-2.0', 'MIT WITH unknown', 'MIT / Unicode-3.0', 'MIT OR']:
    assert not decision(expression), expression
print('license gate tests passed')

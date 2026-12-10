#!/usr/bin/env python3
"""Exercise declared-license metadata filtering without downloading packages."""
import json
import subprocess
import sys
from pathlib import Path

checker = Path(__file__).with_name('check-licenses.py')
def decision(license_text, name='test', version='1'):
    pkg = {'id': f'{name}@{version}', 'name': name, 'version': version, 'license': license_text}
    metadata = {'packages': [pkg], 'resolve': {'nodes': [{'id': pkg['id']}]}}
    return subprocess.run([sys.executable, str(checker)], input=json.dumps(metadata),
                          text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE).returncode == 0

for expression in ['MIT', 'Apache-2.0 OR Unicode-3.0', 'MIT/Apache-2.0', 'Apache-2.0 / MIT']:
    assert decision(expression), expression
for expression in [None, 'Unicode-3.0', '(MIT OR Apache-2.0) AND Unicode-3.0',
                   'MPL-2.0', 'MIT WITH unknown', 'MIT / Unicode-3.0', 'MIT OR']:
    assert not decision(expression), expression
# A permissive manifest must not override a known unresolved data provenance.
for version in ['1.0.0', '1.0.1']:
    for license_text in ['MIT OR Apache-2.0', 'MIT', None]:
        assert not decision(license_text, 'unicode-ident', version), (version, license_text)
# The block is version-specific; metadata remains evaluated for other packages.
assert decision('MIT OR Apache-2.0', 'unrelated-package', '1.0.0')
print('license gate tests passed')

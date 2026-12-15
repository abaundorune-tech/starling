#!/usr/bin/env python3
"""Fail closed unless each resolved package offers only permitted license choices.

Read cargo metadata JSON from stdin. OR permits choosing either branch; AND
requires both. Unknown identifiers, exceptions, absent licenses and malformed
expressions are rejected. Known unresolved file-provenance cases are also
blocked, even if their package metadata passes. No project source is inspected.
"""
import json
import re
import sys

allowed = {'MIT', 'MIT-0', 'BSD-2-Clause', 'BSD-3-Clause', '0BSD', 'ISC',
           'Zlib', 'Apache-2.0', 'Unlicense', 'CC0-1.0'}
# Both versions declare MIT OR Apache-2.0 but upstream's generators identify
# Unicode 14.0.0 UCD as the source of their identifier tables. The applicable
# data terms and project policy have not been resolved. Do not treat the old
# package metadata as proof that the generated data is permitted.
provenance_blocks = {
    ('unicode-ident', '1.0.0'): 'Unicode 14 UCD-derived tables; provenance/license decision required',
    ('unicode-ident', '1.0.1'): 'Unicode 14 UCD-derived tables; provenance/license decision required',
}

token_re = re.compile(r'\s*(\(|\)|AND\b|OR\b|[A-Za-z0-9.+-]+)')

def acceptable(expression):
    if not expression:
        return False
    # Older Cargo manifests used this deprecated syntax. Treat both licenses as
    # mandatory rather than guessing that a choice is permitted. File-level
    # provenance and notice review are still required before distribution.
    if expression.strip() in ('MIT/Apache-2.0', 'Apache-2.0/MIT',
                              'MIT / Apache-2.0', 'Apache-2.0 / MIT'):
        expression = 'MIT AND Apache-2.0'
    tokens = []
    pos = 0
    while pos < len(expression):
        match = token_re.match(expression, pos)
        if not match:
            return False
        tokens.append(match.group(1))
        pos = match.end()
    i = 0
    def term():
        nonlocal i
        if i >= len(tokens):
            raise ValueError()
        tok = tokens[i]
        i += 1
        if tok == '(':
            val = expr()
            if i >= len(tokens) or tokens[i] != ')':
                raise ValueError()
            i += 1
            return val
        if tok in ('AND', 'OR', ')'):
            raise ValueError()
        return tok in allowed
    def conjunction():
        nonlocal i
        val = term()
        while i < len(tokens) and tokens[i] == 'AND':
            i += 1
            rhs = term()
            val = val and rhs
        return val
    def expr():
        nonlocal i
        val = conjunction()
        while i < len(tokens) and tokens[i] == 'OR':
            i += 1
            rhs = conjunction()
            val = val or rhs
        return val
    try:
        result = expr()
        return result and i == len(tokens)
    except ValueError:
        return False

metadata = json.load(sys.stdin)
# Include build and development dependencies; filter-platform is passed to cargo.
ids = {n['id'] for n in metadata['resolve']['nodes']}
failed = []
for pkg in metadata['packages']:
    if pkg['id'] not in ids:
        continue
    reason = provenance_blocks.get((pkg['name'], pkg['version']))
    if reason:
        failed.append(f"{pkg['name']} {pkg['version']}: {reason}")
    elif not acceptable(pkg.get('license')):
        failed.append(f"{pkg['name']} {pkg['version']}: {pkg.get('license')!r}")
if failed:
    print('Licenses require review; refusing to build:\n' + '\n'.join(sorted(failed)), file=sys.stderr)
    sys.exit(1)
print(f"Reviewed license metadata for {len(ids)} resolved packages")

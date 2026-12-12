#!/usr/bin/env python3
"""Expose bounded Rust compiler diagnostics as GitHub annotations, even when logs cannot be downloaded."""
import re
import sys
from pathlib import Path

lines = Path(sys.argv[1]).read_text(encoding='utf-8', errors='replace').splitlines()
starts = [i for i, line in enumerate(lines) if re.match(r'^error(?:\[|:)', line)]
for index in starts[:30]:
    end = min(len(lines), index + 12)
    for next_index in starts:
        if index < next_index < end:
            end = next_index
            break
    text = '\n'.join(lines[index:end])[:3000]
    text = re.sub(r'https?://\S+', '[url]', text)
    text = text.replace('%', '%25').replace('\r', '%0D').replace('\n', '%0A')
    print('::error title=Rust check::' + text)

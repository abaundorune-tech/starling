"""Expose a bounded, redacted compiler failure in the run annotation.

GitHub-hosted log downloads are not always available to the build requester. This runs only on
native compilation output, before any signing secrets are provided to the packaging step.
"""
import re
import sys
from pathlib import Path

lines = Path(sys.argv[1]).read_text(encoding="utf-8", errors="replace").splitlines()
# GitHub truncates annotation messages at 4096 characters. Exclude ordinary compilation
# progress and put the first compiler errors before the final command failure summary.
starts = [i for i, line in enumerate(lines) if re.match(r"^\s*error(?:\[|:)", line)]
selected = []
for index in starts[:4]:
    selected.extend(lines[index : index + 10])
selected.extend(lines[-12:])
text = "\n".join(selected)
text = re.sub(r"https?://\S+", "[url]", text)
text = re.sub(r"[A-Za-z0-9_+/=-]{80,}", "[long token]", text)
text = text[:3000].replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")
print("::error title=Native build failed::" + text)

"""Expose a bounded, redacted compiler failure in the run annotation.

GitHub-hosted log downloads are not always available to the build requester. This runs only on
native compilation output, before any signing secrets are provided to the packaging step.
"""
import re
import sys
from pathlib import Path

lines = Path(sys.argv[1]).read_text(encoding="utf-8", errors="replace").splitlines()
start = max(0, len(lines) - 100)
text = "\n".join(lines[start:])[-12000:]
text = re.sub(r"https?://\S+", "[url]", text)
text = re.sub(r"[A-Za-z0-9_+/=-]{80,}", "[long token]", text)
text = text.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")
print("::error title=Native build failed::" + text)

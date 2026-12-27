"""Prints one version's part of the changelog: python scripts/changes.py 1.0.0"""

import pathlib
import re
import sys

sys.stdout.reconfigure(encoding="utf-8")
text = pathlib.Path("CHANGELOG.md").read_text(encoding="utf-8")
part = re.search(rf"^## {re.escape(sys.argv[1])}\b[^\n]*\n(.*?)(?=^## |\Z)", text, re.M | re.S)
if part is None:
    sys.exit(f"CHANGELOG.md has nothing about version {sys.argv[1]}")
print(part[1].strip())

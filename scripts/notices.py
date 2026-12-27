"""Prints the license notices of every library Tangent is built with."""

import json
import pathlib
import subprocess
import sys

sys.stdout.reconfigure(encoding="utf-8")
command = ["cargo", "metadata", "--format-version", "1", "--locked"]
packages = json.loads(subprocess.run(command, check=True, capture_output=True).stdout)["packages"]

print("Tangent is built with these libraries. Their source code is at the links below.")
for package in sorted(packages, key=lambda p: (p["name"], p["version"])):
    if package["source"] is None:
        continue
    name, version = package["name"], package["version"]
    print(f"\n{'=' * 78}\n{name} {version} ({package['license']})")
    print(package["repository"] or f"https://crates.io/crates/{name}")
    folder = pathlib.Path(package["manifest_path"]).parent
    for file in sorted(folder.iterdir()):
        named = file.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE"))
        if named and file.is_file():
            print(f"\n--- {file.name}\n{file.read_text(encoding='utf-8', errors='replace').strip()}")

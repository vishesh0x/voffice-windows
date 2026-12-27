#!/usr/bin/env python3
"""Takes the pictures out of a log of tools/look.ps1: shots.py LOG FOLDER"""
import base64
import re
import sys

log, folder = sys.argv[1:3]
name, parts = None, []
for line in open(log, encoding="utf-8", errors="replace"):
    line = re.sub(r"^\S+Z ", "", line.rstrip("\r\n").lstrip("\ufeff"))
    if line.startswith("SHOT "):
        name, parts = line.split()[1], []
        print(line)
    elif line.startswith("PIC ") and name:
        parts.append(line[4:].strip())
    elif line.startswith("END ") and name:
        if re.fullmatch(r"[\w-]+", name):
            open(f"{folder}/{name}.jpg", "wb").write(base64.b64decode("".join(parts)))
        name = None
    elif not re.match(r"PIC ", line):
        pass

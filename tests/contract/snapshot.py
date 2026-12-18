#!/usr/bin/env python3
"""Collect what the scenario left on disk, for the behaviour recording.

Writes three files into <out dir>:
- files.txt   every text file Magvault wrote (configs, magcards, MHL, lists, exports,
              requests and results, caches), grouped by normalised path. Files whose
              paths differ only by a generated ID are one group, contents sorted.
- logs.txt    the server and client log lines, without their time stamps, normalised,
              sorted and de-duplicated (serve and the clients write concurrently, so the
              order and the count of repeated lines are not stable; the wording is).
- schema.txt  the database schema and the meta keys.

Usage: snapshot.py <work dir> <out dir> <user> <host>
"""
import os
import sqlite3
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import normalize  # noqa: E402  (this folder's normalize.py)

work, out, user, host = sys.argv[1:5]

# Folders and files that are not Magvault's own output, or that change on their own.
# The work folder's own top level holds the scenario's scratch files, not Magvault's.
# "run" holds the health file (PLAN.md D34): serve rewrites it every 60 s, so what it says at
# the end depends on timing; the transcript records it through `status --check` and the gate.
SKIP_DIRS = {"cards", "out", "run"}
LOG_DIRS = ("srv/logs", "cli/logs")
MAX_TEXT = 256 * 1024


def normalise(text: str) -> str:
    return normalize.normalise(text, work, user, host)


def is_text(data: bytes) -> bool:
    if b"\0" in data:
        return False
    try:
        data.decode("utf-8")
    except UnicodeDecodeError:
        return False
    return True


groups = {}
for root, dirs, files in os.walk(work):
    rel_root = os.path.relpath(root, work)
    top = rel_root.split(os.sep)[0]
    if top in SKIP_DIRS or any(rel_root == d or rel_root.startswith(d + os.sep) for d in LOG_DIRS):
        dirs[:] = []
        continue
    dirs.sort()
    if rel_root == ".":
        continue
    for name in sorted(files):
        path = os.path.join(root, name)
        if os.path.islink(path) or os.path.getsize(path) > MAX_TEXT:
            continue
        if name.endswith((".sqlite", ".sqlite-journal")):
            continue
        with open(path, "rb") as f:
            data = f.read()
        if not is_text(data):
            continue
        key = normalise(os.path.join("<W>", os.path.relpath(path, work)))
        groups.setdefault(key, []).append(normalise(data.decode("utf-8")))

with open(os.path.join(out, "files.txt"), "w") as f:
    for key in sorted(groups):
        contents = sorted(groups[key])
        f.write(f"=== {key}  ({len(contents)} file(s))\n")
        for i, c in enumerate(contents):
            if i:
                f.write("--- next copy\n")
            f.write(c if c.endswith("\n") or not c else c + "\n")
        f.write("\n")

lines = set()
for d in LOG_DIRS:
    p = os.path.join(work, d)
    if not os.path.isdir(p):
        continue
    for name in sorted(os.listdir(p)):
        with open(os.path.join(p, name), encoding="utf-8", errors="replace") as f:
            for line in f:
                line = line.rstrip("\n")
                # "<time>  LEVEL  module  message": drop the time stamp only.
                parts = line.split("  ", 1)
                body = parts[1] if len(parts) == 2 and parts[0][:4].isdigit() else line
                lines.add(f"{d.split('/')[0]}: {body}")
with open(os.path.join(out, "logs.txt"), "w") as f:
    f.write("".join(sorted(set(normalise("\n".join(sorted(lines)) + "\n").splitlines(keepends=True)))))

db = sqlite3.connect(os.path.join(work, "srv/db/magvault.sqlite"))
with open(os.path.join(out, "schema.txt"), "w") as f:
    for (sql,) in db.execute("select sql from sqlite_master where sql is not null order by type, name"):
        f.write(sql.strip() + ";\n")
    f.write("\n-- meta keys\n")
    for (key,) in db.execute("select key from meta order by key"):
        f.write(key + "\n")
    f.write("\n-- schema_version\n")
    f.write(str(db.execute("select value from meta where key='schema_version'").fetchone()[0]) + "\n")

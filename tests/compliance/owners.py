#!/usr/bin/env python3
"""The Owners table (docs/architecture.md, "Owners: where each thing lives") and the
compliance ratchet name the same checks (docs/coding-rulebook.md §2).

Fails, naming each case, when:
- a measure in tests/compliance-baseline.txt is not in the table (a check no one can find);
- the table names a measure that does not exist (a check that was never built);
- the table names a test with no `fn <name>(` under src/ or tests/ (renamed or removed).

Run by tests/compliance.sh. Usage: owners.py
"""
import os
import re
import sys

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
DOC = os.path.join(REPO, "docs", "architecture.md")
BASE = os.path.join(REPO, "tests", "compliance-baseline.txt")
HEADING = "## Owners: where each thing lives"


def section():
    with open(DOC, encoding="utf-8") as f:
        text = f.read()
    start = text.find(HEADING)
    if start < 0:
        sys.exit(f"owners: docs/architecture.md has no {HEADING!r} section")
    end = text.find("\n## ", start + len(HEADING))
    return text[start:] if end < 0 else text[start:end]


def baseline():
    with open(BASE, encoding="utf-8") as f:
        return {line.split()[0] for line in f if line.strip() and not line.startswith("#")}


def test_names():
    names = set()
    for top in ("src", "tests"):
        for root, _, files in os.walk(os.path.join(REPO, top)):
            for f in files:
                if f.endswith(".rs"):
                    with open(os.path.join(root, f), encoding="utf-8") as fh:
                        names.update(re.findall(r"\bfn (\w+)\s*\(", fh.read()))
    return names


def problems(text, measures, fns):
    named = set(re.findall(r"measure `(\w+)`", text))
    tests = set(re.findall(r"test `(\w+)`", text))
    out = [f"measure {m} is in the baseline but not in the Owners table" for m in sorted(measures - named)]
    out += [f"the Owners table names measure {m}, which does not exist" for m in sorted(named - measures)]
    out += [f"the Owners table names test {t}, which no `fn {t}(` defines" for t in sorted(tests - fns)]
    return out


def main():
    found = problems(section(), baseline(), test_names())
    if found:
        print("owners: the Owners table and the checks disagree:")
        for p in found:
            print(f"  {p}")
        sys.exit(1)


if __name__ == "__main__":
    main()

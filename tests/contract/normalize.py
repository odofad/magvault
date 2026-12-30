#!/usr/bin/env python3
"""Normalise recorded output for the behaviour recording (tests/contract/run.sh).

Only values that change from run to run or machine to machine are replaced: generated
UUIDs and short job IDs, times, today's date, the work directory, the account and host
names, process IDs, free space, durations, and the commit Magvault is built from. Everything else (wording, layout, exit
codes, hashes of the fixed test files) is kept as is, so a change to it shows up as a
difference against the reference copies.

Usage: normalize.py <work dir> <user> <host>   (text on stdin, normalised text on stdout)
"""
import datetime
import re
import sys

today = datetime.datetime.now(datetime.timezone.utc)
dates = {today.strftime("%Y-%m-%d"), (today - datetime.timedelta(days=1)).strftime("%Y-%m-%d")}

RULES = [
    # Generated identifiers.
    # (No \b: a mag folder is "<date>_<uuid>", and "_" is a word character.)
    (re.compile(r"(?<![0-9a-f])[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}(?![0-9a-f])"), "<UUID>"),
    # Short job IDs (the first 8 characters of a job's UUID), where Magvault prints them.
    (re.compile(r"\b(job|jobs?:?) [0-9a-f]{8}\b"), r"\1 <ID8>"),
    (re.compile(r"(?m)^[0-9a-f]{8}(?=  +(320p|hq|custom)\b)"), "<ID8>"),
    (re.compile(r"\b(retry|cancel|requeue|priority|show) [0-9a-f]{8}\b"), r"\1 <ID8>"),
    # The commit Magvault is built from, and that commit's date (build.rs; `--version`, `about`).
    (re.compile(r"\b(magvault \d+\.\d+\.\d+ \()([0-9a-f]{7,}|unknown)(-dirty)?\)"), r"\1<COMMIT>)"),
    (re.compile(r"\bcommit ([0-9a-f]{7,}|unknown)(-dirty)? of (\d{4}-\d\d-\d\d|unknown)\b"), "commit <COMMIT> of <DATE>"),
    # A newer build of the list is no change of behaviour.
    (re.compile(r"\b(species list, build )[^\s,]+,"), r"\1<BUILD>,"),
    # Memory addresses in third-party messages.
    (re.compile(r"\b0x[0-9a-f]+\b"), "<ADDR>"),
    # Times.
    (re.compile(r"\b\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?(Z|[+-]\d\d:?\d\d)?"), "<TIME>"),
    (re.compile(r"\b\d{4}-\d\d-\d\d \d\d:\d\d(:\d\d)?\b"), "<TIME>"),
    (re.compile(r"\b\d{1,2} [A-Z][a-z]{2} \d{4} \d\d:\d\d\b"), "<TIME>"),
    (re.compile(r"\b1[6-9]\d{8}\b"), "<EPOCH>"),
    (re.compile(r"\b\d\d:\d\d:\d\d\b"), "<CLOCK>"),
    # ASC MHL: manifest names carry their creation time (`_<date>_<hhmmss>Z.mhl`), and the
    # chain file holds each manifest's hash, which therefore changes with that time too.
    (re.compile(r"(\d{4}-?\d\d-?\d\d)_\d{6}Z"), r"\1_<HHMMSS>Z"),
    (re.compile(r"<c4>c4[0-9A-Za-z]+</c4>"), "<c4><MANIFEST-HASH></c4>"),
    # Durations and process IDs.
    (re.compile(r"\bin \d+(\.\d+)? ?(s|ms)\b"), "in <N> s"),
    (re.compile(r"\b\d+(\.\d+)? s ago\b"), "<N> s ago"),
    (re.compile(r"\bpid \d+\b"), "pid <PID>"),
    # Byte counts that include the files Magvault writes into a mag (magcard, ASC MHL):
    # those hold `<user>@<host>` and the host name, so their size depends on the account
    # and machine. The rsync test double's progress lines report such totals, and so does
    # the staging line's "used" figure. Counts of files (xfr#, to-chk) are kept.
    (re.compile(r"(?<![\d,.])\d{1,3}(?:,\d{3})*(?= +\d+% +[\d.]+[KMG]?B/s)"), "<BYTES>"),
    (re.compile(r"\b\d+%(?= +[\d.]+[KMG]?B/s)"), "<PCT>%"),
    (re.compile(r"\b\d+(\.\d+)? ?([KMGTP]i?B|B) used\b"), "<SIZE> used"),
    # Free space depends on the machine.
    (re.compile(r"\b\d+(\.\d+)? ?([KMGTP]i?B|B) free\b"), "<SIZE> free"),
    # The proxies a client keeps: by the room on its disk.
    (re.compile(r"^(holds +\S+ \S+ of )\d+(\.\d+)? [KMGTP]?B$", re.M), r"\1<SIZE>"),
    (re.compile(r"\b\d+(\.\d+)? ?([KMGTP]i?B|B) (available|avail)\b"), r"<SIZE> \3"),
]


def sort_uuid_runs(text: str) -> str:
    # A last line without "\n" must not be glued to another line by the sort.
    no_final_newline = bool(text) and not text.endswith("\n")
    if no_final_newline:
        text += "\n"
    out, run = [], []
    for line in text.splitlines(keepends=True):
        if line.startswith("<UUID>"):
            run.append(line)
            continue
        out.extend(sorted(run))
        run = []
        out.append(line)
    out.extend(sorted(run))
    joined = "".join(out)
    return joined[:-1] if no_final_newline else joined


def normalise(text: str, work: str, user: str, host: str) -> str:
    text = text.replace(work, "<W>")  # paths first, before anything inside them is touched
    for rx, sub in RULES:
        text = rx.sub(sub, text)
    # Today's date where it is left on its own (file names, dates without a time).
    for d in dates:
        text = text.replace(d, "<TODAY>").replace(d.replace("-", ""), "<TODAYC>")
    text = re.sub(r"<TODAYC>-\d{6}\b", "<TODAYC>-<HHMMSS>", text)
    # Event file names (PLAN.md D29): <YYYYMMDD>T<HHMMSS>Z-<seq>-<event>.txt
    text = re.sub(r"<TODAYC>T\d{6}Z-", "<TODAYC>T<HHMMSS>Z-", text)
    # Lists keyed by a generated UUID come out in UUID order, which is random: sort each run
    # of consecutive lines that start with one (their wording is still compared).
    text = sort_uuid_runs(text)
    # The account and host only where Magvault prints them as such: the account name can
    # be an ordinary word ("root", "magvault"), so it is never replaced on its own.
    u, h = re.escape(user), re.escape(host)
    text = re.sub(rf"\b{u}@{h}\b", "<USER>@<HOST>", text)
    text = re.sub(rf"\b(by|By|account|user|owner|requested_by:?|ingested_by:?) {u}\b", r"\1 <USER>", text)
    text = re.sub(rf"(?m)^((?:created_)?by|name): {u}$", r"\1: <USER>", text)
    text = re.sub(r"(?m)^holder: uid:\d+$", "holder: uid:<UID>", text)
    text = re.sub(rf"<TIME> \| {u} \|", "<TIME> | <USER> |", text)
    text = re.sub(rf"<TIME> {u}: ", "<TIME> <USER>: ", text)
    text = re.sub(rf"/media/{u}/", "/media/<USER>/", text)
    text = re.sub(rf"\b(host|hostname)(:? +){h}\b", r"\1\2<HOST>", text)
    text = re.sub(rf"@{h}\b", "@<HOST>", text)
    # server.txt: the accounts of Magvault that this machine happens to have.
    text = re.sub(r"(?m)^(user|group): magvault\S* \d+\n", "", text)
    text = re.sub(rf"<hostname>{h}</hostname>", "<hostname><HOST></hostname>", text)
    return text


if __name__ == "__main__":
    sys.stdout.write(normalise(sys.stdin.read(), *sys.argv[1:4]))

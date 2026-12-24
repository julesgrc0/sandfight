import json
import os
import subprocess
import sys

REGISTER = "target/xtask/dates.json"


def tracked():
    listing = subprocess.run(
        ["git", "ls-files", "-s", "-z"], check=True, capture_output=True
    ).stdout
    for entry in listing.split(b"\0"):
        if entry:
            meta, path = entry.split(b"\t", 1)
            yield os.fsdecode(path), meta.split()[1].decode()


def save():
    dates = {
        path: [digest, os.lstat(path).st_mtime_ns]
        for path, digest in tracked()
        if os.path.lexists(path)
    }
    os.makedirs(os.path.dirname(REGISTER), exist_ok=True)
    with open(REGISTER, "w", encoding="utf-8") as register:
        json.dump(dates, register)
    print(f"dates.py : {len(dates)} dates enregistrées")


def restore():
    try:
        with open(REGISTER, encoding="utf-8") as register:
            dates = json.load(register)
    except FileNotFoundError:
        print("dates.py : aucune date enregistrée")
        return
    restored = 0
    changed = 0
    for path, digest in tracked():
        known = dates.get(path)
        if known and known[0] == digest and os.path.lexists(path):
            os.utime(path, ns=(known[1], known[1]), follow_symlinks=False)
            restored += 1
        else:
            changed += 1
    print(f"dates.py : {restored} dates rendues, {changed} fichiers modifiés ou nouveaux")


{"save": save, "restore": restore}[sys.argv[1]]()

# /// script
# requires-python = ">=3.11"
# ///
"""Directory-size guideline: a directory should hold at most about LIMIT
source files directly. Split a growing directory into subdirectories by
concept (following SymPy's module structure where one exists), never into
arbitrary chunks. Tests mirror the source tree they test.

This is a guideline, not a gate: the check reports and exits 0 unless
`--strict` is given.

Directories already over the limit are listed in tests/layout_ceilings.txt
with their current direct count. A ceiling may only go down: `--update`
lowers ceilings that improved and drops directories now within the limit;
it never raises a ceiling or adds a directory.

    uv run just/checks/layout_check.py            # report directories over the guideline
    uv run just/checks/layout_check.py --strict   # same, exit 1 if any grew
    uv run just/checks/layout_check.py --update   # ratchet ceilings down
    uv run just/checks/layout_check.py --top 30   # largest directories
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import subprocess
from collections import Counter

ROOT = Path(__file__).resolve().parents[2]
CEILINGS = ROOT / "tests" / "layout_ceilings.txt"
LIMIT = 25
SOURCE = {".rs", ".py", ".c", ".h", ".pyi", ".m", ".js", ".ts"}
HEADER = """\
# Directories over the direct-source-file limit (just/checks/layout_check.py), with
# their ceiling. Ceilings only go down; `just layout-check --update` lowers
# them. Never add a directory or raise a number here: split it instead.
"""


def counts() -> Counter:
    out = subprocess.run(
        ["git", "ls-files"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=True,
        encoding="utf-8",
    ).stdout.splitlines()
    c: Counter = Counter()
    for f in out:
        p = Path(f)
        if p.suffix in SOURCE:
            c[p.parent.as_posix() + "/"] += 1
    return c


def load() -> dict[str, int]:
    if not CEILINGS.exists():
        return {}
    d = {}
    for line in CEILINGS.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if line and not line.startswith("#"):
            path, n = line.rsplit(None, 1)
            d[path] = int(n)
    return d


def save(d: dict[str, int]) -> None:
    body = "".join(f"{p} {n}\n" for p, n in sorted(d.items()))
    CEILINGS.write_text(HEADER + body, encoding="utf-8", newline="\n")


def main() -> int:
    args = sys.argv[1:]
    c = counts()
    if "--top" in args:
        n = int(args[args.index("--top") + 1])
        for p, k in c.most_common(n):
            print(f"{k:6d}  {p}")
        return 0
    ceil = load()
    if "--init" in args:  # one-time: record today's over-limit directories
        if ceil:
            print("ceilings already exist; refusing to re-initialise")
            return 1
        save({p: k for p, k in c.items() if k > LIMIT})
        print(f"recorded {sum(1 for k in c.values() if k > LIMIT)} directories")
        return 0
    bad = []
    for p, k in sorted(c.items()):
        allowed = ceil.get(p, LIMIT)
        if k > allowed:
            bad.append((p, k, allowed))
    if "--update" in args:
        new = {p: c.get(p, 0) for p in ceil if c.get(p, 0) > LIMIT}
        new = {p: min(n, ceil[p]) for p, n in new.items()}
        lowered = sum(1 for p in ceil if new.get(p, 0) < ceil[p])
        save(new)
        print(f"ceilings: {len(ceil)} -> {len(new)} directories, {lowered} lowered")
    for p, k, allowed in bad:
        hint = (
            "consider splitting it by concept"
            if p not in ceil
            else "grew past its recorded size"
        )
        print(f"note: {p}: {k} source files directly (guideline {allowed}); {hint}")
    return 1 if bad and "--strict" in args else 0


if __name__ == "__main__":
    sys.exit(main())

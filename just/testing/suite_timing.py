# /// script
# requires-python = ">=3.12"
# ///
"""Find SymPy tests that run slower on bela than on SymPy itself.

A port to Rust should never be slower than SymPy's Python, so a test
that is much slower points at a missing cache, an allocation-heavy loop
or a weaker algorithm. This times every guarded test once under real
SymPy and once through the SymPy-suite runner on bela, and lists the
ones where bela takes both > --min seconds and > --ratio times as long.

    uv run just/testing/suite_timing.py                    # all guarded files
    uv run just/testing/suite_timing.py ntheory functions  # files under these dirs

Run it on a quiet machine: the timings are wall-clock.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import json
import os

import slots

ROOT = Path(__file__).resolve().parents[2]
PY = ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
GUARD = ROOT / "tests" / "py" / "sympy_suite_passing.txt"

# Times each named test of a SymPy test file under real SymPy, in a child.
SYMPY_TIMER = """
import importlib.util, json, sys, time
path, names = sys.argv[1], sys.argv[2:]
spec = importlib.util.spec_from_file_location("t", path)
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)
out = {}
for n in names:
    t = time.perf_counter()
    try:
        getattr(m, n)()
    except BaseException:
        pass
    out[n] = time.perf_counter() - t
print(json.dumps(out))
"""


def bela_times(rel: str, names: list[str] | None = None) -> dict[str, float]:
    """Actual per-test execution, excluding admission/import/output buffering."""
    env = dict(os.environ, PYTHONHASHSEED="0")
    cmd = [str(PY), str(ROOT / "bench" / "sympy_suite.py"), "--child", rel]
    if names is not None:
        cmd += ["--only", *names]
    result = slots.run(
        cmd, capture_output=True, text=True, env=env, cwd=ROOT, check=True
    )
    for line in result.stdout.splitlines():
        if line.startswith("TIMES "):
            return json.loads(line[len("TIMES ") :])
    raise RuntimeError("guard child did not report actual execution timings")


def sympy_times(path: Path, names: list[str]) -> dict[str, float]:
    out = slots.run(
        [str(PY), "-c", SYMPY_TIMER, str(path), *names],
        env=dict(os.environ, PYTHONHASHSEED="0"),
        capture_output=True,
        text=True,
        check=False,
        cwd=path.parent,
    )
    lines = out.stdout.strip().splitlines()
    return json.loads(lines[-1]) if lines else {}


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("dirs", nargs="*", help="only guarded files under these SymPy dirs")
    ap.add_argument("--ratio", type=float, default=2.0)
    ap.add_argument("--min", type=float, default=0.5, help="seconds on bela")
    args = ap.parse_args()

    sympy_root = Path(
        slots.run(
            [
                str(PY),
                "-c",
                "import importlib.util, os; print(os.path.dirname(importlib.util.find_spec('sympy').origin))",
            ],
            capture_output=True,
            text=True,
            check=True,
        ).stdout.strip()
    )
    by_file: dict[str, list[str]] = {}
    for line in GUARD.read_text(encoding="utf-8").split():
        rel, name = line.split("::", 1)
        if not args.dirs or any(rel.startswith(d) for d in args.dirs):
            by_file.setdefault(rel, []).append(name)

    fallbacks = json.loads(
        (ROOT / "tests" / "py" / "sympy_suite_full_files.json").read_text(
            encoding="utf-8"
        )
    )
    slow = []
    for i, (rel, names) in enumerate(sorted(by_file.items()), 1):
        print(f"[{i}/{len(by_file)}] {rel}", file=sys.stderr)
        ours = bela_times(rel, None if rel in fallbacks else names)
        theirs = sympy_times(sympy_root / rel, sorted(set(names)))
        for n in set(names):
            a, b = ours.get(n), theirs.get(n)
            if a is not None and b is not None and a > args.min and a > args.ratio * b:
                slow.append((a / max(b, 1e-3), a, b, f"{rel}::{n}"))

    slow.sort(reverse=True)
    print(f"{'sympy_bela':>8} {'sympy':>8} {'ratio':>7}  test")
    for ratio, a, b, t in slow:
        print(f"{a:8.2f} {b:8.2f} {ratio:6.1f}x  {t}")
    print(f"{len(slow)} guarded tests are > {args.ratio}x slower on bela")


if __name__ == "__main__":
    main()

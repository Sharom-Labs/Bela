# /// script
# requires-python = ">=3.12"
# ///
"""Arb referee: certified verdicts on SymPy vs bela answers.

    just referee --jsonl target/fuzz/<run>.findings.jsonl   # raw findings
    just referee --results target/fuzz/latest.json          # a fuzz run's findings
    just referee --jsonl <file> --ops integrate,solve --rerun --limit 200

Judges each case's recorded outcomes (``--rerun``: fresh outcomes from the
current SymPy and bela, one worker) with ``_referee_judge`` in a worker of
the project interpreter, which needs python-flint (a dev dependency: ``uv
sync``). Prints the verdict counts and every case where a side is
certifiably wrong; ``--out`` writes all verdicts as JSON lines.

Run long replays on one worker at background priority (``taskpolicy -b``
on macOS, ``nice -n 19`` on Linux).
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import json
import os
import time
from collections import Counter

HERE = Path(__file__).resolve().parents[2] / "just"
sys.path.insert(0, str(HERE))

from just.referee._referee_hook import Referee, available

# SymPy's reference ground types: pure Python, inherited by every worker
# (python-flint, the referee's dependency, would make SymPy use flint's).
os.environ.setdefault("SYMPY_GROUND_TYPES", "python")

KEYS = ("desc", "kind", "op", "arg")


def records(args):
    if args.jsonl:
        for ln in args.jsonl.read_text(encoding="utf-8").splitlines():
            if ln.strip():
                r = json.loads(ln)
                yield {k: r["case"][k] for k in KEYS}, r["sympy"], r["sympy_bela"], r["case"]
    else:
        data = json.loads(args.results.read_text(encoding="utf-8"))
        for f in data["findings"] + data.get("sympy_unstable", []):
            yield f["minimal"], f["sympy"], f["sympy_bela"], f["minimal"]


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    src = ap.add_mutually_exclusive_group(required=True)
    src.add_argument("--jsonl", type=Path, help="raw findings (JSON lines)")
    src.add_argument("--results", type=Path, help="a fuzz results file")
    ap.add_argument("--ops", help="only these operations (comma-separated)")
    ap.add_argument("--limit", type=int, default=0, help="at most this many cases")
    ap.add_argument("--rerun", action="store_true", help="fresh outcomes first")
    ap.add_argument("--timeout", type=float, default=20, help="seconds per judgement")
    ap.add_argument("--out", type=Path, help="write every verdict here (JSON lines)")
    args = ap.parse_args(argv)
    if not available():
        print("referee: python-flint is not installed (uv sync)", file=sys.stderr)
        return 2
    ops = set(args.ops.split(",")) if args.ops else None
    todo = [r for r in records(args) if ops is None or r[0]["op"] in ops]
    if args.limit:
        todo = todo[: args.limit]
    driver = None
    if args.rerun:
        from just.fuzzing._fuzz_run import Driver

        driver = Driver(10.0)
    ref = Referee(args.timeout)
    counts: Counter = Counter()
    per_op: dict = {}
    sink = args.out.open("w", encoding="utf-8") if args.out else None
    t0 = time.monotonic()
    try:
        for i, (case, ref_out, got_out, orig) in enumerate(todo):
            if driver is not None:
                r = driver.run(i, case)
                ref_out, got_out = r["sympy"], r["sympy_bela"]
            res = ref.judge(case, ref_out, got_out)
            v = res["verdict"]
            counts[v] += 1
            per_op.setdefault(case["op"], Counter())[v] += 1
            line = {
                "id": f"{orig.get('seed')}:{orig.get('index')}",
                "case": case,
                "sympy": ref_out,
                "sympy_bela": got_out,
                "referee": res,
            }
            if sink:
                sink.write(json.dumps(line, default=str) + "\n")
                sink.flush()
            if v not in ("uncertified", "equivalent"):
                print(f"{v:12} {line['id']} {case['op']}: {_note(res)}", flush=True)
            if (i + 1) % 50 == 0:
                print(
                    f"  {i + 1}/{len(todo)} judged, {time.monotonic() - t0:.0f}s",
                    flush=True,
                )
    finally:
        ref.close()
        if driver is not None:
            driver.close()
        if sink:
            sink.close()
    print(f"\nreferee: {sum(counts.values())} cases: {dict(counts)}")
    for op, c in sorted(per_op.items()):
        print(f"  {op:16} {dict(c)}")
    return 0


def _note(res):
    parts = []
    for side in ("sympy", "sympy_bela"):
        s = res.get(side)
        if s and s["status"] == "wrong":
            parts.append(f"{side}: {s['note']} {s.get('witness') or ''}")
    return "; ".join(parts)[:200]


if __name__ == "__main__":
    sys.exit(main())

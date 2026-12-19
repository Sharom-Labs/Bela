# /// script
# requires-python = ">=3.12"
# ///
"""Replay factor and Rubi test-suite inputs against native verified operations, one worker.

Run with the worktree's tested extension on PYTHONPATH and one CPU slot.
Each JSONL row identifies the source, outcome and, on refutation, evidence.
"""

import argparse
import json
import queue
import random
import subprocess
import sys
import threading
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT), str(ROOT / "just")]


def rubi_cases(count):
    from just.rubi.rubi_fetch import SOURCES, cache_dir
    from just.rubi.rubi_parse import fullform, parse_file

    root = cache_dir() / "MathematicaSyntaxTestSuite"
    assert (root / ".bela-commit").read_text().strip() == SOURCES[root.name][1]
    paths = sorted(root.rglob("*.m"))
    rng = random.Random(157771312)
    batches = []
    for path in paths:
        statements, errors = parse_file(path)
        if errors:
            print(
                f"{path.relative_to(root)}: {len(errors)} source parse errors",
                file=sys.stderr,
            )
        rows = [
            {
                "origin": f"{path.relative_to(root)}:{i}",
                "source": fullform(s[1]),
                "variable": fullform(s[2]),
            }
            for i, s in enumerate(statements, 1)
            if isinstance(s, list) and s[0] == "List" and len(s) >= 5
        ]
        rng.shuffle(rows)
        if rows:
            batches.append(iter(rows))
    seen = set()
    while batches and len(seen) < count:
        active = []
        for batch in batches:
            row = next(batch, None)
            if row is None:
                continue
            active.append(batch)
            key = (row["source"], row["variable"])
            if key not in seen:
                seen.add(key)
                yield row
                if len(seen) == count:
                    return
        batches = active
    raise ValueError("not enough Rubi cases")


def factor_cases(count):
    from _native_case_types import E
    from _native_cases_data.polys.polynomials import CASES

    from just.fuzzing._fuzz_gen import expr, poly

    seen = set()
    for i, (op, args, _) in enumerate(CASES):
        if (
            op == "factor"
            and args
            and isinstance(args[0], E)
            and str(args[0]) not in seen
        ):
            seen.add(str(args[0]))
            yield {"origin": f"reviewed-polynomials:{i}", "source": str(args[0])}
    reviewed = len(seen)
    # Existing differential campaign seeds; reuse the actual expression and
    # polynomial grammars rather than inventing test-only factor products.
    for i in range(count - reviewed):
        seed = (157771312, 157771314, 1794694402)[i % 3]
        rng = random.Random((seed << 32) | i)
        desc = poly(rng, 3)[1] if i % 4 else expr(rng, 3, True)
        yield {"origin": f"fuzz:{seed}:{i}", "desc": desc}


def features(m, *roots):
    features = set()
    for root in roots:
        for e in m.preorder_traversal(root):
            if isinstance(e, m.Integral):
                features.add("unevaluated-integral")
            elif isinstance(e, m.Piecewise):
                features.add("piecewise-or-conditions")
            elif isinstance(e, m.Float):
                features.add("inexact-numbers")
            elif e in (m.oo, -m.oo, m.zoo, m.nan):
                features.add("nonfinite")
            elif isinstance(e, m.Pow) and not (e.exp.is_Integer and 0 < e.exp <= 64):
                features.add("unsupported-powers")
            elif e.is_Function and e.func not in (m.sin, m.cos, m.exp):
                features.add("unsupported-functions")
            elif e.is_commutative is False:
                features.add("noncommutative")
    return sorted(features)


def evaluate(m, run, row):
    from sympy_bela.sympy.parsing.mathematica import parse_mathematica

    from just.fuzzing._fuzz_gen import build

    phase = "input"
    try:
        if "variable" in row:
            args = [
                parse_mathematica(row["source"]),
                parse_mathematica(row["variable"]),
            ]
        elif "desc" in row:
            args = [build(row["desc"], m)]
        else:
            args = [m.sympify(row["source"])]
        phase = "producer-or-checker"
        report = run(*args)
        verdict = report["verdict"]
        result = {"kind": verdict["kind"]}
        if verdict["kind"] == "unknown":
            phase = "diagnostics"
            result.update(
                reason=verdict["reason"],
                features=features(m, args[0], report["result"]),
            )
            if verdict["reason"] == "unsupported function for certified evaluation":
                checked = [args[0], report["result"]]
                if len(args) == 2:
                    try:
                        checked.append(m.diff(report["result"], args[1]))
                    except (ValueError, TypeError, NotImplementedError):
                        pass
                result["heads"] = sorted(
                    {
                        e.func.__name__
                        for tree in checked
                        for e in m.preorder_traversal(tree)
                        if e.is_Function
                    }
                )
        if verdict["kind"] == "refuted":
            result.update(input=m.srepr(args[0]), result=m.srepr(report["result"]))
            result["obligation"] = verdict["obligation"]
            result["counterexample"] = repr(verdict["counterexample"])
        return result
    except Exception as exc:  # noqa: BLE001 - classify per-case producer errors
        return {
            "kind": "unknown",
            "reason": f"{phase} error: {type(exc).__name__}",
            "detail": str(exc)[:400],
        }


def worker(family):
    import sympy_bela.sympy as sympy_bela
    from just.fuzzing import _checker_ops

    run = getattr(_checker_ops, family)
    print("ready", flush=True)
    for line in sys.stdin:
        result = evaluate(sympy_bela, run, json.loads(line))
        print(json.dumps(result), flush=True)


class Runner:
    def __init__(self, family, seconds):
        self.family, self.seconds = family, seconds
        self.child = None

    def start(self):
        argv = [sys.executable, __file__, self.family, "--worker"]
        self.child = subprocess.Popen(
            argv,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
        )
        self.lines = queue.Queue()
        lines, stdout = self.lines, self.child.stdout

        def read():
            for line in stdout:
                lines.put(line)
            lines.put(None)

        threading.Thread(target=read, daemon=True).start()
        if self.lines.get(timeout=60) != "ready\n":
            raise RuntimeError("worker failed to start")

    def stop(self):
        if self.child is not None:
            self.child.kill()
            self.child.wait()
            self.child.stdin.close()
            self.child.stdout.close()
            self.child = None

    def run(self, row):
        if self.child is None:
            self.start()
        try:
            self.child.stdin.write(json.dumps(row) + "\n")
            self.child.stdin.flush()
            line = self.lines.get(timeout=self.seconds)
            if line is None:
                raise BrokenPipeError
            return json.loads(line)
        except (queue.Empty, BrokenPipeError) as exc:
            self.stop()
            return {
                "kind": "unknown",
                "reason": "case timeout"
                if isinstance(exc, queue.Empty)
                else "worker crashed",
            }


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("family", choices=["factor", "integrate"])
    p.add_argument("--out", type=Path)
    p.add_argument("--count", type=int)
    p.add_argument("--seconds", type=float, default=1.0)
    p.add_argument("--worker", action="store_true", help=argparse.SUPPRESS)
    p.add_argument(
        "--unsupported-replay",
        type=Path,
        help="replay all original unsupported-function rows from this JSONL",
    )
    a = p.parse_args()
    if a.worker:
        worker(a.family)
        return
    if a.out is None or (a.unsupported_replay is None and a.count is None):
        p.error("--out and either --count or --unsupported-replay are required")
    if a.unsupported_replay:
        if a.unsupported_replay.resolve() == a.out.resolve():
            p.error("--unsupported-replay needs a separate input and output")
        rows = (
            {k: row[k] for k in ("origin", "source", "variable", "desc") if k in row}
            for row in map(
                json.loads,
                a.unsupported_replay.read_text(encoding="utf-8").splitlines(),
            )
            if row["kind"] == "unknown"
            and row["reason"] == "unsupported function for certified evaluation"
        )
    else:
        cases = rubi_cases if a.family == "integrate" else factor_cases
        rows = cases(a.count)
    runner = Runner(a.family, a.seconds)
    with a.out.open("w", encoding="utf-8") as out:
        try:
            counts = Counter()
            for row in rows:
                verdict = runner.run(row)
                counts[verdict["kind"]] += 1
                print(json.dumps(row | verdict), file=out, flush=True)
            print(json.dumps(counts, sort_keys=True))
        finally:
            runner.stop()


if __name__ == "__main__":
    main()

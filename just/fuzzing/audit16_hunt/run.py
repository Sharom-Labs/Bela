# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0"]
# ///
"""Run constructive audit descriptors on three isolated black-box producers."""

import argparse
import queue
import sys
from collections import Counter
from pathlib import Path
from time import monotonic

if not __package__:
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from just.fuzzing.audit16_hunt.cases import (
    discrete_term,
    essential_input,
    generate,
    matrix_input,
)
from just.fuzzing.audit16_hunt.cert import (
    DISCRETE_OPS,
    MATRIX_OPS,
    discrete_expected,
    essential_certificate,
    matrix_certificate,
)
from just.fuzzing.hunt15_hunt.cert import Unproved, Wrong, check, wire
from just.fuzzing.hunt15_hunt.run import producer_backend
from just.fuzzing.hunt_guard.import_rows import dumps
from just.fuzzing.hunt_guard.replay import Worker


def produce(m, c):
    op = c["op"]
    if op in MATRIX_OPS:
        a = matrix_input(m, c)
        if op == "eigenvals":
            return a.eigenvals(), a.eigenvals(simplify=True)
        return getattr(a, op)()
    if op in DISCRETE_OPS:
        k, n = m.symbols("k n", integer=True, positive=True)
        term = discrete_term(m, c, k, n)
        lim = k, c["lower"], n
        result = {
            "summation": lambda: m.summation(term, lim),
            "sumdo": lambda: m.Sum(term, lim).doit(),
            "product": lambda: m.product(term, lim),
            "proddo": lambda: m.Product(term, lim).doit(),
        }[op]()
        return [result.subs(n, b).doit() for b in range(c["lower"], c["lower"] + 6)]
    x, f = essential_input(m, c)
    if op == "limit":
        result = m.limit(f, x, 0, dir=c["side"])
        if result.func.__name__ == "Limit":
            raise Unproved("held limit")
        return result
    return getattr(f, op)(x, 0, c["order"], dir=c["side"])


def adapt(backend, *, diagnose_essential=False):
    m, activate = producer_backend(backend)

    def run(c):
        op = c["op"]
        defective = op == "diagonalize" and any(n > 1 for _, n in c["blocks"])
        try:
            with activate():
                result = produce(m, c)
        except Unproved as exc:
            return {"status": "unresolved", "detail": str(exc)}
        except Exception as exc:  # noqa: BLE001 - record producer failure verbatim
            if defective and type(exc).__name__ == "MatrixError":
                return {
                    "status": "pass",
                    "certificate": "defective by the constructed size-two block",
                }
            return {"status": "exception", "detail": f"{type(exc).__name__}: {exc}"}
        try:
            if op in MATRIX_OPS:
                proof = matrix_certificate(m, c, result)
            elif op in DISCRETE_OPS:
                for upper, x in enumerate(result, c["lower"]):
                    want = discrete_expected(c, upper)
                    check(
                        (wire(m, x) - want).expand() == 0,
                        f"exact finite reduction at n={upper} is {want}, got {x}",
                    )
                proof = "six exact finite fibers of the symbolic result, evaluated independently"
            else:
                proof = essential_certificate(m, c, result)
        except Unproved as exc:
            observation = {
                "status": "unresolved",
                "detail": str(exc),
                "value": str(result),
            }
            if diagnose_essential:
                from just.fuzzing.audit16_hunt.essential import growing_remainder

                if growing_remainder(m, c, result):
                    observation["diagnosis"] = "growing-bound-not-an-ordinary-jet"
            return observation
        except Wrong as exc:
            return {"status": "wrong", "detail": str(exc), "value": str(result)}
        return {"status": "pass", "certificate": proof}

    return run, lambda: None


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("output", type=Path)
    p.add_argument(
        "--backend", action="append", choices=("native", "dialect", "reference")
    )
    args = p.parse_args()
    counts = Counter()
    with args.output.open("w", encoding="utf-8", newline="\n") as f:
        for backend in args.backend or ("native", "dialect", "reference"):
            worker = Worker("audit16", backend, 20)
            try:
                for case in generate():
                    try:
                        got = worker.replay({"case": case}, monotonic() + 5)
                    except (BrokenPipeError, EOFError, queue.Empty):
                        worker.close()
                        worker = Worker("audit16", backend, 20)
                        got = {"status": "worker-deadline-or-exit"}
                    counts[backend, case["op"], got["status"]] += 1
                    f.write(dumps(dict(backend=backend, case=case, **got)) + "\n")
                    f.flush()
            finally:
                worker.close()
    for key, n in sorted(counts.items()):
        print(*key, n)


if __name__ == "__main__":
    main()

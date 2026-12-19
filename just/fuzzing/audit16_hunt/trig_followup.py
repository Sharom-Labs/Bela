# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0"]
# ///
"""Bounded trigsimp/fu follow-up using the existing exact half-angle oracle."""

import json
import sys
from collections import Counter
from importlib import import_module
from pathlib import Path

if not __package__:
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from just.fuzzing._fuzz_algebra_checks import check
from just.fuzzing.hunt15_hunt.run import producer_backend


def main():
    counts = Counter()
    for backend in ("native", "dialect", "reference"):
        m, activate = producer_backend(backend)
        with activate():
            fu = import_module(f"{m.__name__}.simplify.fu").fu
            x = m.Symbol("x", real=True)
            s, c = m.sin(x), m.cos(x)
            for a in (-3, -2, -1, 1, 2, 3):
                for expr in (
                    a * (s**2 + c**2) + s**2,
                    a * (s**4 + 2 * s**2 * c**2 + c**4),
                    (1 - c**2) ** 2 + a * s**2,
                    s**2 - a * (1 - c**2),
                ):
                    for operation in ("trigsimp", "fu"):
                        result = (fu if operation == "fu" else m.trigsimp)(expr)
                        try:
                            audit = check(m, "trigsimp", expr, (), {}, result)
                        except ValueError as exc:
                            audit = {"kind": "unknown", "reason": str(exc)}
                        status = audit["kind"]
                        counts[backend, operation, status] += 1
                        if status not in {"proven-by-exact-check", "unknown"}:
                            print(backend, operation, expr, result, audit)
    print(json.dumps({":".join(k): v for k, v in sorted(counts.items())}))


if __name__ == "__main__":
    main()

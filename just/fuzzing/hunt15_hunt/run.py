# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0"]
# ///
"""Run the three hunt-hard-15 producers in isolated, bounded processes."""

import argparse
import queue
import sys
from collections import Counter
from pathlib import Path
from time import monotonic

if not __package__:
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from just.fuzzing.hunt15_hunt.cases import generate, polynomial_data
from just.fuzzing.hunt15_hunt.cert import (
    S,
    Unproved,
    Wrong,
    assumption_certificate,
    assumptions_input,
    polynomial_certificate,
    radical_certificate,
    radical_input,
    wire,
)
from just.fuzzing.hunt_guard.import_rows import dumps
from just.fuzzing.hunt_guard.replay import Worker


def produce(m, case):
    op = case["op"]
    if op in ("groebner", "solve_poly_system"):
        gens, polys, _ = polynomial_data(m, case)
        if op == "solve_poly_system":
            return m.solve_poly_system(polys, *gens)
        return tuple(
            m.groebner(
                polys, *gens, domain=m.QQ, order=case["order"], method=method
            ).exprs
            for method in ("buchberger", "f5b")
        )
    if op in ("is", "ask", "refine"):
        expr, context = assumptions_input(m, case)
        if op == "refine":
            return m.refine(expr, context)
        if op == "is":
            return getattr(expr, "is_" + case["fact"])
        return m.ask(getattr(m.Q, case["fact"])(expr))
    expr = radical_input(m, case)
    if op == "radsimp":
        return m.radsimp(expr, symbolic=case["symbolic"])
    if case["model"] == "dyadic":
        return m.nsimplify(expr, rational=True, rational_conversion="exact")
    digits = case["digits"] + 5 if case["model"] == "tiny" else 8
    return m.nsimplify(expr, rational=False, tolerance=10.0 ** (-digits))


def native_solve(f, x):
    """Call the native operation without the Python solve dialect."""
    from sympy_bela._sympy_bela import NativeCallError, _native_call_as_c

    try:
        return _native_call_as_c("solve", (f, x), {})
    except NativeCallError as exc:
        if exc.args[0] == "NotImplementedError":
            raise NotImplementedError(exc.args[1]) from exc
        raise


def producer_backend(backend):
    from contextlib import contextmanager, nullcontext

    if backend == "reference":
        m = S
        activate = nullcontext
    elif backend == "native":
        import sympy_bela.sympy as m

        activate = nullcontext
    elif backend == "dialect":
        from sympy_bela import install_as_sympy

        def remove_aliases():
            return {
                name: sys.modules.pop(name)
                for name in tuple(sys.modules)
                if name == "sympy" or name.startswith("sympy.")
            }

        @contextmanager
        def activate():
            upstream = remove_aliases()
            sys.modules.update(aliases)
            try:
                yield
            finally:
                aliases.update(remove_aliases())
                sys.modules.update(upstream)

        aliases = {}
        with activate():
            install_as_sympy()
            import sympy as m

            assert m.__version__ == "1.14.0+bela"
    else:
        raise ValueError(backend)

    return m, activate


def adapt(backend):
    m, activate = producer_backend(backend)

    def run(case):
        try:
            with activate():
                result = produce(m, case)
        except Exception as exc:  # noqa: BLE001 - report observed producer error
            return {"status": "exception", "detail": f"{type(exc).__name__}: {exc}"}
        try:
            value = wire(m, result)
            op = case["op"]
            if op in ("groebner", "solve_poly_system"):
                proof = polynomial_certificate(case, value)
            elif op in ("is", "ask", "refine"):
                proof = assumption_certificate(case, value)
            else:
                proof = radical_certificate(case, value)
        except Wrong as exc:
            return {"status": "wrong", "detail": str(exc), "value": str(result)}
        except Unproved as exc:
            return {"status": "unresolved", "detail": str(exc), "value": str(result)}
        return {"status": "pass", "certificate": proof, "value": str(value)}

    return run, lambda: None


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("output", type=Path)
    ap.add_argument("--op", action="append")
    a = ap.parse_args()
    backends = ("native", "dialect", "reference")
    seen = set()
    counts = Counter()
    for backend in backends:
        worker = Worker("hunt15", backend, 20)
        try:
            with a.output.open(
                "w" if backend == "native" else "a", encoding="utf-8", newline="\n"
            ) as out:
                for case in generate():
                    if a.op and case["op"] not in a.op:
                        continue
                    key = backend, dumps(case)
                    if key in seen:
                        continue
                    seen.add(key)
                    try:
                        result = worker.replay({"case": case}, monotonic() + 8)
                    except (BrokenPipeError, EOFError, queue.Empty):
                        worker.close()
                        worker = Worker("hunt15", backend, 20)
                        result = {"status": "worker-deadline-or-exit"}
                    counts[backend, case["op"], result["status"]] += 1
                    out.write(dumps(dict(backend=backend, case=case, **result)) + "\n")
        finally:
            worker.close()
    for key, n in sorted(counts.items()):
        print(*key, n)


if __name__ == "__main__":
    main()

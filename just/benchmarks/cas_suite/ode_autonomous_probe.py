"""Bounded, hint-attributed baseline for the autonomous-conserved chart hunt."""

import argparse
import json
import subprocess
import sys

from .ode_chart_audit import audit
from .ode_syntax import Constructor

HINTS = tuple(
    "2nd_nonlinear_autonomous_conserved" + suffix for suffix in ("", "_Integral")
)
CASES = ("regular", "turning", "equilibrium", "singular", "cubic", "constant-force")
ENGINES = ("native", "strict", "pinned")


def case(s, name):
    x = s.Symbol("x", real=True)
    y = s.Function("y")(x)
    force, value, slope = {
        "regular": (y, 0, 1),
        "turning": (y, 1, 0),
        "equilibrium": (y, 0, 0),
        "singular": (-1 / y, 0, 0),
        "cubic": (3 * y**3, 1, -2),
        "constant-force": (2, 1, 3),
    }[name]
    return x, y, y.diff(x, 2) + force, value, slope


def run_one(engine, name, hint):
    import sympy as ref

    if ref.__version__ != "1.14.0":
        raise RuntimeError(f"expected pinned SymPy 1.14.0, got {ref.__version__}")
    if engine == "pinned":
        s = ref
    else:
        import sympy_bela as _native_root
        import sympy_bela.sympy as s
    solve = (
        _native_root._sympy_bela._native_function("dsolve_native")
        if engine == "native"
        else s.dsolve
    )
    x, y, ode, value, slope = case(s, name)
    try:
        answer = solve(
            ode, y, hint=hint, ics={y.subs(x, 0): value, y.diff(x).subs(x, 0): slope}
        )
    except (ValueError, NotImplementedError) as exc:
        return {"status": "declined", "reason": f"{type(exc).__name__}: {exc}"}
    _, f, source, _, _ = case(ref, name)
    candidates = answer if isinstance(answer, (list, tuple)) else [answer]
    if not candidates:
        return {"status": "empty"}
    checks = []
    for candidate in candidates:
        raw = s.srepr(candidate)
        try:
            verdict, reason = audit(
                source, f, Constructor(ref).candidate(raw), 0, value, slope
            )
        except ValueError as exc:
            verdict, reason = "inconclusive", f"unsupported candidate encoding: {exc}"
        checks.append({"verdict": verdict, "reason": reason, "candidate_srepr": raw})
    return {"status": "returned", "branches": checks}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--seconds", type=float, default=4, help="wall deadline per row"
    )
    parser.add_argument("--engine", action="append", choices=ENGINES)
    parser.add_argument("--case", action="append", choices=CASES)
    parser.add_argument("--one", nargs=3, metavar=("ENGINE", "CASE", "HINT"))
    args = parser.parse_args()
    if args.one:
        print(json.dumps(run_one(*args.one)))
        return
    for engine in args.engine or ENGINES:
        for name in args.case or CASES:
            for hint in HINTS:
                try:
                    child = subprocess.run(
                        [
                            sys.executable,
                            "-m",
                            __spec__.name,
                            "--one",
                            engine,
                            name,
                            hint,
                        ],
                        capture_output=True,
                        text=True,
                        timeout=args.seconds,
                        check=False,
                    )
                    result = (
                        json.loads(child.stdout)
                        if child.returncode == 0
                        else {"status": "error", "reason": child.stderr.strip()}
                    )
                except subprocess.TimeoutExpired:
                    result = {"status": "timeout"}
                print(
                    json.dumps(dict(engine=engine, case=name, hint=hint, **result)),
                    flush=True,
                )


if __name__ == "__main__":
    main()

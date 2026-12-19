# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0", "sympy_bela"]
# ///
"""Replay checked-in inputs through both solvers; run the mutation audit first."""

import json
import sys
from time import monotonic

import sympy as S
import sympy_bela.sympy as R
from audit import audit
from hunt import Case, check, expected, generator, rows

if S.__version__ != "1.14.0":
    raise RuntimeError(f"pinned reference must be SymPy 1.14.0, got {S.__version__}")


def upstream():
    for op, fn, tests in [
        (
            "solve",
            "solvers/tests/test_solvers.py",
            [
                ("x**2 - 4", 127),
                ("x**3 - 15*x - 4", 248),
                ("sqrt(x) - 2", 269),
                ("x + 1/x - 1", 285),
                ("x**5 + 3*x**3 + 7", 309),
                ("x**6 - 2*x + 2", 339),
                ("log(x-3) + log(x+3)", 370),
                ("(x - 1)/(1 + 1/(x - 1))", 867),
            ],
        ),
        (
            "solveset",
            "solvers/tests/test_solveset.py",
            [
                ("3*x - 2", 461),
                ("x**2 - 1", 463),
                ("x**3 - 15*x - 4", 466),
                ("x**Rational(1, 3) - 3", 474),
                ("x**5+x**3+1", 475),
                ("x**5-15*x**3-5*x**2+10*x+20", 481),
                ("x**6 - 2*x + 2", 494),
                ("x*(x - 1)**2*(x + 1)*(x**6 - x + 1)", 508),
                ("x*(1-5/x)", 663),
                ("2*x/(x+2)-1", 664),
            ],
        ),
        (
            "roots",
            "polys/tests/test_polyroots.py",
            [
                ("1", 405),
                ("x**9", 407),
                ("(2*x + 1)**10", 413),
                ("(x**4 - 1)**2", 416),
                ("x**4 - 2*x**2 + 1", 432),
                ("x**6-4*x**4+4*x**3-x**2", 434),
                ("x**8-1", 437),
                ("x**3+2*x**2+4*x+8", 458),
            ],
        ),
    ]:
        for f, line in tests:
            yield Case(
                f"up-{op}-{line}",
                op,
                f,
                real=op == "solveset" and line in (461, 463, 466, 474, 475, 663, 664),
                source=f"{fn}:{line}",
            )
    fn = "solvers/tests/test_solveset.py"
    for op, fs, vs, line in [
        (
            "linsolve",
            ("x1+2*x2+x3+x4-7", "x1+2*x2+2*x3-x4-12", "2*x1+4*x2+6*x4-4"),
            "x1 x2 x3 x4",
            1659,
        ),
        ("nonlinsolve", ("x**2-1",), "x", 1831),
        ("nonlinsolve", ("x-y", "0"), "x y", 1834),
        ("nonlinsolve", ("x**2+y-2", "x**2+y"), "x y", 1919),
        ("nonlinsolve", ("(x+y)**2-4", "x+y-2"), "x y", 1922),
        ("nonlinsolve", ("x**2+y-3", "x-y-4"), "x y", 1936),
        ("nonlinsolve", ("-x**2-y**2+z", "-2*x", "-2*y", "1"), "x y z", 1938),
        (
            "nonlinsolve",
            ("-x**2*z**2+x*y*z+y**4", "-2*x*z**2+y*z", "x*z+4*y**3", "-2*x**2*z+x*y"),
            "x y z",
            1941,
        ),
    ]:
        yield Case(f"up-{op}-{line}", op, fs, vs, source=f"{fn}:{line}")


def targets():
    for real in (False, True):
        for i, f in enumerate(
            (
                "log(x)+log(x+2)",
                "log(x-1)+log(x+1)",
                "x**Rational(1,3)+1",
                "x**Rational(2,3)-1",
            )
        ):
            yield Case(f"branch-{real}-{i}", "solveset", f, real=real, source="focused")
    for i, (f, g) in enumerate(
        (
            ("x*x+y*y-1", "x*y"),
            ("x*x+y*y+1", "x*y"),
            ("x*x+y*y-1", "x+y-1"),
            ("x**2-y*y", "x*y-1"),
            ("(x*x+y*y-1)**2", "x*y"),
        )
    ):
        for op in ("solve", "nonlinsolve"):
            yield Case(
                f"nonshape-{op}-{i}",
                op,
                (f, g),
                "x y",
                source="focused",
                kwargs={"dict": True} if op == "solve" else {},
            )
    for power in (5, 6):
        f = f"x**{power}-x+1"
        for op in ("solve", "solveset", "roots"):
            yield Case(f"isolate-{op}-{power}", op, f, source="focused")
    for f, line in [("x-1", 665), ("x+sqrt(x)-2", 852), ("x/sqrt(x**2+1)", 856)]:
        yield Case(
            f"up-solve-{line}",
            "solve",
            f,
            source=f"solvers/tests/test_solvers.py:{line}",
        )
    for i, eq in enumerate(("x**2-1", "x*(x-1)*(x+1)", "x**2+1")):
        yield Case(
            f"positive-solve-{i}",
            "solve",
            eq,
            facts={"x": {"positive": True}},
            source="focused",
        )


def periodic(case, fs, vs, m, raw):
    """Check the zero set of a real affine sine as a union of integer lattices."""
    if case.fn != "solveset" or not case.real:
        return None
    f, x = fs[0], vs[0]
    if f.func != S.sin:
        return None
    p = S.Poly(f.args[0], x, domain=S.QQ)
    if p.degree() != 1:
        return None
    a, b = p.all_coeffs()
    # sin(a*x+b)=0 iff (a*x+b)/pi is an integer.
    rs = raw if m is S else S.sympify(m.srepr(raw))
    parts = rs.args if isinstance(rs, S.Union) else (rs,)
    classes = []
    for item in parts:
        if not isinstance(item, S.ImageSet) or item.base_set != S.S.Integers:
            return "unverified", "not a union of integer lattices"
        (k,) = item.lamda.variables
        q = S.Poly(S.expand((a * item.lamda.expr + b) / S.pi), k, domain=S.QQ)
        if q.degree() != 1:
            return "unverified", "lattice is not affine"
        period, residue = q.all_coeffs()
        if not period.is_Integer or not residue.is_Integer:
            return "wrong", "lattice contains a nonzero sine value"
        classes.append((abs(int(period)), int(residue)))
    from math import lcm

    modulus = lcm(*(period for period, _ in classes))
    if modulus > 256:
        return "unverified", "lattice modulus exceeds proof budget"
    if any(not any((k - r) % p == 0 for p, r in classes) for k in range(modulus)):
        return "missing", "missing residue class of integer phases"
    return "checked", "exact integer phase lattice; all residues covered"


def replay(case):
    fs, vs = case.input(S)
    try:
        n = expected(case, fs, vs)
        why = "certified count (isolation or documented principal branch proof)"
    except Exception as exc:  # noqa: BLE001 - A case-level error is unverified.
        n, why = None, f"{type(exc).__name__}: {exc}"
    values = {}
    for m in (R, S):
        raw = None
        try:
            raw = case.run(m)
            lattice = periodic(case, fs, vs, m, raw)
            outcome, proof = (
                lattice if lattice is not None else check(case, rows(case, m, raw), n)
            )
        except Exception as exc:  # noqa: BLE001 - A case-level error is unverified.
            outcome, proof = "unverified", f"{type(exc).__name__}: {exc}"
        if (
            case.fn == "roots"
            and outcome == "missing"
            and case.eq in ("x**5-x+1", "x**6-x+1")
        ):
            (f,) = case.input(m)[0]
            (x,) = case.input(m)[1]
            try:
                m.roots(f, x, strict=True)
            except Exception as exc:  # noqa: BLE001 - Classify only the documented exception.
                if type(exc).__name__ == "UnsolvableFactorError":
                    outcome = "documented-partial"
                    proof += "; strict=True raises UnsolvableFactorError"
        values[m.__name__.removesuffix(".sympy")] = {
            "outcome": outcome,
            "proof": proof,
            "returned": str(raw),
        }
    return {
        "id": case.id,
        "op": case.fn,
        "eq": case.eq,
        "source": case.source,
        "count": n,
        "count_evidence": why,
        **values,
        "same_display": values["sympy_bela"]["returned"] == values["sympy"]["returned"],
    }


if __name__ == "__main__":
    import argparse

    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", type=int, default=877)
    ap.add_argument("--only", default="")
    a = ap.parse_args()
    print(f"mutation audit: {json.dumps(audit(), sort_keys=True)}", file=sys.stderr)
    for case in [*generator(a.seed), *upstream(), *targets()]:
        if a.only not in case.id:
            continue
        start = monotonic()
        rec = replay(case)
        print(json.dumps(rec, sort_keys=True), flush=True)
        if monotonic() - start > 2:
            print(
                f"{case.id} took {monotonic() - start:.2f}s",
                file=sys.stderr,
            )

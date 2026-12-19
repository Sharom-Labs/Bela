# /// script
# requires-python = ">=3.12"
# ///
"""Small timing set shared by the native and Pyodide runs (docs/notes/wasm-feasibility.md)."""

import time

t0 = time.perf_counter()
import sympy_bela.sympy as S

IMPORT_S = time.perf_counter() - t0

x, y, z = S.symbols("x y z")


# Every repetition uses fresh symbols, so results cached by an earlier run
# don't make later runs free.
def fresh(i):
    return S.symbols(f"x{i} y{i} z{i}")


def case_expand(i):
    x, y, z = fresh(i)
    return S.expand((x + y + z + 1) ** 15)


def case_factor(i):
    x, y, _ = fresh(i)
    return S.factor(x**40 - y**40)


def case_integrate(i):
    x, _, _ = fresh(i)
    return S.integrate(x**3 * S.exp(x) * S.sin(x), x)


def case_solve(i):
    x, _, _ = fresh(i)
    return S.solve(x**4 - 10 * x**2 + 1, x)


def case_det(i):
    m = S.Matrix(4, 4, lambda r, c: S.Symbol(f"a{i}_{r}{c}"))
    n = S.Matrix(12, 12, lambda r, c: (r * 7 + c * 3 + i) % 11 - 5 + (r == c))
    return m.det(), n.det()


def case_smoke():
    out = [
        str(S.expand((x + 1) ** 3)),
        str(S.factor(x**2 - 1)),
        str(S.diff(S.sin(x) * x, x)),
        str(S.integrate(S.cos(x), x)),
        str(S.solve(x**2 - 2, x)),
        str(S.Matrix([[1, 2], [3, 4]]).det()),
        str(S.simplify(S.sin(x) ** 2 + S.cos(x) ** 2)),
        str(S.limit(S.sin(x) / x, x, 0)),
        str(S.series(S.exp(x), x, 0, 4)),
        str(S.N(S.pi, 30)),
        str(S.Rational(1, 3) + S.Rational(1, 6)),
        str(S.latex(S.Integral(x**2, x))),
    ]
    return out


CASES = [case_expand, case_factor, case_integrate, case_solve, case_det]


def run(reps=3):
    lines = [f"import_s {IMPORT_S:.3f}"]
    for line in case_smoke():
        lines.append(f"smoke {line}")
    for case in CASES:
        best = float("inf")
        t = time.perf_counter()
        case(0)
        first = time.perf_counter() - t
        for i in range(1, reps + 1):
            t = time.perf_counter()
            case(i)
            dt = time.perf_counter() - t
            best = min(best, dt)
        lines.append(
            f"{case.__name__[5:]} first={first * 1e3:.1f}ms warm_best={best * 1e3:.1f}ms"
        )
    return "\n".join(lines)


if __name__ == "__main__":
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--smoke", action="store_true")
    parser.add_argument("--reps", type=int, default=3)
    args = parser.parse_args()
    if args.reps < 1:
        parser.error("--reps must be positive")
    if args.smoke:
        print("\n".join(f"smoke {line}" for line in case_smoke()))
    else:
        print(run(args.reps))

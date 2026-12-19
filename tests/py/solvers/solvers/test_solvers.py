"""``solve`` and its helpers (``sympy.solvers.solvers``) against SymPy, on
fixed cases and on seeded random equations and systems."""

import random
import re

import pytest
import sympy
import sympy.solvers.solvers as sympy_solvers
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.solvers.solvers as bela_solvers
from module_namespace import public

CASES = [
    "solve(x**2 - 1, x)",
    "solve(x**2 + 1, x)",
    "solve(x**3 - x, x, dict=True)",
    "solve(x**2 - 4, x, set=True)",
    "solve(x - y, x)",
    "solve(x - y, [x, y])",
    "solve([x + y - 3, x - y - 1], [x, y])",
    "solve([x + y - 3, x - y - 1], [x, y], dict=True)",
    "solve([x + y, 2*x + 2*y], [x, y])",
    "solve([x**2 + y**2 - 2, x - y], [x, y])",
    "solve([x*y - 2, x + y - 3], [x, y])",
    "solve(sqrt(x + 5) - x + 1, x)",
    "solve(exp(x) - 3, x)",
    "solve(2**x - 8, x)",
    "solve(log(x) - 2, x)",
    "solve(sin(x), x)",
    "solve(cos(x) - Rational(1, 2), x)",
    "solve(tan(x) - 1, x)",
    "solve(Abs(x) - 2, x)",
    "solve(x**2 - 2*x + 1, x)",
    "solve((x - 1)/(x - 1), x)",
    "solve(Eq(x**2, 4), x)",
    "solve(x**2 < 4, x)",
    "solve(a*x**2 + b*x + c, x)",
    "solve([a*x + b*y - 1, x - y], [x, y])",
    "solve(x**4 - 1, x)",
    "solve(x**2 - 2, x, check=False)",
    "solve(x**2 - 2, x, rational=False)",
    "solve_linear(x - y, symbols=[x])",
    "solve_linear(x**2 - 1, symbols=[x])",
    "checksol(x**2 - 1, x, 1)",
    "checksol(x**2 - 1, x, 2)",
    "denoms(1/x + 1/(y + 1))",
    "unrad(sqrt(x) + sqrt(x + 1) - 3)",
    "solve_undetermined_coeffs(a*x**2 + b*x + c - (2*x**2 + 3*x + 4), [a, b, c], x)",
    "solve_linear_system(Matrix([[1, 1, 3], [1, -1, 1]]), x, y)",
]


def namespace(M, sv):
    ns = public(M)
    ns.update(public(sv, "__"))
    ns.update({k: M.Symbol(k) for k in "xyzabc"})
    return ns


def show(M, r):
    if isinstance(r, bool):
        return repr(r)
    if isinstance(r, dict):
        return (
            "{" + ", ".join(f"{show(M, k)}: {show(M, v)}" for k, v in r.items()) + "}"
        )
    if isinstance(r, (list, tuple)):
        return "[" + ", ".join(show(M, e) for e in r) + "]"
    if isinstance(r, set):
        return "{" + ", ".join(sorted(show(M, e) for e in r)) + "}"
    return M.srepr(r)


def _run(M, sv, c):
    try:
        return show(M, eval(c, namespace(M, sv)))
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"


def canon(out):
    """Number the ``dummy_index`` values by first appearance."""
    seen = {}
    return re.sub(
        r"dummy_index=(\d+)",
        lambda m: f"dummy_index={seen.setdefault(m.group(1), len(seen))}",
        out,
    )


def run(M, mod, c):
    return canon(_run(M, mod, c))


def unsupported(out):
    return out.startswith("ERR NotImplementedError: not supported")


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, bela_solvers, src) == run(sympy, sympy_solvers, src)


def _random_cases(n=50, seed=1020):
    rng = random.Random(seed)
    out = []
    for i in range(n):
        kind = i % 5
        if kind == 0:
            deg = rng.randint(1, 4)
            cs = [rng.randint(-5, 5) for _ in range(deg + 1)]
            cs[0] = cs[0] or 1
            e = " + ".join(f"({c})*x**{deg - j}" for j, c in enumerate(cs))
        elif kind == 1:
            rs = [rng.randint(-3, 3) for _ in range(3)]
            e = "*".join(f"(x - ({r}))" for r in rs)
        elif kind == 2:
            f = rng.choice(["sin", "cos", "tan"])
            e = f"{f}({rng.randint(1, 3)}*x) - {rng.choice(['0', '1', '-1'])}"
        elif kind == 3:
            e = rng.choice(
                [
                    f"exp({rng.randint(1, 3)}*x) - {rng.randint(1, 9)}",
                    f"{rng.choice(['2', '3'])}**x - {rng.randint(1, 30)}",
                    f"log(x + {rng.randint(1, 4)}) - {rng.randint(0, 3)}",
                    f"sqrt(x + {rng.randint(0, 9)}) - {rng.randint(1, 4)}",
                ]
            )
        else:
            a = [[rng.randint(-3, 3) for _ in range(2)] for _ in range(2)]
            b = [rng.randint(-5, 5) for _ in range(2)]
            e = (
                "["
                + ", ".join(f"({r[0]})*x + ({r[1]})*y - ({bb})" for r, bb in zip(a, b))
                + "], [x, y]"
            )
            out.append(f"solve({e})")
            continue
        out.append(f"solve({e}, x)")
    for _ in range(10):
        c = rng.randint(1, 5)
        d = rng.randint(-3, 3)
        out.append(
            rng.choice(
                [
                    f"solve([x**2 + y**2 - {c}, x - y - ({d})], [x, y], dict=True)",
                    f"solve([x*y - {c}, x + y - ({d})], [x, y])",
                    f"solve([x**2 - y - {c}, y - ({d})], [x, y], set=True)",
                ]
            )
        )
    return out


RANDOM = _random_cases()


@pytest.mark.parametrize("src", RANDOM)
def test_random_same_as_sympy(src):
    mine = run(sympy_bela, bela_solvers, src)
    if unsupported(mine):
        pytest.skip(mine)
    assert mine == run(sympy, sympy_solvers, src)


def test_default_solve_does_not_drop_the_zero_coefficient_fiber():
    a, b, x = sympy_bela.symbols("a b x")
    (root,) = sympy_bela.solve(a * x + b, x)
    assert root == sympy_bela.Piecewise((-b / a, sympy_bela.Ne(a, 0)))
    assert root.subs(a, 0) is sympy_bela.nan
    assert root.subs(a, 2) == -b / 2

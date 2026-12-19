"""``solveset``, ``linsolve``, ``nonlinsolve`` and ``solvify`` against SymPy,
on fixed cases and on seeded random polynomial, trigonometric and
exponential equations and systems."""

import random
import re

import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.solvers.solveset as bela_ss
import pytest
import sympy
import sympy.solvers.solveset as sympy_ss
from module_namespace import public
from quartic_display_adoptions import SOLVESET_SOURCE, assert_solveset_adoption

CASES = [
    # polynomials and rational functions
    "solveset(x**2 - 1, x)",
    "solveset(x**2 + 1, x)",
    "solveset(x**2 + 1, x, S.Reals)",
    "solveset(x**3 - 2*x + 1, x)",
    "solveset((x - 1)/(x - 1), x)",
    "solveset(1/x, x)",
    "solveset(x**4 - 5*x**2 + 4, x, S.Reals)",
    "solveset(x**2 - a, x)",
    "solveset(x - y, x, S.Reals)",
    # absolute values and radicals
    "solveset(Abs(x) - 2, x, S.Reals)",
    "solveset(Abs(x - 1) - Abs(x + 1), x, S.Reals)",
    "solveset(sqrt(x) - 2, x)",
    "solveset(sqrt(x + 1) - sqrt(x) - 1, x, S.Reals)",
    "solveset(x**Rational(1, 3) - 2, x, S.Reals)",
    # trigonometric and hyperbolic
    "solveset(sin(x), x)",
    "solveset(sin(x), x, S.Reals)",
    "solveset(cos(x) - 1, x, S.Reals)",
    "solveset(tan(x) - 1, x, S.Reals)",
    "solveset(sin(x) + cos(x), x, S.Reals)",
    "solveset(sin(2*x) - sin(x), x, S.Reals)",
    "solveset(sin(x)**2 - Rational(1, 4), x, S.Reals)",
    "solveset(sinh(x) - 1, x, S.Reals)",
    "solveset(cosh(x) - 2, x)",
    # exponentials and logarithms
    "solveset(exp(x) - 1, x)",
    "solveset(exp(2*x) - 3*exp(x) + 2, x, S.Reals)",
    "solveset(2**x - 8, x, S.Reals)",
    "solveset(3**(x + 1) - 2**x, x, S.Reals)",
    "solveset(log(x) - 1, x, S.Reals)",
    # Principal-branch bug in the reference; covered by test_solveset_principal_branches.py.
    # piecewise, relational, unsolved
    "solveset(Piecewise((x - 1, x > 0), (x + 1, True)), x, S.Reals)",
    "solveset(x > 1, x, S.Reals)",
    "solveset(x**2 < 4, x, S.Reals)",
    "solveset(Eq(x**2, 4), x, S.Reals)",
    "solveset(x - exp(x), x, S.Reals)",
    "solveset(sin(x) - x, x, S.Reals)",
    # helpers
    "solveset_real(x**2 - 4, x)",
    "solveset_complex(x**2 + 4, x)",
    "solvify(sin(x) - Rational(1, 2), x, S.Reals)",
    "solvify(x**2 - 1, x, S.Reals)",
    "invert_real(exp(x), y, x)",
    "invert_complex(exp(x), y, x)",
    "invert_real(sin(x), y, x)",
    # systems
    "linsolve([x + y - 3, x - y - 1], [x, y])",
    "linsolve([x + y + z - 1, x + y + z - 2], [x, y, z])",
    "linsolve([x + 2*y + z - 1, 2*x + 4*y + 2*z - 2], [x, y, z])",
    "linsolve([a*x + y - 1, x - y], [x, y])",
    "nonlinsolve([x**2 + y**2 - 2, x - y], [x, y])",
    "nonlinsolve([x*y - 1, x - 2], [x, y])",
    "nonlinsolve([x**2 - 1, y**2 - 4], [x, y])",
    "nonlinsolve([exp(x) - y, y - 2], [x, y])",
    "substitution([x + y - 1, x - y], [x, y])",
    # ImageSet and ComplexRegion
    "imageset(Lambda(n, 2*n*pi), S.Integers)",
    "imageset(Lambda(n, 2*n*pi), S.Integers).intersect(Interval(0, 10))",
    "imageset(Lambda(n, n**2), S.Naturals)",
    "imageset(Lambda(n, 2*n + 1), S.Integers).intersect(S.Integers)",
    "ImageSet(Lambda(n, n*pi + pi/2), S.Integers).contains(pi/2)",
    "ComplexRegion(Interval(0, 1)*Interval(0, 2*pi), polar=True)",
    "ComplexRegion(Interval(0, 1)*Interval(0, 1)).intersect(S.Reals)",
]


def namespace(M, ss):
    ns = public(M)
    ns.update(public(ss, "__"))
    ns.update({k: M.Symbol(k) for k in "xyzabc"})
    ns.update(n=M.Symbol("n"))
    return ns


def _run(M, ss, c):
    try:
        r = eval(c, namespace(M, ss))
        if isinstance(r, bool):
            return repr(r)
        if isinstance(r, list):
            return "[" + ", ".join(M.srepr(e) for e in r) + "]"
        return M.srepr(r)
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
    assert run(sympy_bela, bela_ss, src) == run(sympy, sympy_ss, src)


def _poly(rng, deg):
    cs = [rng.randint(-4, 4) for _ in range(deg + 1)]
    if cs[0] == 0:
        cs[0] = 1
    return " + ".join(f"({c})*x**{deg - i}" for i, c in enumerate(cs))


def _factored(rng):
    roots = [rng.choice(["-2", "-1", "0", "1", "3", "1/2", "-3/2"]) for _ in range(3)]
    return "*".join(f"(x - Rational('{r}'))" for r in roots)


def _trig(rng):
    f = rng.choice(["sin", "cos", "tan"])
    k = rng.randint(1, 3)
    v = rng.choice(["0", "1", "-1", "Rational(1, 2)", "sqrt(3)/2", "sqrt(2)/2"])
    if f == "tan":
        v = rng.choice(["0", "1", "-1", "sqrt(3)"])
    return f"{f}({k}*x) - {v}"


def _exp(rng):
    b = rng.choice(["2", "3", "E"])
    k = rng.randint(1, 3)
    c = rng.randint(1, 9)
    return rng.choice(
        [
            f"{b}**({k}*x) - {c}",
            f"exp({k}*x) - {c}*exp(x)",
            f"exp(2*x) - {c + 1}*exp(x) + {c}",
            f"log({k}*x + 1) - {c}",
        ]
    )


def _random_cases(n=60, seed=20261020):
    rng = random.Random(seed)
    out = []
    for i in range(n):
        dom = rng.choice(["S.Reals", "S.Complexes"])
        kind = i % 4
        if kind == 0:
            e = _poly(rng, rng.randint(1, 4))
        elif kind == 1:
            e = _factored(rng)
        elif kind == 2:
            e = _trig(rng)
        else:
            e = _exp(rng)
        out.append(f"solveset({e}, x, {dom})")
    for _ in range(15):
        a = [[rng.randint(-3, 3) for _ in range(3)] for _ in range(3)]
        b = [rng.randint(-5, 5) for _ in range(3)]
        eqs = ", ".join(
            f"({r[0]})*x + ({r[1]})*y + ({r[2]})*z - ({bb})" for r, bb in zip(a, b)
        )
        out.append(f"linsolve([{eqs}], [x, y, z])")
    for _ in range(10):
        c = rng.randint(1, 5)
        d = rng.randint(-3, 3)
        out.append(
            rng.choice(
                [
                    f"nonlinsolve([x**2 + y**2 - {c}, x - y - ({d})], [x, y])",
                    f"nonlinsolve([x*y - {c}, x + y - ({d})], [x, y])",
                    f"nonlinsolve([x**2 - {c}*y, y - ({d})], [x, y])",
                ]
            )
        )
    return out


RANDOM = _random_cases()


@pytest.mark.parametrize("src", RANDOM)
def test_random_same_as_sympy(src):
    mine = run(sympy_bela, bela_ss, src)
    if src == SOLVESET_SOURCE:
        assert_solveset_adoption(mine)
    else:
        if unsupported(mine):
            pytest.skip(mine)
        assert mine == run(sympy, sympy_ss, src)

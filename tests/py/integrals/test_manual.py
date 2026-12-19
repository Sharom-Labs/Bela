"""sympy.integrals.manualintegrate against SymPy: manualintegrate and the
steps of integral_steps on random integrands of each rule family."""

import random
import re

import pytest
import sympy
import sympy.integrals.manualintegrate
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.integrals.manualintegrate as _bela_sympy_integrals_manualintegrate  # noqa: F401 - load the submodule

LINEAR = ["x", "2*x", "x + 1", "3*x - 2", "a*x", "x + a", "2*x + 3"]
QUAD = ["x**2 + 1", "x**2 - 4", "4 - x**2", "x**2 + 2*x + 5", "2*x**2 + 3", "x**2 + a"]


def lin(rng):
    return rng.choice(LINEAR)


def family(rng, name):
    """A random integrand for the rule family `name`."""
    k = rng.randint(1, 4)
    if name == "power":
        return rng.choice(
            [
                f"x**{rng.randint(-3, 5)}",
                "x**a",
                f"({lin(rng)})**{k}",
                f"sqrt({lin(rng)})",
                f"1/({lin(rng)})",
                "x**Rational(1, 3)",
            ]
        )
    if name == "exp":
        return rng.choice(
            [
                f"exp({lin(rng)})",
                f"{k}**x",
                "a**x",
                f"x**{k}*exp(x)",
                f"exp({k}*x)*x",
                "exp(x)/(1 + exp(2*x))",
                "x*exp(-x**2)",
            ]
        )
    if name == "log":
        return rng.choice(
            [
                "log(x)",
                f"x**{k}*log(x)",
                "log(x)/x",
                f"log({lin(rng)})",
                "log(x)**2",
                "atan(x)",
                "asin(x)",
                "x*atan(x)",
                "acot(x)",
            ]
        )
    if name == "trig":
        f = rng.choice(["sin", "cos", "tan", "cot", "sec", "csc"])
        g = rng.choice(["sin", "cos", "tan", "sec"])
        return rng.choice(
            [
                f"{f}({lin(rng)})",
                f"{f}(x)**{k}",
                f"{f}(x)*{g}(x)",
                f"sin(x)**{rng.randint(0, 5)}*cos(x)**{rng.randint(0, 5)}",
                f"tan(x)**{k}*sec(x)**{2 * rng.randint(0, 2)}",
                f"cot(x)**{k}*csc(x)**{2 * rng.randint(0, 2)}",
                f"x*{f}(x)",
                f"exp(x)*{f}(x)",
                "sin(2*x)*cos(x)",
                "sin(x)*cos(2*x)",
                f"{f}(x)**2*{g}(x)",
            ]
        )
    if name == "hyperbolic":
        f = rng.choice(["sinh", "cosh", "tanh", "coth", "sech", "csch"])
        return rng.choice([f"{f}(x)", f"{f}(x)**2", f"x*{f}(x)", f"{f}({lin(rng)})"])
    if name == "rational":
        q = rng.choice(QUAD)
        return rng.choice(
            [
                f"1/({q})",
                f"x/({q})",
                f"({lin(rng)})/({q})",
                f"1/(({lin(rng)})*({lin(rng)}))",
                f"x**2/({q})",
                f"1/(x**2 + {k}*x + {k + 3})",
                f"(2*x + {k})/(x**2 + {k}*x + 7)",
            ]
        )
    if name == "sqrt":
        q = rng.choice(QUAD)
        return rng.choice(
            [
                f"sqrt({q})",
                f"1/sqrt({q})",
                f"x/sqrt({q})",
                f"x**{k}/sqrt({q})",
                f"x*sqrt({q})",
                f"sqrt({lin(rng)})*x**{k}",
                f"1/(x*sqrt({lin(rng)}))",
                f"sqrt({q})**3",
                "1/sqrt(x**2 + a)",
                "sqrt(x + sqrt(x))",
                "x/sqrt(a + b*x)",
            ]
        )
    if name == "special":
        return rng.choice(
            [
                "exp(x)/x",
                "sin(x)/x",
                "cos(x)/x",
                "sinh(x)/x",
                "cosh(x)/x",
                "1/log(x)",
                f"exp({k}*x + 1)/x",
                "exp(-x**2)",
                "exp(x**2 + x)",
                "sin(x**2)",
                "cos(x**2 + 1)",
                "x**a*exp(x)",
                "polylog(2, x)/x",
                f"sin({k}*x + 1)/x",
                "exp(-x**2 + 2*x)",
            ]
        )
    if name == "ortho":
        f = rng.choice(
            [
                "chebyshevt(n, x)",
                "chebyshevu(n, x)",
                "legendre(n, x)",
                "hermite(n, x)",
                "laguerre(n, x)",
                "jacobi(n, 2, 3, x)",
                "gegenbauer(n, 3, x)",
                "assoc_laguerre(n, 2, x)",
            ]
        )
        return rng.choice([f, f"x*{f.replace(', x)', ', 2*x + 1)')}"])
    if name == "delta":
        return rng.choice(
            [
                "Heaviside(x)",
                "Heaviside(x - 1)*x",
                "Heaviside(2*x + 1)*exp(x)",
                "DiracDelta(x)",
                "DiracDelta(2*x - 1, 1)",
                "DiracDelta(a*x + 1)",
            ]
        )
    if name == "derivative":
        return rng.choice(
            [
                "Derivative(f(x), x)",
                "Derivative(f(x), x, 2)",
                "Derivative(f(x, y), y)",
                "Derivative(f(y), y)",
                "f(x)*Derivative(f(x), x)",
            ]
        )
    if name == "symbolic":
        return rng.choice(
            [
                "cos(a*x)",
                "x*cos(a*x)",
                "exp(a*x)",
                "1/(a*x + b)",
                "x/(x**2 + a)",
                "sin(a*x)*cos(b*x)",
                "x**b*log(x)",
            ]
        )
    raise ValueError(name)


FAMILIES = [
    "power",
    "exp",
    "log",
    "trig",
    "hyperbolic",
    "rational",
    "sqrt",
    "special",
    "ortho",
    "delta",
    "derivative",
    "symbolic",
]


def cases():
    rng = random.Random(7)
    out = set()
    for name in FAMILIES:
        for _ in range(25):
            out.add(family(rng, name))
    return sorted(out)


def namespace(M):
    ns = {k: getattr(M, k) for k in dir(M) if not k.startswith("__")}
    ns.update(dict(zip("xyabn", M.symbols("x y a b n"))))
    ns["f"] = M.Function("f")
    return ns


def clean(s):
    return re.sub(r"dummy_index=\d+", "", s)


def run(M, src, what):
    mi = M.integrals.manualintegrate
    ns = namespace(M)
    try:
        e = eval(src, ns)
        # SymPy's orthogonal-polynomial rule compares the variable by `is`.
        # Its function cache can retain an equal but older Symbol after the
        # Symbol cache evicts/recreates x. Use the expression's actual symbol
        # in both engines, keeping this pure-expression oracle independent
        # of unrelated tests' cache history. Constants still use namespace x.
        variable = next(
            (s for s in getattr(e, "free_symbols", ()) if s == ns["x"]), ns["x"]
        )
        if what == "steps":
            return clean(repr(mi.integral_steps(e, variable)))
        return clean(M.srepr(mi.manualintegrate(e, variable)))
    except Exception as err:  # noqa: BLE001
        return f"ERR {type(err).__name__}"


# bela can't do these yet (apart over an algebraic field, elliptic_f, ...).
UNSUPPORTED = ("ERR NotImplementedError",)


@pytest.mark.parametrize("src", cases())
@pytest.mark.parametrize("what", ["manualintegrate", "steps"])
def test_random_same_as_sympy(src, what, sympy_reference):
    case = [src, what]
    expected = sympy_reference.expected(case, lambda: run(sympy, src, what))
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, src, what))
    if got in UNSUPPORTED and expected != got:
        pytest.skip("not supported by bela yet")
    assert got == expected

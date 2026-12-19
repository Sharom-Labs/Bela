"""Puiseux rings and the ring series of Puiseux polynomials against
SymPy's."""

import importlib
import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat
from sympy_bela.sympy.polys.puiseux import puiseux_ring

CASES = [
    "R",
    "x**QQ(1,2) + 3*y**-2",
    "(x**2 + 1)/x",
    "(x**QQ(1,6))**QQ(1,2) * x**QQ(1,3)",
    "1/x**QQ(1,2) + 1/x**QQ(1,3)",
    "(2*x)**-1",
    "x**QQ(1,2) - QQ(1,2)*y",
    "(x**QQ(1,2) + y**QQ(1,2)).diff(x)",
    "((x*y)**QQ(1,2)).diff(y)",
    "(x**QQ(1,2) + y**QQ(2,3) + 1/x).monoms()",
    "sorted((x**QQ(1,2) + y**QQ(2,3)).to_dict().items())",
    "(x**QQ(2,3) + 2*y).as_expr()",
    "(x**QQ(2,3) + 2*y).poly, (x**QQ(2,3) + 2*y).ns, (1/x + y).monom",
    "R.zero_monom, R.ngens, R.symbols, R.gens",
    "R({(QQ(1,2), 1): 3}) == 3*x**QQ(1,2)*y",
    "(x + 1)/(x + 2)",
    "x + R2.gens[0]",
    "x**QQ(1,2) / 0",
    "rs_nth_root(8*x + x**2*y + x**3, 3, x, 4)",
    "rs_series_inversion(x**QQ(2,5) + x**QQ(2,3) + x, x, 1)",
    "rs_exp(x + x**QQ(1,5)*y, x, 1)",
    "rs_cot(x**6 + x**7, x, 8)",
    "rs_cot(x + x**2*y, x, 5)",
    "rs_sin(x**QQ(2,5) + x**QQ(2,3) + x, x, 2)",
    "rs_cos_sin(x**QQ(1,3) + y, x, 2)",
    "rs_log(1 + x**QQ(1,2), x, 2)",
    "rs_atan(x + x**QQ(1,5)*y, x, 2)",
    "rs_tanh(x**QQ(1,2), x, 3)",
    "rs_asinh(x**QQ(1,3)*y, x, 2)",
    "rs_LambertW(x**QQ(1,2), x, 2)",
    "rs_is_puiseux(x + x**QQ(1,5)*y, x), rs_is_puiseux(x + x**QQ(1,5)*y, y)",
    "rs_is_puiseux(1/x, x)",
    "rs_exp(1/x, x, 3)",
    "rs_pow(1 + x**QQ(1,2), 3, x, 2)",
    "rs_pow(1 + x, Rational(2, 3), x, 3)",
    "rs_mul(x**QQ(1,2) + 1, x**QQ(1,3) + y, x, 2)",
    "rs_trunc(x**QQ(1,2) + x**2 + y, x, 2)",
    "rs_integrate(x**QQ(1,2) + y, x)",
    "rs_cot(1/x, x, 3)",
]


def run(name, src):
    M = import_compat(name)
    pu = importlib.import_module(name + ".polys.puiseux")
    rs = importlib.import_module(name + ".polys.ring_series")
    R, x, y = pu.puiseux_ring("x, y", M.QQ)
    R2 = pu.puiseux_ring("z", M.QQ)[0]
    ns = {k: getattr(rs, k) for k in dir(rs) if k.startswith("rs_")}
    ns.update(R=R, R2=R2, x=x, y=y, QQ=M.QQ, Rational=M.Rational)
    try:
        return repr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return ("error", type(e).__name__, str(e))


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    if src == "rs_nth_root(8*x + x**2*y + x**3, 3, x, 4)":
        # #30699: retain the exact 1.14 baseline and pin master's two
        # additional coefficients at output order 10/3 (still below 4).
        legacy = "-x**QQ(7,3)*y**2/288 + x**QQ(7,3)/12 + x**QQ(4,3)*y/12 + 2*x**QQ(1,3)"
        adopted = "5*x**QQ(10,3)*y**3/20736 - x**QQ(10,3)*y/144 + " + legacy
        assert run("sympy", src) == run("sympy", legacy)
        assert run("sympy_bela", src) == run("sympy", adopted)
        return
    assert run("sympy_bela", src) == run("sympy", src)


@pytest.mark.parametrize(
    "name,home", (("puiseux_ring", "puiseux"), ("rs_series", "ring_series"))
)
def test_signature(name, home):
    def signature(lib):
        module = importlib.import_module(f"{lib.__name__}.polys.{home}")
        sig = inspect.signature(getattr(module, name))
        return sig.replace(
            parameters=[
                p.replace(annotation=inspect.Parameter.empty)
                for p in sig.parameters.values()
            ],
            return_annotation=inspect.Signature.empty,
        )

    assert signature(sympy_bela) == signature(sympy)


def test_ring_parent_identity():
    puiseux = importlib.import_module("sympy_bela.sympy.polys.puiseux")
    args = ("x,y", sympy_bela.QQ)
    result = puiseux.puiseux_ring(*args)
    assert isinstance(result, tuple) and len(result) == 3
    ring, x, y = result
    assert isinstance(ring, puiseux.PuiseuxRing)
    assert isinstance(x, puiseux.PuiseuxPoly) and x.ring is ring and y.ring is ring
    assert (x + y).ring is ring
    assert str((x + y).as_expr()) == "x + y"
    second = puiseux.puiseux_ring(*args)[0]
    assert ring == second


def test_puiseux_poly_issue_29363():
    # #29370: SymPy 1.14 crashes here; explicit values.
    r, e, b = puiseux_ring("e b", sympy_bela.QQ)
    dz = -1 - b * e
    neg = b / e * dz
    assert dz + neg == -1 - b / e - b * e - b**2
    assert neg - neg == r.zero


@pytest.mark.parametrize("modulus", [0, 7])
def test_ternary_pow_rejects_an_explicit_modulus(modulus):
    _, x = puiseux_ring("x", sympy_bela.QQ)
    # Pinned SymPy 1.14.0: a modulus is not supported for ring elements.
    with pytest.raises(TypeError):
        pow(x, 2, modulus)
    assert pow(x, 2) == pow(x, 2, None) == x * x

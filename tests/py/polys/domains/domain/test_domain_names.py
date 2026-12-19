"""Domain names (``domain='QQ[x]'``, ``'GF(7)'``, ``'RR_80'``, ...) parse
as SymPy's (the parsing runs in Rust)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

NAMES = [
    "ZZ",
    "Z",
    "QQ",
    "Q",
    "ZZ_I",
    "QQ_I",
    "RR",
    "R",
    "CC",
    "C",
    "EX",
    "GF(7)",
    "FF(5)",
    "RR_80",
    "C_100",
    "ZZ[x]",
    "Z[x, y]",
    "QQ[x,y]",
    "QQ_I[y]",
    "ZZ(x)",
    "Q(x,y)",
    "QQ<sqrt(2)>",
    "GF(x)",
    "ZZ[",
    "RR_",
    "QQ[]",
    "XX[x]",
]


def outcome(f):
    try:
        return ("ok", str(f()))
    except Exception as e:  # noqa: BLE001 (the exception is compared)
        return (type(e).__name__, str(e))


@pytest.mark.parametrize("name", NAMES)
def test_poly_domain_names(name):
    x = sympy_bela.Symbol("x")
    sx = sympy.Symbol("x")
    got = outcome(lambda: sympy_bela.Poly(x**2 + 1, x, domain=name).domain)
    want = outcome(lambda: sympy.Poly(sx**2 + 1, sx, domain=name).domain)
    assert got[0] == want[0], (got, want)
    if got[0] == "ok":
        assert got == want


@pytest.mark.parametrize("name", ["QQ", "Q", "QQ(y)", "ZZ(y, z)", "ZZ", "GF(7)", "QQ["])
def test_minimal_polynomial_domains(name):
    x = sympy_bela.Symbol("x")
    sx = sympy.Symbol("x")
    got = outcome(lambda: sympy_bela.minimal_polynomial(sympy_bela.sqrt(2), x, domain=name))
    want = outcome(lambda: sympy.minimal_polynomial(sympy.sqrt(2), sx, domain=name))
    assert got[0] == want[0], (got, want)
    if got[0] == "ok":
        assert got == want


@pytest.mark.parametrize("symbols", ["xy", ("x", "y"), ["x", "y"]])
def test_domain_subscription(symbols):
    assert str(sympy_bela.QQ[symbols]) == str(sympy.QQ[symbols])

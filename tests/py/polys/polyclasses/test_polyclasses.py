"""``DMP``, ``DMF`` and ``ANP`` (``polyclasses``) against SymPy, on random
polynomials."""

import importlib
import random
from fractions import Fraction

import pytest
import sympy.polys.densebasic as s_db
import sympy.polys.polyclasses as s_pc
import sympy_bela.sympy.polys.polyclasses as r_pc
from compat_imports import import_compat
from sympy import QQ as S_QQ
from sympy import ZZ as S_ZZ
from sympy_bela.sympy.polys import QQ as R_QQ
from sympy_bela.sympy.polys import ZZ as R_ZZ


def plain(x):
    """A result as nested lists of ints and Fractions."""
    if hasattr(x, "to_list"):
        return ("poly", x.lev if hasattr(x, "lev") else 0, plain(x.to_list()))
    if hasattr(x, "num") and hasattr(x, "den"):
        return ("frac", x.lev, plain(x.num), plain(x.den))
    if isinstance(x, (list, tuple)):
        return [plain(i) for i in x]
    if not isinstance(x, int) and hasattr(x, "numerator"):
        return Fraction(int(x.numerator), int(x.denominator))
    return x


def rand(rng, u, n):
    if u == 0:
        return [rng.randint(-5, 5) for _ in range(rng.randint(0, n) + 1)]
    return [rand(rng, u - 1, n) for _ in range(rng.randint(0, n) + 1)]


def attr(f, name):
    """``f.name()`` for a method, ``f.name`` for a property."""
    a = getattr(f, name)
    return a() if callable(a) else a


def call(f, name, g):
    """``f.name(g)``."""
    return getattr(f, name)(g)


def run(f, *args):
    try:
        return ("ok", plain(f(*args)))
    except Exception as e:  # noqa: BLE001
        return ("err", type(e).__name__)


UNARY = [
    "neg",
    "abs",
    "sqr",
    "degree",
    "degree_list",
    "total_degree",
    "LC",
    "TC",
    "max_norm",
    "l1_norm",
    "content",
    "primitive",
    "sqf_part",
    "sqf_list",
    "factor_list",
    "is_zero",
    "is_one",
    "is_ground",
    "is_monic",
    "is_primitive",
    "is_sqf",
    "exclude",
]
BINARY = [
    "add",
    "sub",
    "mul",
    "div",
    "pdiv",
    "prem",
    "gcd",
    "lcm",
    "cofactors",
    "resultant",
    "compose",
    "subresultants",
]


@pytest.mark.parametrize("seed", range(5))
@pytest.mark.parametrize("u", [0, 1])
@pytest.mark.parametrize("field", [False, True])
def test_dmp_random(seed, u, field):
    rng = random.Random(100 * u + seed)
    sk, rk = (S_QQ, R_QQ) if field else (S_ZZ, R_ZZ)
    a, b = (s_db.dmp_strip(rand(rng, u, 3), u) for _ in range(2))
    sf, sg = s_pc.DMP(sk.map(a), sk, u), s_pc.DMP(sk.map(b), sk, u)
    rf, rg = r_pc.DMP(rk.map(a), rk, u), r_pc.DMP(rk.map(b), rk, u)
    for name in UNARY:
        assert run(attr, rf, name) == run(attr, sf, name), name
    for name in BINARY:
        if name == "resultant" and len(a) < len(b) and len(a) % 2 == len(b) % 2 == 0:
            # The descending-degree SymPy PRS is valid; the ordered
            # Sylvester determinant requires negation for two odd degrees.
            expected = run(lambda: -sg.resultant(sf))
        else:
            expected = run(call, sf, name, sg)
        assert run(call, rf, name, rg) == expected, name
    assert (rf == rg) == (sf == sg)
    assert run(lambda: rf.eval(2)) == run(lambda: sf.eval(2))
    assert run(lambda: rf.diff(1, u)) == run(lambda: sf.diff(1, u))


@pytest.mark.parametrize("seed", range(5))
def test_dmf_random(seed):
    rng = random.Random(seed)
    n1, d1, n2, d2 = (rand(rng, 1, 2) for _ in range(4))

    def make(pc, n, d):
        try:
            return pc.DMF((n, d), S_ZZ if pc is s_pc else R_ZZ)
        except ZeroDivisionError:
            return None

    sf, rf = make(s_pc, n1, d1), make(r_pc, n1, d1)
    sg, rg = make(s_pc, n2, d2), make(r_pc, n2, d2)
    assert (sf is None) == (rf is None) and (sg is None) == (rg is None)
    if sf is None or sg is None:
        return
    assert plain(rf) == plain(sf)
    for name in ("add", "sub", "mul"):
        assert run(call, rf, name, rg) == run(call, sf, name, sg), name
    assert run(lambda: rf**2) == run(lambda: sf**2)


@pytest.mark.parametrize("seed", range(5))
def test_anp_random(seed):
    rng = random.Random(seed)
    mod = [1, 0, 0, -2]
    a = [rng.randint(-5, 5) for _ in range(3)]
    b = [rng.randint(-5, 5) for _ in range(3)]
    sa, sb = (s_pc.ANP(S_QQ.map(x), S_QQ.map(mod), S_QQ) for x in (a, b))
    ra, rb = (r_pc.ANP(R_QQ.map(x), R_QQ.map(mod), R_QQ) for x in (a, b))
    for name in ("add", "sub", "mul", "quo"):
        r = run(call, ra, name, rb)
        assert r == run(call, sa, name, sb), name
    assert run(lambda: plain((ra**-1).to_list())) == run(
        lambda: plain((sa**-1).to_list())
    )


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("nested", [False, True])
def test_dmp_inferred_constructor_accepts_list_subclass(lib, nested):
    top = import_compat(lib)
    module = importlib.import_module(f"{lib}.polys.polyclasses")

    class Coefficients(list):
        pass

    data = [1, 2]
    if nested:
        data = [Coefficients([1, 2]), Coefficients([3])]
    result = module.DMP(Coefficients(data), top.ZZ)
    assert result.to_list() == data
    assert result.lev == int(nested)

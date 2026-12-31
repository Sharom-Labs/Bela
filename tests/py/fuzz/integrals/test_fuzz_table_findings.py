"""Integral findings of the table fuzzer (docs/notes/fuzz-table-2026-11-17.md)
and the backlog replay (docs/notes/fuzz-backlog-2026-11-17.md)."""

import pytest
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("mod", [sympy_bela])
def test_polynomial_reduce_noncommutative_generator(mod):
    # Was a Rust panic (`poly_int` assumed every generator was valid);
    # SymPy raises GeneratorsError for the non-commutative generator.
    from importlib import import_module

    risch = import_module(mod.__name__ + ".integrals.risch")
    polys = import_module(mod.__name__ + ".polys.polyerrors")
    x = mod.Symbol("x")
    a = mod.Symbol("A", commutative=False)
    with pytest.raises(polys.GeneratorsError):
        de = risch.DifferentialExtension(mod.factorial(x), a)
        risch.polynomial_reduce(mod.Poly(0, mod.Symbol("t0")), de)


def test_backlog_float_power_rootsum_does_not_abort():
    # Backlog 1794736571:32 aborted the process: risch hands ratint a
    # coefficient `m**0.2026...`, ratint_ratpart's solve rationalizes it to
    # `m**(2533033870181/12500000000000)`, and injecting that domain
    # generator into a dense poly (preprocess_roots, factor_list in
    # RootSum) asked for 1.6e14 bytes. SymPy exhausts memory or hangs on
    # the same ratint; bela leaves such coefficients in place.
    from sympy_bela.sympy.integrals.rationaltools import ratint

    x = sympy_bela.Symbol("x")
    m = sympy_bela.Symbol("m", integer=True, nonnegative=True)
    n = sympy_bela.Symbol("n", negative=True)
    r = sympy_bela.Symbol("r", real=True)
    F = sympy_bela.Float("0.20264270961448")
    assert str(ratint(sympy_bela.EulerGamma * m**F / x, x)) == (
        "0.577215664901533*m**(2533033870181/12500000000000)*log(x)"
    )
    g = (
        (m ** sympy_bela.Integer(-2)) ** (sympy_bela.Float("3.14159") ** sympy_bela.Integer(-2))
        * (sympy_bela.EulerGamma / x + sympy_bela.I)
        / (2 * n)
    )
    f = sympy_bela.sin(10 * x * r**100) + g
    res = sympy_bela.integrate(f, x)
    assert not res.has(sympy_bela.Integral)
    d = sympy_bela.diff(res, x) - f
    for vals in [
        {x: sympy_bela.Rational(3, 7) + sympy_bela.I / 5, m: 2, n: -3, r: sympy_bela.Rational(9, 10)},
        {x: -sympy_bela.Rational(5, 3), m: 5, n: -sympy_bela.Rational(1, 2), r: -1},
    ]:
        assert abs(complex(d.evalf(30, subs=vals))) < 1e-12


def test_backlog_noncommutative_power_skips_meijerg():
    # Backlog 1794742700:143: with the adopted #28893 policy heurisch cannot
    # differentiate (x*A)**n, and the Meijer-G rewrite then split it into
    # x**n*A**n, not an identity for noncommutative A and complex x. The
    # next method (manualintegrate) answers instead.
    x = sympy_bela.Symbol("x")
    a = sympy_bela.Symbol("A", commutative=False)
    n = sympy_bela.Symbol("n", negative=True)
    res = sympy_bela.integrate((x * a) ** n, x)
    assert not res.has(sympy_bela.meijerg)
    assert res == sympy_bela.Piecewise(
        ((x * a) ** (n + 1) / (n + 1), sympy_bela.Ne(n, -1)), (sympy_bela.log(x * a), True)
    ) * a ** (-1)


@pytest.mark.parametrize("mod", [sympy_bela])
def test_rde_orders_and_spde_degree_are_python_ints(mod):
    # The table fuzzer found `order_at`/`order_at_oo` returning `Integer`
    # and `spde` returning `Integer(0)` where SymPy returns Python ints
    # (so `/ 2` gave `2` instead of `2.0`).
    from importlib import import_module

    rde = import_module(mod.__name__ + ".integrals.rde")
    risch = import_module(mod.__name__ + ".integrals.risch")
    x, t, n = mod.symbols("x t n")
    P = mod.Poly
    got = [
        rde.order_at(P(t**4, t), P(t, t), t),
        rde.order_at_oo(P(t**2, t), P(t**5, t), t),
        rde.order_at(P(0, t), P(t, t), t),
    ]
    assert [type(v) for v in got[:2]] == [int, int]
    assert got == [4, 3, mod.oo]
    DE = risch.DifferentialExtension(extension={"D": [P(1, x)]})
    a, b = P(x**2 + x + 1, x), P(-2 * x - 1, x)
    c = P(x**5 / 2 + 3 * x**4 / 4 + x**3 - x**2 + 1, x)
    # `n` reduced by integer degrees: an int exactly when `n` is one.
    assert type(rde.spde(a, b, c, 4, DE)[2]) is int
    assert type(rde.spde(a, b, c, mod.Integer(4), DE)[2]) is not int
    assert rde.spde(a, b, c, n, DE)[2] == n - 2
    # The literal 0 when c vanishes.
    m = rde.spde(
        P(x**2 - x, x),
        P(1, x),
        P(9 * x**4 - 10 * x**3 + 2 * x**2, x),
        mod.Integer(4),
        DE,
    )[2]
    assert type(m) is int and m == 0


@pytest.mark.parametrize("mod", [sympy_bela])
def test_poly_inject_of_huge_domain_degree_raises_memory_error(mod):
    # A dense result of domain degree 2**40 cannot be allocated: MemoryError
    # (SymPy builds the list until memory runs out), not an abort.
    x, y = mod.symbols("x y")
    with pytest.raises(MemoryError):
        mod.Poly(x * y ** (2**40) + 1, x, domain=mod.ZZ[y]).inject()
    assert str(mod.Poly(x * y**5 + 1, x, domain=mod.ZZ[y]).inject()) == (
        "Poly(x*y**5 + 1, x, y, domain='ZZ')"
    )


def test_backlog_exponential_of_a_symbolic_power():
    # Backlog 1794859119:206 took over 60 s: at complex probes of `c`,
    # evalf leaves `(x/2)**((-7)**c)`'s derivative as a large expression,
    # and splitting that into real and imaginary parts symbolically took
    # minutes per probe. Such a probe is now inconclusive (a few seconds
    # in all). SymPy's lowergamma result is wrong for many c even at real
    # x > 0 (c = 1/3, x = 5/2: relative error 1; docs/known-differences-index.md,
    # bug 8). The answer with uppergamma is right there too.
    x = sympy_bela.Symbol("x")
    c = sympy_bela.Symbol("c", complex=True, finite=True)
    f = sympy_bela.exp((x / 2) ** ((-7) ** c))
    residual = sympy_bela.integrate(f, x).diff(x) - f
    for point in ("5/2", "-3/5", "7/10 + 2*I/5"):
        for power in ("1/3", "2", "-1", "3/10 + I/7"):
            assert abs(residual.subs({x: point, c: power}).evalf(20)) < 1e-15


@pytest.mark.parametrize("mod", [sympy_bela])
def test_residue_reduce_falsy_symbol_is_a_dummy(mod):
    # SymPy writes `z = z or Dummy('z')`: z=0 names no variable.
    from importlib import import_module

    risch = import_module(mod.__name__ + ".integrals.risch")
    x, t = mod.symbols("x t")
    de = risch.DifferentialExtension(extension={"D": [mod.Poly(1, x), mod.Poly(t, t)]})
    h, b = risch.residue_reduce(
        mod.Poly(t, t), mod.Poly(t + 1, t), de, z=0, invert=False
    )
    assert b is True
    assert len(h) == 1
    assert str(h[0][1]) == "Poly(t + 1, t, domain='QQ')"
    assert h[0][0].gen.name == "z"


def test_ratint_rejects_a_noncommuting_constant_but_integral_can_use_it():
    from sympy_bela.sympy.integrals.rationaltools import ratint
    from sympy_bela.sympy.polys.polyerrors import PolynomialError

    a = sympy_bela.Symbol("A", commutative=False)
    t = sympy_bela.Symbol("t")
    with pytest.raises(
        PolynomialError, match="non-commutative expressions are not supported"
    ):
        ratint(a, t)
    primitive = sympy_bela.Integral(a, t).doit()
    assert not primitive.has(sympy_bela.Integral)
    assert primitive.diff(t) == a

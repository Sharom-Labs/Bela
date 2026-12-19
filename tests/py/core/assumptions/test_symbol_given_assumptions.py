"""A symbol's assumptions as given (``_assumptions_orig``, which ``srepr``
prints) belong to each SymPy object: symbols that differ only in them are
equal, with the same hash, but are different objects, and so are the
expressions built from them.

Each case uses its own symbol names, so that SymPy's construction cache
(``@cacheit``) never returns an object built in another case."""

import pickle
import zlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

LIBS = [sympy, sympy_bela]


def pair(L, name):
    """Equal symbols with different given assumptions."""
    return (
        L.Symbol(name, complex=True, finite=True),
        L.Symbol(name, complex=True),
    )


def both(run):
    out = run(sympy_bela)
    assert out == run(sympy)
    return out


def test_given_assumptions_are_per_object():
    def run(L):
        first, c = pair(L, "c_given")
        return L.srepr(first), L.srepr(c), L.srepr(L.gamma(c + 1))

    both(run)


def test_identity_equality_and_hash():
    def run(L):
        a, b = pair(L, "c_ident")
        return (
            a == b,
            a != b,
            hash(a) == hash(b),
            a is b,
            L.Symbol("c_ident", complex=True) is b,
            L.Symbol("c_ident", complex=True, finite=True) is a,
            L.sympify(b) is b,
            a.assumptions0 == b.assumptions0,
            dict(a._assumptions_orig),
            dict(b._assumptions_orig),
        )

    assert both(run)[:4] == (True, False, True, False)


def test_compounds_keep_their_symbols():
    def run(L):
        a, b = pair(L, "c_comp")
        x = L.Symbol("x_comp")
        # Built so that SymPy's cache can't return one for the other.
        ea, eb = L.Tuple(1 + a), L.Tuple(b + 1)
        return (
            L.srepr(ea),
            L.srepr(eb),
            ea == eb,
            hash(ea) == hash(eb),
            ea is eb,
            L.srepr(L.Tuple(b, a)),
            L.srepr(L.sin(b) * x),
            L.srepr(L.Derivative(b, a)),
        )

    both(run)


@pytest.mark.parametrize(
    "expr",
    [
        "a + b",
        "b + a",
        "a*b",
        "b*a",
        "Add(b, a, x)",
        "Mul(b, a, x)",
        "b + x + a",
        "(b + 1) + (a + 1)",
        "x*b + x*a",
        "sin(b) + sin(a)",
        "b**x*a**x",
        "(x + b)*(x + a)",
        "a - b",
        "a/b",
        "Max(a, b)",
        "FiniteSet(b, a)",
        "FiniteSet(a, b)",
        "(x + a).subs(x, b)",
        "(x + b).subs(x, a)",
        "(x + b).xreplace({a: x})",
        "diff(b**2, a)",
        "Lambda(b, a + 1)",
    ],
)
def test_combining_equal_terms_keeps_the_first(expr):
    def run(L):
        a, b = pair(L, "c_" + str(zlib.crc32(expr.encode())))
        x = L.Symbol("x_" + str(zlib.crc32(expr.encode())))
        ns = {n: getattr(L, n) for n in ("Add", "Mul", "sin", "Max", "FiniteSet")}
        ns.update(Lambda=L.Lambda, diff=L.diff, a=a, b=b, x=x)
        return L.srepr(eval(expr, ns))

    both(run)


def test_pickling_round_trips():
    def run(L):
        a, b = pair(L, "c_pickle")
        e = L.gamma(b + 1)
        rb, ra, re = (pickle.loads(pickle.dumps(v)) for v in (b, a, e))
        return (
            L.srepr(rb),
            L.srepr(ra),
            L.srepr(re),
            rb is b,
            ra is a,
            re == e,
            re == L.gamma(a + 1),
        )

    both(run)


def test_dummies():
    def run(L):
        d1 = L.Dummy("d", dummy_index=5, complex=True)
        d2 = L.Dummy("d", dummy_index=5, complex=True, finite=True)
        return (
            d1 == d2,
            hash(d1) == hash(d2),
            d1 is d2,
            L.srepr(d1),
            L.srepr(d2),
            L.srepr(d1 + d2),
            L.srepr(
                L.Dummy("e", dummy_index=6, complex=True, finite=True)
                + L.Dummy("e", dummy_index=6, complex=True)
            ),
            L.Dummy("d") == L.Dummy("d"),
        )

    both(run)


def test_dicts_and_sets_with_mixed_variants():
    def run(L):
        a, b = pair(L, "c_dict")
        x = L.Symbol("x_dict")
        d = {b: 1, a: 2}
        (k,) = d
        s = {b + x, a + x}
        (m,) = s
        return (
            len(d),
            L.srepr(k),
            d[a],
            d[b],
            a in {b},
            L.srepr(m),
            {b * x: 1}.get(a * x),
            L.srepr(L.Tuple(b, x).xreplace({a: x})),
        )

    both(run)


@pytest.mark.parametrize(
    "expr",
    [
        "Tuple(a, b, x).subs(x, 1)",
        "Tuple(a, b, x).xreplace({x: 1})",
        "Tuple(a, b, x).subs(a, 2)",
        "Tuple(a + x, b + x).subs(x, 1)",
        "factor_terms(Tuple(a, b, 2*x + 2))",
        "nsimplify(Tuple(a, b, 0.5))",
        "Derivative(b, a).doit()",
        "Lambda(b, a + 1)(2)",
    ],
)
def test_rebuilding_keeps_unchanged_variants(expr):
    def run(L):
        a, b = pair(L, "c_" + str(zlib.crc32(expr.encode())))
        x = L.Symbol("x_" + str(zlib.crc32(expr.encode())))
        ns = {n: getattr(L, n) for n in ("Tuple", "Derivative", "Lambda")}
        ns.update(factor_terms=L.factor_terms, nsimplify=L.nsimplify, a=a, b=b, x=x)
        return L.srepr(eval(expr, ns))

    both(run)


def test_conversion_to_sympy_keeps_objects():
    a, b = pair(sympy_bela, "c_convert")
    x = sympy_bela.Symbol("x_convert")
    e = sympy_bela.Tuple(a, b, sympy_bela.sin(b + x))
    sa, sb = pair(sympy, "c_convert")
    sx = sympy.Symbol("x_convert")
    assert sympy.srepr(e._sympy_()) == sympy.srepr(
        sympy.Tuple(sa, sb, sympy.sin(sb + sx))
    )
    assert sympy_bela.srepr(sympy_bela.sympify(sympy.Tuple(sa, sb))) == sympy_bela.srepr(
        sympy_bela.Tuple(a, b)
    )

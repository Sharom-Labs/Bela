"""The plumbing modules of ``sympy_bela.utilities`` (``misc``, ``decorator``,
``timeutils``, ``memoization``, ``source``, ``magic``, ``mathml``)
against SymPy's."""

import pytest
import sympy
import sympy.utilities.decorator as spd
import sympy.utilities.memoization as spm
import sympy.utilities.misc as sp
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.utilities.decorator as rsd
import sympy_bela.sympy.utilities.memoization as rsm
import sympy_bela.sympy.utilities.misc as rs

STRINGS = [
    "abc",
    "a" * 130,
    "a\\b" * 40,
    "it's",
    'say "x"',
    "x\ny",
    "x \ny",
    "a'''b\nc",
    "a\\\nb\n",
    "a'''\n\"\"\"b",
    "line\nend\n",
]


@pytest.mark.parametrize("s", STRINGS)
@pytest.mark.parametrize("c", [64, 10])
@pytest.mark.parametrize("short", [False, True])
def test_strlines(s, c, short):
    assert rs.strlines(s, c, short) == sp.strlines(s, c, short)


@pytest.mark.parametrize("s", STRINGS)
def test_rawlines(s):
    assert rs.rawlines(s) == sp.rawlines(s)


def test_ordinal_func_name_constants():
    for n in [0, 1, 2, 3, 4, 11, 12, 13, 21, 22, 101, 111, 112, -1, -12]:
        assert rs.ordinal(n) == sp.ordinal(n)
    x, X = sympy_bela.Symbol("x"), sympy.Symbol("x")
    for a, b in [
        (sympy_bela.Eq(x, 1), sympy.Eq(X, 1)),
        (x < 1, X < 1),
        (sympy_bela.sin(x), sympy.sin(X)),
    ]:
        assert rs.func_name(a) == sp.func_name(b)
        assert rs.func_name(a, True) == sp.func_name(b, True)
    assert rs.func_name(3) == sp.func_name(3)
    assert rs.ARCH == sp.ARCH and rs.HASH_RANDOMIZATION == sp.HASH_RANDOMIZATION
    assert issubclass(rs.Undecidable, ValueError)


def test_threaded():
    x = sympy_bela.Symbol("x")

    @rsd.threaded
    def double(e):
        return 2 * e

    @rsd.xthreaded
    def wrap(e):
        return [e]

    assert double(x + 1) == 2 * x + 2
    assert double(sympy_bela.Eq(x, 1)) == sympy_bela.Eq(2 * x, 2)
    assert double([x, 1]) == [2 * x, 2]
    assert double(sympy_bela.Matrix([[x]])) == sympy_bela.Matrix([[2 * x]])
    assert wrap(x + 1) == [x + 1]


def test_memoize_property_and_public():
    class A:
        @rsd.memoize_property
        def p(self):
            return 5

    a = A()
    assert a.p == 5 and a.p == 5 and a._p == 5
    ns = {}
    exec("def f(): pass", ns)  # noqa: S102 - a function with its own globals
    rsd.public(ns["f"])
    assert ns["__all__"] == ["f"]
    with pytest.raises(TypeError):
        rsd.public(3)


def test_deprecated_functions_and_classes():
    from sympy_bela.sympy.utilities.exceptions import SymPyDeprecationWarning

    dec = rsd.deprecated(
        "old", deprecated_since_version="1.0", active_deprecations_target="t"
    )

    @dec
    def f(a):
        return a + 1

    @dec
    class C:
        def __init__(self, v):
            self.v = v

    with pytest.warns(SymPyDeprecationWarning):
        assert f(1) == 2
    with pytest.warns(SymPyDeprecationWarning):
        assert C(3).v == 3
    assert C.__name__ == "C" and f._sympy_deprecated_func(1) == 2


def test_doctest_depends_on():
    @rsd.doctest_depends_on(modules=("no_such_module_xyz",))
    def f():
        pass

    @rsd.doctest_depends_on(modules=("math",))
    def g():
        pass

    assert f._doctest_depends_on == {"modules": ("no_such_module_xyz",)}
    assert f.__doctest_skip__() is True and g.__doctest_skip__() is False
    assert spd.doctest_depends_on(modules=("math",))(lambda: 0)._doctest_depends_on == (
        g._doctest_depends_on
    )


def test_conserve_mpmath_dps():
    import mpmath

    @rsd.conserve_mpmath_dps
    def f():
        mpmath.mp.dps = 50

    before = mpmath.mp.dps
    f()
    assert mpmath.mp.dps == before


def test_memoization():
    def fib(n, prev):
        return prev[-1] + prev[-2]

    a = rsm.recurrence_memo([0, 1])(fib)
    b = spm.recurrence_memo([0, 1])(fib)
    assert [a(i) for i in range(15)] == [b(i) for i in range(15)]
    assert a.cache_length() == b.cache_length() and a.fetch_item(5) == b.fetch_item(5)

    def f(i, j, prev):
        return prev[i - 1][j - 1] + (prev[i - 1][j] if j < i else 0)

    c = rsm.assoc_recurrence_memo(lambda i: 1)(f)
    d = spm.assoc_recurrence_memo(lambda i: 1)(f)
    assert [c(6, k) for k in range(7)] == [d(6, k) for k in range(7)]


def test_source_timeutils_magic_mathml():
    import sympy.utilities.mathml as smm
    import sympy.utilities.source as sss
    import sympy_bela.sympy.utilities.mathml as rmm
    import sympy_bela.sympy.utilities.source as rss
    import sympy_bela.sympy.utilities.timeutils as rst

    assert rss.get_mod_func("a.b.c") == sss.get_mod_func("a.b.c")
    assert rss.get_mod_func("abc") == sss.get_mod_func("abc")
    assert rss.get_class("os.path.join") is sss.get_class("os.path.join")
    n, t, _scaled, unit = rst.timed(lambda: None, limit=10)
    assert (
        n <= 10 and t >= 0 and unit in ("s", "ms", "\N{GREEK SMALL LETTER MU}s", "ns")
    )
    assert rmm.add_mathml_headers("<mi>x</mi>") == smm.add_mathml_headers("<mi>x</mi>")

    from sympy_bela.sympy.utilities.magic import pollute

    def outer():
        pollute(["_polluted_name"], [42])

    outer()
    assert globals().pop("_polluted_name") == 42

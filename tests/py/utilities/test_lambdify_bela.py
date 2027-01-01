"""``lambdify(modules="bela")`` against ordinary ``lambdify`` and ``N``."""

import cmath
import inspect
import itertools
import math
import subprocess
import sys
import warnings
from fractions import Fraction

import numpy as np
import pytest
import sympy_bela.sympy as s
from hypothesis import assume, given, settings
from hypothesis import strategies as st
from sympy_bela import LambdifyFallbackWarning

x, y, z = s.symbols("x y z")


def by_bela(args, expr, **options):
    """The function, which must not be the ordinary one."""
    with warnings.catch_warnings():
        warnings.simplefilter("error", LambdifyFallbackWarning)
        return s.lambdify(args, expr, "bela", **options)


def of_two(f, a, b):
    """``f(a, b)``, or ``a`` where that has no value."""
    try:
        return f(a, b)
    except (TypeError, ValueError):
        return a


numbers = st.one_of(
    st.integers(-3, 3).map(s.Integer),
    st.sampled_from([s.Rational(1, 3), s.Rational(-5, 2), s.pi, s.E, s.Float("0.7")]),
)
FUNCTIONS = [
    s.sin, s.cos, s.tan, s.exp, s.log, s.sqrt, s.Abs, s.sign, s.atan, s.asin, s.acos, s.sinh, s.tanh,
    s.asinh, s.acosh, s.atanh, s.cot, s.sec, s.acsc, s.sech, s.floor, s.erf, s.gamma,
]
expressions = st.recursive(
    st.one_of(st.sampled_from([x, y]), numbers),
    lambda e: st.one_of(
        st.builds(lambda a, b: a + b, e, e),
        st.builds(lambda a, b: a * b, e, e),
        st.builds(lambda a, n: a**n, e, st.sampled_from([2, 3, -1, -2, s.Rational(1, 2)])),
        st.builds(lambda f, a: f(a), st.sampled_from(FUNCTIONS), e),
        st.builds(of_two, st.sampled_from([s.Min, s.Max, s.atan2]), e, e),
    ),
    max_leaves=7,
)


def close(a, b, slack):
    if np.isnan(a) or np.isnan(b):
        return np.isnan(a) and np.isnan(b)
    return a == b or abs(a - b) <= slack * max(1, abs(a), abs(b))


@settings(max_examples=250, deadline=None)
@given(e=expressions, a=st.floats(0.1, 3), b=st.floats(-3, 3))
def test_real_arrays_agree_with_numpy(e, a, b):
    assume(not e.has(s.zoo, s.nan, s.I, s.S.true, s.S.false))
    points = np.array([[a, b], [b, a]])
    with np.errstate(all="ignore"):
        try:
            wanted = s.lambdify((x, y), e)(*points)
            # How much rounding of the arguments matters.
            moved = s.lambdify((x, y), e)(*(points * (1 + 1e-13)))
        except (TypeError, ZeroDivisionError, OverflowError, ValueError):
            assume(False)
    found = by_bela((x, y), e)(*points)
    assert np.shape(found) == np.shape(wanted)
    for n, m, value in zip(*map(np.atleast_1d, (wanted, moved, found)), strict=True):
        assume(np.isfinite(n) and np.isfinite(m))
        assert close(n, value, 1e-11 + 100 * abs(n - m) / max(1, abs(n))), e


@settings(max_examples=150, deadline=None)
@given(e=expressions, a=st.floats(-3, 3), b=st.floats(-3, 3), c=st.floats(-2, 2))
def test_complex_numbers_agree_with_evalf(e, a, b, c):
    assume(not e.has(s.zoo, s.nan, s.Min, s.Max, s.atan2, s.floor))
    values = {x: complex(a, b), y: complex(c, 0)}
    exact = {k: s.Rational(*v.real.as_integer_ratio()) + s.I * s.Rational(*v.imag.as_integer_ratio()) for k, v in values.items()}
    wanted = s.N(e.subs(exact), 15)
    assume(wanted.is_number and wanted.is_finite)
    wanted = complex(wanted)
    found = by_bela((x, y), e)(*values.values())
    moved = by_bela((x, y), e)(*(v * (1 + 1e-13) for v in values.values()))
    assume(cmath.isfinite(found) and cmath.isfinite(moved) and abs(moved - found) < 1e-9 * max(1, abs(found)))
    assert close(wanted, found, 1e-8), e


CUTS = [
    (s.sqrt, [-2]), (s.log, [-2]), (s.asin, [2, -2]), (s.acos, [2, -2]), (s.atanh, [2, -2]),
    (s.acosh, [-2, 0.5]), (s.asinh, [2j, -2j]), (s.atan, [2j, -2j]), (s.asech, [-2, 3]), (s.acoth, [0.5, -0.5]),
]  # fmt: skip


@pytest.mark.parametrize("f, points", CUTS, ids=[f.__name__ for f, _ in CUTS])
def test_values_on_branch_cuts_are_those_of_evalf(f, points):
    g = by_bela(x, f(x))
    for point in points:
        point = complex(point)
        wanted = complex(s.N(f(s.sympify(point.real) + s.I * s.sympify(point.imag))))
        # The sign of a zero makes no difference.
        for zero in (0.0, -0.0):
            value = complex(point.real or zero, point.imag or zero)
            assert g(value) == pytest.approx(wanted, abs=1e-14)


@pytest.mark.parametrize(
    "e",
    [
        s.Abs(s.acos(3)) * x, s.cbrt(-1) * x, s.asin(2) * x, s.log(-2) + x, x**s.acos(3), s.im(s.acosh(-2)) * x,
        s.erf(s.acos(3) * x), s.erf(s.sqrt(1 - s.pi)) * x, s.Piecewise((x, s.Eq(s.im(s.acos(3)), 0)), (2 * x, True)),
    ],
    ids=str,
)  # fmt: skip
def test_a_constant_that_is_not_real(e):
    f = by_bela(x, e)
    wanted = [complex(s.N(e.subs(x, s.Integer(k)))) for k in (1, 2)]
    assert [complex(f(1.0)), complex(f(2.0))] == pytest.approx(wanted, abs=1e-14)
    assert f(np.array([1.0, 2.0])) == pytest.approx(np.array(wanted), abs=1e-14)


def test_a_real_function_of_a_number_that_is_not_real():
    # Real arithmetic has no value for it, but some of these have other forms.
    parts = [s.re, s.im, s.arg, s.conjugate, s.sign, s.Abs]
    for part, (inner, at) in itertools.product(parts, [(s.asec, 0.4), (s.sqrt, -2.0), (s.log, -1.0), (s.loggamma, -0.5)]):
        found = complex(by_bela(x, part(inner(x)))(at))
        right = complex(s.N(part(inner(s.Rational(str(at))))))
        assert cmath.isnan(found) or found == pytest.approx(right, abs=1e-14), (part, inner)
    for condition, right in [(s.sqrt(x) > 1, None), (s.Eq(s.im(s.log(x)), 0), 2), (s.Eq(s.im(s.asec(x / 9)), 0), 2)]:
        f = by_bela(x, s.Piecewise((1, condition), (2, True)))
        for found in (f(-3.0), f(np.array([-3.0]))[0]):
            assert np.isnan(found) or found == right, condition
    assert by_bela(x, s.Piecewise((1, x > 1), (2, True)))(math.nan) == 2


@settings(max_examples=150, deadline=None)
@given(
    e=expressions,
    part=st.sampled_from([s.re, s.im, s.arg, s.conjugate, s.sign, s.Abs]),
    f=st.sampled_from([s.asec, s.log, s.sqrt, s.acosh, s.asin, s.atanh]),
    a=st.sampled_from([-2.5, -0.75, 0.375, 1.25]),
)
def test_real_numbers_give_the_right_value_or_none(e, part, f, a):
    e = part(f(e.subs(y, s.Rational(1, 3))))
    assume(not e.has(s.zoo, s.nan))
    wanted = s.N(e.subs(x, s.Rational(a)), 15)
    assume(wanted.is_number and wanted.is_finite)
    g = by_bela(x, e)
    found, moved = complex(g(a)), complex(g(a * (1 + 1e-13)))
    if not cmath.isnan(found):
        assume(abs(moved - found) < 1e-9 * max(1, abs(found)))
        assert close(complex(wanted), found, 1e-8), e


def test_atan2_of_complex_numbers():
    f = by_bela((y, x), s.atan2(y, x))
    for a, b in [(1 + 1j, 2), (2, 1 - 3j), (1 + 0.5j, -3 + 1j), (-1j, -2), (2j, 1), (1e200 + 1e200j, -3e200)]:
        exact = [s.Rational(v.real) + s.I * s.Rational(v.imag) for v in map(complex, (a, b))]
        assert f(complex(a), complex(b)) == pytest.approx(complex(s.N(s.atan2(*exact))), rel=1e-14)
    assert f(complex(1), complex(-2)) == pytest.approx(math.atan2(1, -2))


PARTS = [0.0, 1e-9, -1e-12, 0.5, -1.0, 1 + 1e-9, 30.0, -400.0, 1e10, -1e200]


@pytest.mark.parametrize(
    "f",
    [s.sqrt, s.log, s.asin, s.acos, s.atan, s.asinh, s.acosh, s.atanh, s.tan, s.tanh, lambda t: 1 / t],
)  # fmt: skip
def test_complex_functions_are_accurate_for_all_sizes(f):
    g = by_bela(x, f(x))
    for a, b in itertools.product(PARTS, PARTS):
        if b == 0 or f in (s.tan, s.tanh) and max(abs(a), abs(b)) > 1e9:
            continue
        exact = s.Rational(*a.as_integer_ratio()) + s.I * s.Rational(*b.as_integer_ratio())
        wanted, found = complex(s.N(f(exact), 25)), g(complex(a, b))
        assert found == wanted or abs(found - wanted) <= 4e-15 * abs(wanted), (a, b)


def branches(pairs, last):
    return s.Piecewise(*pairs, *([(last, True)] if last is not None else []))


sides = st.sampled_from([x, y, x + y, x * y, x**2, s.Min(x, y), s.Max(x, 1), s.Heaviside(x), s.Integer(0), s.Integer(1)])
conditions = st.recursive(
    st.builds(lambda r, a, b: r(a, b), st.sampled_from([s.Lt, s.Le, s.Gt, s.Ge, s.Eq, s.Ne]), sides, sides),
    lambda c: st.one_of(
        st.builds(lambda f, a, b: f(a, b), st.sampled_from([s.And, s.Or, s.Xor, s.Implies, s.Equivalent]), c, c),
        st.builds(s.Not, c),
        st.builds(s.ITE, c, c, c),
    ),
    max_leaves=5,
)
values = st.sampled_from([x, y, 1 / x, s.log(y), 1 / (x - y), s.sqrt(x) + y, s.Integer(3), s.Heaviside(y, 0)])
piecewise = st.builds(branches, st.lists(st.tuples(values, conditions), min_size=1, max_size=3), st.none() | values)


@settings(max_examples=250, deadline=None)
@given(e=st.one_of(piecewise, st.builds(lambda a, b: a * b + a, piecewise, piecewise)))
def test_piecewise_agrees_with_numpy(e):
    assume(e.has(s.Piecewise) and not e.has(s.zoo, s.nan))
    some = [-2.0, -1.0, 0.0, 0.5, 1.0, 3.0]
    a, b = (np.array(v) for v in zip(*itertools.product(some, some), strict=True))
    with np.errstate(all="ignore"):
        wanted = np.broadcast_to(s.lambdify((x, y), e)(a, b), a.shape)
    f = by_bela((x, y), e)
    np.testing.assert_allclose(np.broadcast_to(f(a, b), a.shape), wanted, rtol=1e-14, err_msg=str(e))
    for p, q, value in zip(a, b, wanted, strict=True):
        assert f(p, q) == pytest.approx(value, rel=1e-14, nan_ok=True), (e, p, q)


def test_nan_and_numbers_that_are_not_real_in_conditions():
    p = s.Piecewise((1, x > 1), (2, s.Ne(x, 1)), (3, True))
    assert by_bela(x, p)(math.nan) == 2 == s.lambdify(x, p)(math.nan)
    f = by_bela((x, y), [s.Piecewise((1, x > 1), (2, True)), s.Piecewise((1, s.Eq(x, 2 * s.I)), (2, x > 1), (3, True))])
    # An order without a truth value matters only where it decides.
    for y_value in (0.0, 0j):
        assert f(3 + 0j, y_value) == [1, 2]
        assert f(2j, y_value) == pytest.approx([math.nan, 1], nan_ok=True)
    np.testing.assert_array_equal(f(np.array([3, 2j]), 0.0), [[1, math.nan], [2, 1]])
    either = by_bela((x, y), s.Piecewise((1, s.Or(x > 1, y > 1)), (5, s.And(x > 1, y >= 0)), (2, True)))
    assert either(2j, 2.0) == 1 and either(2j, 0.0) != either(2j, 0.0)


def test_piecewise_inside_other_functions():
    p = s.Piecewise((1 / x, x > 1), (x, True))
    f = by_bela(x, [s.erf(p), s.sin(p), s.gamma(s.Piecewise((s.nan, x < 0), (2 + x, True)))])
    for value in (4.0, 0.5):
        inner = 1 / value if value > 1 else value
        assert f(value) == pytest.approx([math.erf(inner), math.sin(inner), math.gamma(2 + value)])
    assert np.shape(f(np.array([4.0, 0.5]))[0]) == (2,)
    assert cmath.isnan(by_bela(x, s.erf(p))(2j))


def test_forms_of_arguments_and_results():
    f = by_bela([x, (y, [z])], [x + y, (z, s.Matrix([[x, 1], [2, z]]))])
    first, (second, matrix) = f(1, (2, [3]))
    assert (first, second) == (3, 3) and type(first) is float
    assert matrix.tolist() == [[1, 1], [2, 3]]
    assert by_bela((x, y), x - y)(y=1, x=3) == 2
    assert list(inspect.signature(by_bela((x, y), x)).parameters) == ["x", "y"]
    assert by_bela((), s.pi)() == math.pi
    for wrong in ((1,), (1, 2, 3)):
        with pytest.raises(TypeError):
            by_bela((x, y), x + y)(*wrong)
    with pytest.raises(ValueError):
        f(1, (2, [3, 4]))


def test_arrays_have_the_shape_of_what_they_depend_on():
    row, column = np.arange(4.0), np.arange(3)[:, None]
    f = by_bela((x, y), [x + 1, y * 2, x * y, s.Integer(5), s.Matrix([[x, y]])])
    r = f(row, column)
    assert [np.shape(v) for v in r] == [(4,), (3, 1), (3, 4), (), (1, 2, 3, 4)]
    np.testing.assert_array_equal(r[2], row * column)
    np.testing.assert_array_equal(r[4][0, 1], np.broadcast_to(column, (3, 4)))
    every_other = np.arange(1000.0)[::2]
    np.testing.assert_allclose(by_bela(x, s.sin(x))(every_other), np.sin(every_other), rtol=1e-15)
    assert by_bela(x, s.erf(x))(np.empty((0, 2))).shape == (0, 2)
    assert by_bela(x, x + 1)(np.float32(2)) == 3 == by_bela(x, x + 1)(np.array(2))


def test_a_result_is_real_where_it_must_be():
    f = by_bela((x, y), [s.Abs(x * s.I), x + 1, s.I * x, s.re(y)])
    assert [type(v) for v in f(2.0, 1j)] == [float, float, complex, float]
    kinds = [v.dtype.kind for v in f(np.ones(2), np.ones(2) * 1j)]
    assert kinds == ["f", "f", "c", "f"]


def test_functions_of_a_variable_as_arguments():
    t = s.Symbol("t")
    q = s.Function("q")(t)
    f = by_bela([q, q.diff(t)], q.diff(t) ** 2 / 2 + s.cos(q) + s.erf(q))
    assert f(0.5, 3.0) == pytest.approx(4.5 + math.cos(0.5) + math.erf(0.5))


def test_elliptic_integrals_on_a_branch_cut():
    """Terms of the integral of
    sqrt(a + b*x**2)*sqrt(c + d*x**2)/(x**2*(e + f*x**2)). Their amplitudes are
    on cuts for every x here, so a rounded amplitude can be on the wrong side."""
    amplitude = s.I * s.atanh(s.sqrt(105) * x / 10)
    terms = [
        s.elliptic_e(amplitude, s.Rational(187, 42)),
        s.elliptic_f(amplitude, s.Rational(187, 42)),
        s.elliptic_pi(s.Rational(9, 13), s.atan(s.sqrt(58) * x / 4), s.Rational(187, 145)),
    ]
    points = np.linspace(1.93, 1.934, 9)
    found = by_bela(x, terms)(points + 0j)
    for k, point in enumerate(points):
        exact = s.Rational(*float(point).as_integer_ratio())
        for term, values in zip(terms, found, strict=True):
            wanted = complex(term.subs(x, exact).evalf(30))
            assert values[k] == pytest.approx(wanted, rel=1e-14)
    assert found[0][0] == pytest.approx(-0.720222613351675 + 1.47623648763678j)


@pytest.mark.parametrize(
    "args, expr, options, reason",
    [
        ([x], s.Piecewise((x, s.Contains(x, s.S.Integers)), (1, True)), {}, "Contains"),
        ([x], s.Integral(s.exp(-(y**2)), (y, 0, x)), {"modules": ["bela", "mpmath"]}, "other modules"),
        ([x], x + 1, {"cse": lambda e: ([], e)}, "cse"),
        ([x], x + s.Function("g")(x), {"modules": ["bela", {"g": math.sin}]}, "other modules"),
        ([x], s.SparseMatrix([[x, 1]]), {}, "sparse"),
    ],
)
def test_one_warning_and_the_ordinary_function(args, expr, options, reason):
    with pytest.warns(LambdifyFallbackWarning, match=reason) as caught:
        f = s.lambdify(args, expr, **{"modules": "bela"} | options)
    assert len(caught) == 1 and caught[0].filename == __file__
    assert inspect.getsource(f).startswith("def _lambdifygenerated")
    f(2.0)


def test_the_first_unknown_expression_is_named():
    with pytest.warns(LambdifyFallbackWarning, match=r"not supported: g\(y\)$"):
        s.lambdify((x, y), x + s.sin(s.Function("g")(y)), "bela")


@pytest.mark.parametrize("value", [2**60 + 1, 10**400, Fraction(1, 3)])
def test_a_number_beyond_doubles_goes_to_the_ordinary_function(value):
    f = by_bela(x, x + 1)
    assert f(2) == 3
    with pytest.warns(LambdifyFallbackWarning) as caught:
        found = [f(value), f(value)]
    assert found == [value + 1] * 2
    assert len(caught) == 1 and caught[0].filename == __file__
    assert f(2) == 3


@pytest.mark.parametrize("constant", [s.factorial(200), s.Integer(10) ** 400])
def test_a_constant_beyond_doubles_makes_the_ordinary_function(constant):
    with pytest.warns(LambdifyFallbackWarning, match="not finite") as caught:
        f = s.lambdify(x, x + constant, "bela")
    assert len(caught) == 1 and caught[0].filename == __file__
    # Python's integers have no limit.
    assert f(1) == int(constant) + 1


def test_plain_numbers_need_no_numpy():
    code = """
import sys
sys.modules["numpy"] = None
from sympy_bela.sympy import *
x, y = symbols("x y")
f = lambdify((x, y), [sin(x)*y, Matrix([[x, y]])], "bela")
print(f(0, 2))
"""
    run = subprocess.run([sys.executable, "-W", "error", "-c", code], capture_output=True, text=True, check=True)
    assert run.stdout.strip() == "[0.0, Matrix([[0.0, 2.0]])]"


@pytest.mark.parametrize("f", [s.zeta, s.loggamma])
def test_a_point_without_a_value_says_nothing_about_the_next(f):
    points = [2.0, 1.0, -3.0, 3.0, 4.0]
    g = by_bela(x, f(x))
    alone = [g(p) for p in points]
    assert alone[3] == pytest.approx(float(s.N(f(3))), rel=1e-14)
    np.testing.assert_array_equal(g(np.array(points)), alone)
    # Nor about another function at the same point.
    both = by_bela(x, [f(x), s.besselj(0, x)])(1.0)
    assert both[1] == pytest.approx(float(s.N(s.besselj(0, 1))), rel=1e-14)
    e = s.Piecewise((s.zeta(x), x > 1), (s.erf(x), True))
    assert by_bela(x, e)(1.0) == pytest.approx(math.erf(1.0), rel=1e-14)


@pytest.mark.parametrize("number, array", [("longdouble", "float64"), ("clongdouble", "complex128")])
def test_long_doubles(number, array):
    kind = getattr(np, number)
    f = s.lambdify((x, y), x * y + 1, "bela")
    with warnings.catch_warnings():
        # Where they have more digits than a double, the ordinary function.
        warnings.simplefilter("ignore", LambdifyFallbackWarning)
        assert f(kind(2), 1) == f(kind(2), kind(1)) == 3
        found = f(np.array([2, 3], dtype=kind), 1)
    np.testing.assert_array_equal(found, [3, 4])
    if np.dtype(kind).itemsize == np.dtype(array).itemsize:
        assert found.dtype.char == np.dtype(array).char


def test_broadcast_constants_uses_the_common_shape_only_when_requested():
    a, b = np.arange(3)[:, None], np.arange(4)[None, :]
    assert by_bela((x, y), s.S.One)(a, b) == 1
    fn = by_bela((x, y), s.S.One, broadcast_constants=True)
    np.testing.assert_array_equal(fn(a, b), np.ones((3, 4)))
    assert fn(2, 7) == 1
    assert fn(a[:0], b).shape == (0, 4)

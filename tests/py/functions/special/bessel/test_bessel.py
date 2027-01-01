"""The Bessel, Hankel, spherical Bessel and Airy functions and marcumq
against SymPy: evaluation, assumptions, derivatives, rewrites, expand_func,
series, besselsimp, printing and evalf."""

import importlib
import random

import mpmath
import pytest
import sympy
import sympy_bela.sympy as sympy_bela
import verified_sympy_bugs
from case_batches import case_batches, run_cases
from core_adoption_expectations import adopted_expected, load_adoptions
from module_namespace import public
from rewritten_values import assert_same_values, is_rewrite_on_the_plane

SHARED_ADOPTIONS = load_adoptions("shared_kernel_alias_adoptions.json")
# Last digits that SymPy rounds wrong.
SHARED_ADOPTIONS |= load_adoptions("evalf_digits_adoptions.json")
# spherical-bessel-rewrites-have-the-wrong-sign-or-order.md: the numbers are
# checked against mpmath in test_adopted_spherical_values.
SPHERICAL_ADOPTIONS = load_adoptions("spherical_bessel_adoptions.json")
SHARED_ADOPTIONS |= SPHERICAL_ADOPTIONS

CYL = ["besselj", "bessely", "besseli", "besselk", "hankel1", "hankel2"]
SPH = ["jn", "yn", "hn1", "hn2"]
BESSEL = CYL + SPH
AIRY = ["airyai", "airybi", "airyaiprime", "airybiprime"]

CASES = [
    # special values
    *[
        f"{f}({nu}, {z})"
        for f in BESSEL
        for nu in [
            "0",
            "1",
            "-1",
            "2",
            "-3",
            "Rational(1, 2)",
            "Rational(-5, 2)",
            "n",
            "-n",
            "x",
            "I",
            "1 + I",
        ]
        for z in ["0", "oo", "-oo", "I*oo", "-I*oo", "nan", "x", "-x", "I*x", "-2*I*x"]
    ],
    *[f"{f}(n, exp_polar(2*pi*I)*x)" for f in ["besselj", "besseli"]],
    *[f"{f}(y, exp_polar(2*pi*I)*x)" for f in ["besselj", "besseli"]],
    *[f"{f}(polar_lift(k), x)" for f in ["besselj", "besseli"]],
    *[f"{f}(n, polar_lift(x))" for f in ["besselj", "besseli"]],
    *[f"{f}({a})" for f in AIRY for a in ["0", "oo", "-oo", "nan", "x", "-x", "I"]],
    "marcumq(0, 0, 0)",
    "marcumq(y, 0, x)",
    "marcumq(2, 0, 5)",
    "marcumq(0, x, 0)",
    "marcumq(1, x, x)",
    "marcumq(2, x, x)",
    "marcumq(3, x, x)",
    # assumptions
    *[
        f"{f}({nu}, {z}).{q}"
        for f in BESSEL
        for nu in ["n", "x"]
        for z in ["p", "r", "x"]
        for q in ["is_extended_real", "is_real", "is_zero"]
    ],
    *[f"{f}({a}).is_extended_real" for f in AIRY for a in ["r", "x", "I"]],
    "marcumq(0, 0, 0, evaluate=False).is_zero",
    # derivatives
    *[f"{f}(y, x**2).diff(x)" for f in BESSEL],
    *[f"{f}(y, x).diff(y)" for f in BESSEL],
    *[f"{f}(x**3).diff(x)" for f in AIRY],
    *[f"{f}(x).diff(x, 2)" for f in AIRY],
    "marcumq(y, x, 3).diff(x)",
    "marcumq(y, 3, x).diff(x)",
    # conjugates
    *[f"conjugate({f}(y, {z}))" for f in BESSEL for z in ["x", "p", "1 + I", "-1"]],
    *[f"conjugate({f}(x))" for f in AIRY],
    *[f"{f}(r + I*p).as_real_imag()" for f in AIRY],
    *[f"expand_complex({f}(r + I*p))" for f in AIRY],
    # rewrites
    *[
        f"{f}({nu}, x).rewrite({t!r})"
        for f in BESSEL
        for nu in ["y", "n", "3", "Rational(1, 3)"]
        for t in [
            "besselj",
            "bessely",
            "besseli",
            "besselk",
            "jn",
            "yn",
            "hankel1",
            "hankel2",
        ]
    ],
    *[f"{f}(y, r).rewrite('tractable')" for f in ["besseli", "besselk"]],
    *[
        f"{f}({z}).rewrite({t!r})"
        for f in AIRY
        for z in ["x", "p", "-p"]
        for t in ["besselj", "besseli", "hyper"]
    ],
    "marcumq(2, 3, 4).rewrite('Integral', x=x)",
    "marcumq(-3, -5, -7).rewrite('Sum', k=k)",
    "marcumq(4, x, x).rewrite('besseli')",
    "marcumq(y, x, x).rewrite('besseli')",
    # expand_func
    *[
        f"expand_func({f}({nu}, x))"
        for f in CYL[:4]
        for nu in ["3", "Rational(7, 2)", "-4", "Rational(-5, 2)", "n + 2", "y"]
    ],
    *[f"expand_func({f}({nu}, x))" for f in SPH for nu in ["0", "1", "3", "-2", "y"]],
    *[f"expand_func({f}(2*(3*x**5)**Rational(1, 3)))" for f in AIRY],
    *[f"expand_func({f}((x**2)**Rational(2, 3)))" for f in AIRY],
    # besselsimp
    *[
        f"besselsimp({f}({nu}, x))"
        for f in CYL[:4]
        for nu in ["Rational(1, 2)", "Rational(-3, 2)", "Rational(7, 2)", "3"]
    ],
    "besselsimp(besselj(y, x*polar_lift(-1)))",
    "besselsimp(besseli(y, x*polar_lift(-I)))",
    "besselsimp(x*besseli(0, x) + x*besseli(2, x)/2 + besseli(1, x))",
    "simplify(besselj(Rational(1, 2), x))",
    # series
    *[f"{f}({nu}, x).series(x, 0, 6)" for f in CYL[:4] for nu in ["0", "1", "2", "-3"]],
    *[
        f"{f}(Rational(2, 3), x).series(x, 0, 4)"
        for f in ["besselj", "besseli", "besselk"]
    ],
    *[f"{f}(1, sin(x)).series(x, 0, 5)" for f in CYL[:4]],
    *[f"{f}(0, x).series(x, oo, 4)" for f in ["besseli", "besselk"]],
    *[
        f"{f}({nu}, x).as_leading_term(x)"
        for f in CYL[:4]
        for nu in ["0", "2", "Rational(5, 3)"]
    ],
    *[f"{f}(2, 1/x).as_leading_term(x)" for f in CYL[:4]],
    *[f"{f}(x).series(x, 0, 5)" for f in AIRY],
    *[f"{f}(x).taylor_term(4, x)" for f in ["airyai", "airybi"]],
    # meromorphy
    *[
        f"{f}({nu}, x).is_meromorphic(x, {a})"
        for f in BESSEL
        for nu in ["0", "2", "Rational(1, 3)"]
        for a in ["0", "1"]
    ],
    # jn_zeros
    "jn_zeros(2, 3)",
    "jn_zeros(0, 4, dps=30)",
]


def _numeric_cases():
    """evalf at seeded random real and complex arguments."""
    rng = random.Random(7)

    def rat():
        return f"Rational({rng.randint(-40, 40)}, {rng.choice([1, 2, 3, 5, 7, 10])})"

    def arg():
        r = rng.random()
        if r < 0.5:
            return rat()
        if r < 0.75:
            return f"{rat()} + {rat()}*I"
        return f"Float({rng.uniform(-15, 15)!r}, 30)"

    def order():
        return rng.choice(
            [
                "0",
                "1",
                "3",
                "-2",
                "Rational(1, 2)",
                "Rational(-7, 3)",
                "Rational(3, 2) + I",
                "Float(2.25)",
            ]
        )

    out = []
    for _ in range(120):
        n = rng.choice([15, 30, 50])
        f = rng.choice(BESSEL + AIRY)
        if f in AIRY:
            out.append(f"{f}({arg()}).evalf({n})")
        elif f in SPH:
            out.append(f"{f}({rng.randint(-4, 6)}, {arg()}).evalf({n})")
        else:
            out.append(f"{f}({order()}, {arg()}).evalf({n})")
    return out


CASES += _numeric_cases()

for _f in BESSEL + AIRY + ["marcumq"]:
    if _f in AIRY:
        _e = f"{_f}(x**2)"
    elif _f == "marcumq":
        _e = "marcumq(y, x, 2)"
    else:
        _e = f"{_f}(y, x**2)"
    CASES += [
        f"latex({_e})",
        f"latex({_e}**2)",
        f"pretty({_e})",
        f"upretty({_e})",
        f"str({_e})",
        f"srepr({_e})",
        f"pycode({_e})",
        f"mathematica_code({_e})",
    ]


def _namespace(M):
    ns = public(M)
    ns.update(
        upretty=lambda e: M.pretty(e, use_unicode=True),
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        k=M.Symbol("k"),
        r=M.Symbol("r", real=True),
        p=M.Symbol("p", positive=True),
        n=M.Symbol("n", integer=True),
    )
    return ns


def run(M, c):
    ns = _namespace(M)
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"
    if isinstance(v, (tuple, list)):
        return repr(tuple(M.srepr(a) for a in v))
    if isinstance(v, (bool, type(None), str)):
        return repr(v)
    return M.srepr(v) + " | " + str(v)


@pytest.fixture(scope="module")
def bessel_references(stored_reference_store, request):
    cases = list(dict.fromkeys(CASES))
    answers = stored_reference_store.expected(
        "SymPy Bessel values, transformations and printers; existing normalized value or error",
        {"expressions": cases},
        lambda: [run(sympy, src) for src in cases],
        test=request.node.nodeid,
    )
    return dict(zip(cases, answers, strict=True))


@pytest.mark.parametrize("batch", case_batches(CASES))
def test_same_as_sympy(batch, bessel_references):
    run_cases(batch, lambda src: _test_same_as_sympy(src, bessel_references))


def _test_same_as_sympy(src, bessel_references):
    if src in {f"{name}(1, sin(x)).series(x, 0, 5)" for name in ("bessely", "besselk")}:
        # These Laurent series contain a 1/sin(x) term. Truncating sin(x)
        # before x**5 perturbs the x**3 coefficient, even with O(x**5*log(x)).
        name = src.split("(", 1)[0]
        b = sympy_bela
        x = b.Symbol("x")
        series = getattr(b, name)(1, b.sin(x)).series(x, 0, 5)
        assert series.getO() == b.Order(x**5 * b.log(x), x)
        approximation = series.removeO().subs(x, b.Rational(1, 100)).evalf(30)
        with mpmath.workdps(40):
            ref = getattr(mpmath, name)(1, mpmath.sin(mpmath.mpf("0.01")))
            assert abs(mpmath.mpf(str(approximation)) - ref) < mpmath.mpf("5e-11")
        return
    got = run(sympy_bela, src)
    expected = bessel_references[src]
    expected = adopted_expected(SHARED_ADOPTIONS, src, expected)
    # docs/known-differences/bessel-asymptotic-series-have-wrong-signs.md
    expected = verified_sympy_bugs.replaced(("test_bessel", src), expected, got)
    if got != expected and is_rewrite_on_the_plane(src):
        assert_same_values(src, _namespace(sympy_bela))
        return
    assert got == expected


def test_besselk_logarithm_above_the_requested_order():
    x = sympy_bela.Symbol("x", positive=True)
    k = sympy_bela.besselk(2, x)
    pole = 2 / x**2 - sympy_bela.S.Half
    assert k.series(x, 0, 1) == pole + sympy_bela.O(x)
    # The log can be absorbed by O(x), but not by O(x**2).
    log = sympy_bela.log(x)
    assert k.series(x, 0, 2).getO().contains(x**2 * log)
    series = k.series(x, 0, 3).removeO()
    assert sympy_bela.expand(series - pole).coeff(log) == -(x**2) / 8


@pytest.mark.parametrize("function", CYL[:4])
def test_expansion_after_recursion_error(function):
    def run(M):
        x = M.Symbol("x")
        f = getattr(M, function)
        with pytest.raises(RecursionError):
            M.expand_func(f(10000, x))
        # A failed expansion must leave neither an abort flag nor a truncated
        # result cached for subsequent calls on the same thread.
        return [M.srepr(M.expand_func(f(n, x))) for n in (3, -4, 3)]

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("function", CYL[:4])
def test_piecewise_order_series_exception(function):
    def run(M):
        x = M.Symbol("x")
        nu = M.Piecewise((0, x), (-1, True))
        with pytest.raises(AttributeError) as info:
            getattr(M, function)(nu, x).nseries(x, 0, 3)
        return str(info.value)

    assert run(sympy_bela) == run(sympy)


# jn_zeros count contract: non-positive counts give [], counts must be integers.


@pytest.mark.parametrize("count", [-1, -2, -(10**30), 0])
def test_jn_zeros_nonpositive_count(count):
    for module in (sympy, sympy_bela):
        function = importlib.import_module(
            module.__name__ + ".functions.special.bessel"
        ).jn_zeros
        assert function(0, count) == []
        assert function(0, module.Integer(count)) == []


@pytest.mark.parametrize("count", [-1.5, 1.5, "0"])
def test_jn_zeros_count_requires_integer(count):
    for module in (sympy, sympy_bela):
        function = importlib.import_module(
            module.__name__ + ".functions.special.bessel"
        ).jn_zeros
        with pytest.raises(TypeError):
            function(0, count)


@pytest.mark.parametrize("count", [True, 1, 2])
def test_jn_zeros_positive_count_preserved(count):
    expected = sympy.functions.special.bessel.jn_zeros(0, count)
    actual = sympy_bela.functions.special.bessel.jn_zeros(0, count)
    assert len(actual) == len(expected) == int(count)
    assert list(map(str, actual)) == list(map(str, expected))


def test_adopted_spherical_values():
    import mpmath

    def closed_form(f, order, z):
        factor = mpmath.sqrt(mpmath.pi / 2) / mpmath.sqrt(z)
        half = mpmath.mpf(1) / 2
        first = factor * mpmath.besselj(order + half, z)
        second = (-1) ** (order + 1) * factor * mpmath.besselj(-order - half, z)
        return {
            "jn": first,
            "yn": second,
            "hn1": first + 1j * second,
            "hn2": first - 1j * second,
        }[f]

    integer = sympy_bela.Symbol("n", integer=True)
    names = public(sympy_bela) | {
        "x": sympy_bela.Symbol("x"),
        "n": integer,
        "y": integer,
    }
    with mpmath.workdps(40):
        for source in SPHERICAL_ADOPTIONS:
            call = eval(source.split(".evalf(")[0].split(".rewrite(")[0], names)
            for point in (-sympy_bela.Rational(7, 3), 2 + sympy_bela.I):
                at = {names["x"]: point, integer: 2}
                order, z = (mpmath.mpmathify(a.subs(at).evalf(40)) for a in call.args)
                if order != int(order):
                    # The relation of jn and yn is one for integer orders.
                    assert all(
                        f.args[0] == call.args[0]
                        for f in eval(source, names).atoms(names["jn"], names["yn"])
                    )
                    continue
                value = mpmath.mpmathify(eval(source, names).subs(at).evalf(25))
                right = closed_form(type(call).__name__, order, z)
                assert abs(value - right) < 1e-13 * abs(right), (source, point)

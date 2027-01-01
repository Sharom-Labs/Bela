"""The error functions and the exponential, logarithmic, trigonometric and
Fresnel integrals against SymPy: evaluation, assumptions, derivatives,
rewrites, series and evalf."""

import importlib
import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from core_adoption_expectations import adopted_expected, load_adoptions
from module_namespace import public

# Last digits that SymPy rounds wrong.
DIGIT_ADOPTIONS = load_adoptions("evalf_digits_adoptions.json")

ERF = ["erf", "erfc", "erfi"]
ONE_ARG = ERF + ["erfinv", "erfcinv", "Ei", "li", "Li", "Si", "Ci", "Shi", "Chi"]
ONE_ARG += ["fresnels", "fresnelc"]

CASES = [
    # special values
    *[
        f"{f}({a})"
        for f in ONE_ARG
        for a in ["0", "1", "2", "-1", "oo", "-oo", "nan", "I*oo"]
    ],
    *[
        f"{f}({a})"
        for f in ONE_ARG
        for a in ["x", "-x", "I*x", "-I*x", "x*y", "-x - y"]
    ],
    "erf(erfinv(x))",
    "erf(erfcinv(x))",
    "erfc(erfinv(x))",
    "erfi(I*erfinv(x))",
    "erfinv(erf(r))",
    "erfinv(-erf(r))",
    "erf2(x, x)",
    "erf2(0, y)",
    "erf2(-oo, y)",
    "erf2(-x, -y)",
    "erf2(-x, y)",
    "erf2(x, erf2inv(x, y))",
    "erf2inv(0, y)",
    "erf2inv(oo, y)",
    "erf2inv(x, 0)",
    "erf2inv(1, 0)",
    "expint(-4, x)",
    "expint(Rational(-3, 2), x)",
    "expint(Rational(1, 2), x)",
    "expint(0, x)",
    "expint(1, x)",
    "expint(y, x*exp_polar(2*I*pi))",
    "expint(2, x*exp_polar(2*I*pi))",
    "E1(x)",
    "Ei(x*exp_polar(2*I*pi))",
    "Si(exp_polar(2*pi*I)*x)",
    "Ci(exp_polar(I*pi)*x)",
    "Chi(exp_polar(-I*pi/2)*x)",
    # assumptions
    *[
        f"{f}({a}).{q}"
        for f in ONE_ARG
        for a in ["r", "p", "x", "I"]
        for q in ["is_real", "is_extended_real", "is_finite", "is_zero", "is_positive"]
    ],
    "erf2(r, p).is_extended_real",
    "erfcinv(0, evaluate=False).is_infinite",
    "erfcinv(2, evaluate=False).is_infinite",
    # derivatives
    *[f"{f}(x**2 + y).diff(x)" for f in ONE_ARG],
    "erf2(x, y).diff(x)",
    "erf2(x, y).diff(y)",
    "erf2inv(x, y).diff(x)",
    "erf2inv(x, y).diff(y)",
    "expint(y, x).diff(x)",
    "expint(y, x).diff(y)",
    # conjugates
    *[f"conjugate({f}(x))" for f in ONE_ARG],
    "conjugate(li(-p))",
    "conjugate(erf2(x, y))",
    # real and imaginary parts
    *[f"{f}(x).as_real_imag()" for f in ERF + ["fresnels", "fresnelc"]],
    *[f"{f}(r).as_real_imag()" for f in ERF + ["fresnels", "fresnelc"]],
    "erf(I).as_real_imag()",
    # rewrites
    *[
        f"{f}(x).rewrite({t!r})"
        for f in ERF
        for t in [
            "erf",
            "erfc",
            "erfi",
            "fresnels",
            "fresnelc",
            "hyper",
            "meijerg",
            "uppergamma",
            "expint",
            "tractable",
        ]
    ],
    *[
        f"erf2(x, y).rewrite({t!r})"
        for t in [
            "erf",
            "erfc",
            "erfi",
            "fresnels",
            "hyper",
            "meijerg",
            "uppergamma",
            "expint",
        ]
    ],
    "erfinv(x).rewrite('erfcinv')",
    "erfcinv(x).rewrite('erfinv')",
    *[f"Ei(x).rewrite({t!r})" for t in ["li", "Si", "tractable"]],
    "Ei(log(x)).rewrite('li')",
    "Ei(-p).rewrite('Si')",
    *[f"expint(n, x).rewrite({t!r})" for t in ["uppergamma", "Ei", "Si"]],
    *[
        f"li(x).rewrite({t!r})"
        for t in [
            "Li",
            "Ei",
            "uppergamma",
            "Si",
            "Shi",
            "Chi",
            "hyper",
            "meijerg",
            "tractable",
        ]
    ],
    "Li(x).rewrite('li')",
    *[
        f"{f}(x).rewrite({t!r})"
        for f in ["fresnels", "fresnelc"]
        for t in ["erf", "hyper", "meijerg"]
    ],
    "_erfs(x).rewrite('intractable')",
    "_eis(x).rewrite('intractable')",
    "expand_func(erf(x) + erfc(x))",
    "expand_func(erfi(I*x))",
    "expand_func(erf(x) + erf2(x, y))",
    "expand_func(expint(3, x))",
    # series
    *[f"{f}(x).series(x, 0, 8)" for f in ERF + ["fresnels", "fresnelc", "Si", "Shi"]],
    *[f"{f}(x).series(x, oo, 5)" for f in ERF + ["Ei", "Si", "Ci"]],
    "Ei(x).series(x)",
    "Ei(x).series(x, 1, 3)",
    "E1(x).series(x)",
    "expint(4, x).series(x)",
    "expint(Rational(3, 2), x).nseries(x)",
    "Ci(x).nseries(x, n=4)",
    "Chi(x).nseries(x, n=4)",
    "li(x).series(x)",
    "erf(sin(x)).series(x, 0, 6)",
    "erf(x).as_leading_term(x)",
    "erfc(1/x).as_leading_term(x)",
    "Si(x + 1).as_leading_term(x)",
    "Ci(2*x).as_leading_term(x)",
    "fresnels(x).taylor_term(3, x)",
    "fresnelc(x).taylor_term(1, x)",
    "erf(x).taylor_term(5, x)",
    "limit(erf(x)/x, x, 0)",
    "limit((1 - erf(x))*exp(x**2)*x, x, oo)",
    "limit(Shi(x), x, oo)",
]


def _numeric_cases():
    """evalf at seeded random real and complex arguments."""
    rng = random.Random(11)

    def rat():
        return f"Rational({rng.randint(-40, 40)}, {rng.choice([1, 2, 3, 5, 7, 10])})"

    def arg():
        r = rng.random()
        if r < 0.5:
            return rat()
        if r < 0.75:
            return f"{rat()} + {rat()}*I"
        return f"Float({rng.uniform(-15, 15)!r}, 30)"

    out = []
    for _ in range(150):
        n = rng.choice([15, 30, 50])
        f = rng.choice(ONE_ARG + ["expint"])
        if f == "expint":
            out.append(
                f"expint({rng.choice([1, 2, 3, '1/2', 'Rational(5, 3)'])}, {arg()}).evalf({n})"
            )
        elif f in ("erfinv", "erfcinv"):
            out.append(f"{f}(Rational({rng.randint(-9, 9)}, 10)).evalf({n})")
        else:
            out.append(f"{f}({arg()}).evalf({n})")
    return out


CASES += _numeric_cases()

PRINTED = ONE_ARG + [
    "expint(y, x)",
    "erf2(x, y)",
    "erf2inv(x, y)",
    "lowergamma(y, x)",
    "uppergamma(y, x)",
    "polylog(y, x)",
    "lerchphi(x, y, 2)",
    "dirichlet_eta(x)",
    "stieltjes(y, x)",
    "stieltjes(y)",
    "betainc(1, y, 0, x)",
    "betainc_regularized(1, y, 0, x)",
    "exp_polar(I*x)",
    "polar_lift(x)",
    "sinc(x)",
    "riemann_xi(x)",
    "appellf1(1, 2, 3, 4, x, y)",
    "_erfs(x)",
]
for _f in PRINTED:
    _e = _f if "(" in _f else f"{_f}(x**2)"
    CASES += [
        f"latex({_e})",
        f"latex({_e}**2)",
        f"pretty({_e})",
        f"upretty({_e})",
        f"str({_e})",
        f"srepr({_e})",
    ]


def run(M, c):
    ns = public(M)
    fe = __import__(M.__name__ + ".functions.special.error_functions", fromlist=["_"])
    ns.update(
        _erfs=fe._erfs,
        _eis=fe._eis,
        upretty=lambda e: M.pretty(e, use_unicode=True),
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        r=M.Symbol("r", real=True),
        p=M.Symbol("p", positive=True),
        n=M.Symbol("n", integer=True),
    )
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"
    if isinstance(v, tuple):
        return repr(tuple(M.srepr(a) for a in v))
    if isinstance(v, (bool, type(None))):
        return repr(v)
    return M.srepr(v) + " | " + str(v)


# PR #30353: reviewed master formulae, not 1.14's numerically wrong rewrites.
# Keep the original cases and compare their complete srepr AND str outputs.
MASTER_EXPECTATIONS = {
    # On the negative axis `x` is its own conjugate, but li(x) isn't real.
    "conjugate(li(x))": "conjugate(li(x), evaluate=False)",
    # The pinned unguarded rewrite loses the logarithm sheet outside |Im(x)| < pi.
    "Ei(x).rewrite('li')": "Piecewise((li(exp(x)), Abs(im(x)) < pi), (Ei(x), True))",
    "erfi(x).rewrite('expint')": "-sqrt(-x**2)/x - x*expint(S.Half, -x**2)/sqrt(pi)",
    "li(x).rewrite('Shi')": "Chi(log(x)) + Shi(log(x)) - log(1/log(x))/2 - log(log(x))/2",
    "li(x).rewrite('Chi')": "Chi(log(x)) + Shi(log(x)) - log(1/log(x))/2 - log(log(x))/2",
}


# SymPy's forms hold for positive x only.
# docs/known-differences/rewrites-of-exponential-integrals-and-bessel-functions-hold-on-part-of-the-plane.md
@pytest.mark.parametrize(
    "src, target",
    [
        (src, target)
        for src in ["Si", "Ci", "Shi", "Chi"]
        for target in ["expint", "Ei", "uppergamma"]
    ]
    + [("Ei", "expint"), ("Ei", "uppergamma")]
    + [(k, "Ei") for k in (1, 2, 3, 5)],
)
def test_rewrites_hold_for_every_x(src, target):
    b = sympy_bela
    x = b.Symbol("x")
    f = b.expint(src, x) if isinstance(src, int) else getattr(b, src)(x)
    form = f.rewrite(target)
    assert form != f
    for point in (b.Rational(3, 2), -2, 2 * b.I, -2 * b.I, -1 + b.I, -1 - b.I):
        assert abs((f - form).subs(x, point).n(20)) < 1e-15


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    if src == "li(x).series(x)":
        b = sympy_bela
        x = b.Symbol("x")
        point = b.Rational(1, 1000)
        actual = b.li(x).series(x).removeO().subs(x, point).evalf(20)
        assert abs(complex(actual - b.li(point).evalf(20))) < 1e-18
        return
    expected = run(sympy, MASTER_EXPECTATIONS.get(src, src))
    expected = adopted_expected(DIGIT_ADOPTIONS, src, expected)
    if src == "expint(4, x).series(x)":
        # E4 is real for positive x; the reference has a spurious branch term.
        assert "I*pi/6" in expected
        b = sympy_bela
        x = b.Symbol("x")
        series = b.expint(4, x).series(x)
        # 3 E4 = exp(-x) - x E3, applied down to E1's real logarithm.
        want = (
            b.Rational(1, 3)
            - x / 2
            + x**2 / 2
            + x**3 * (b.log(x) + b.EulerGamma - b.Rational(11, 6)) / 6
            - x**4 / 24
            + x**5 / 240
        )
        assert series.getO() == b.Order(x**6, x)
        assert (series.removeO() - want).expand() == 0
        return
    assert run(sympy_bela, src) == expected


def _error_functions_module(library):
    return importlib.import_module(
        library.__name__ + ".functions.special.error_functions"
    )


@pytest.mark.parametrize("name", ["erf", "erfc", "erfi", "Si", "Ci", "fresnels"])
@pytest.mark.parametrize("case", ["real", "complex", "symbol"])
@pytest.mark.parametrize("deep", [False, True])
def test_real_to_real_as_real_imag(name, case, deep):
    def run(library):
        arg = {
            "real": library.Symbol("x", real=True),
            "complex": 1 + library.I,
            "symbol": library.Symbol("x"),
        }[case]
        module = _error_functions_module(library)
        value = getattr(module, name)(arg)
        return str(module.real_to_real_as_real_imag(value, deep))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "args,kwargs", [([], {}), ([None], {}), ([None, True, False], {}), ([1], {})]
)
def test_real_to_real_as_real_imag_errors(args, kwargs):
    def run(library):
        try:
            _error_functions_module(library).real_to_real_as_real_imag(*args, **kwargs)
        except (TypeError, AttributeError) as error:
            return type(error).__name__, str(error)
        pytest.fail("invalid receiver accepted")

    assert run(sympy_bela) == run(sympy)

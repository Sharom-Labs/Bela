"""The Laplace transform (``sympy.integrals.laplace``) against SymPy:
results, convergence planes and conditions, ``noconds`` and ``simplify``,
the unevaluated forms, the inverse transform and the helpers."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

from just.fuzzing._fuzz_allow import normalize


def run(module, source):
    ns = public(module)
    laplace = importlib.import_module(module.__name__ + ".integrals.laplace")
    ns.update(public(laplace))
    ns["_laplace_deep_collect"] = laplace._laplace_deep_collect
    ns["_fast_inverse_laplace"] = laplace._fast_inverse_laplace
    ns["_simplifyconds"] = laplace._simplifyconds
    ns["expand_dirac_delta"] = laplace.expand_dirac_delta
    meijerint = importlib.import_module(module.__name__ + ".integrals.meijerint")
    ns["meijerint_inversion"] = meijerint.meijerint_inversion
    for name in ["t", "s", "w", "x", "z"]:
        ns[name] = module.Symbol(name)
    for name in ["a", "b", "c"]:
        ns[name] = module.Symbol(name, positive=True)
    ns["r"] = module.Symbol("r", real=True)
    ns["tr"] = module.Symbol("t", real=True)
    ns["np"] = module.Symbol("np", integer=True, positive=True)
    for name in ["f", "g", "y", "F", "Y"]:
        ns[name] = module.Function(name)
    try:
        value = eval(source, ns)
    except Exception as e:  # noqa: BLE001
        return ("raises", type(e).__name__, str(e))
    return normalize(module.srepr(value))


CASES = [
    # the simple rules
    "laplace_transform(t**4, t, s)",
    "laplace_transform(t**w, t, s)",
    "laplace_transform(a*t + t**2 + t**(S(5)/2), t, s)",
    "laplace_transform(b/(t + a), t, s)",
    "laplace_transform(1/sqrt(t + a), t, s)",
    "laplace_transform((t + a)**(-S(3)/2), t, s)",
    "laplace_transform(1/(a*sqrt(t) + t**(3/2)), t, s)",
    "laplace_transform((t + a)**b, t, s)",
    "laplace_transform(t**5/(t + a), t, s)",
    "laplace_transform(exp(a*(t - b)), t, s)",
    "laplace_transform(t*exp(-a*(t - b)), t, s)",
    "laplace_transform(exp(-a*exp(-t)), t, s)",
    "laplace_transform(exp(-a*exp(t)), t, s)",
    "laplace_transform(t**(S(7)/4)*exp(-8*t)/gamma(S(11)/4), t, s)",
    "laplace_transform(b*exp(-a*t**2), t, s)",
    "laplace_transform(t*exp(-a*t**2), t, s)",
    "laplace_transform(exp(-a/t), t, s)",
    "laplace_transform(sqrt(t)*exp(-a/t), t, s, simplify=True)",
    "laplace_transform(t**4*exp(-2/t), t, s)",
    "laplace_transform(log(t), t, s, simplify=True)",
    "laplace_transform(log(t + a), t, s, simplify=True)",
    "laplace_transform(log(t)/sqrt(t), t, s, simplify=True)",
    "laplace_transform(t**(S(5)/2)*log(t), t, s, simplify=True)",
    "laplace_transform(log(t)**2, t, s, simplify=True)",
    "laplace_transform(Abs(sin(a*t)), t, s)",
    "laplace_transform(sin(a*t)**2/t**2, t, s)",
    "laplace_transform(cos(a*t)*sin(b*t), t, s)",
    "laplace_transform(sinh(a*t)/t, t, s)",
    "laplace_transform(t**(-S(3)/2)*sinh(a*t), t, s)",
    "laplace_transform(t**(S(3)/7)*cosh(a*t), t, s)",
    "laplace_transform(erf(a*t), t, s)",
    "laplace_transform(besselj(2, a*t), t, s, simplify=True)",
    "laplace_transform(t**2*besselj(2, a*t), t, s)",
    "laplace_transform(besselj(0, a*sqrt(t**2 + b*t)), t, s, simplify=True)",
    "laplace_transform(t*besseli(1, a*t), t, s)",
    "laplace_transform(bessely(0, a*t), t, s)",
    "laplace_transform(besselk(0, a*t), t, s)",
    # the program rules: shifts, scaling, trigonometric factors, derivatives
    "laplace_transform(Heaviside(t - 1)*cos(t - 1), t, s)",
    "laplace_transform(a*Heaviside(t + 1)*f(t + 1), t, s)",
    "laplace_transform(a*Heaviside(t - 1)*f(t - 1), t, s)",
    "laplace_transform(Heaviside(-t + a)*g(t), t, s)",
    "laplace_transform(Heaviside(-t - a)*g(t), t, s)",
    "laplace_transform(g(t)*Heaviside(t - w), t, s)",
    "laplace_transform(b*f(t/a), t, s)",
    "laplace_transform(exp(-f(x)*t), t, s)",
    "laplace_transform(exp(-a*t)*f(t), t, s)",
    "laplace_transform(sinh(x + 3), x, s, simplify=True)",
    "laplace_transform(42*sin(w*t + x)**2, t, s)",
    "laplace_transform(sin(a*t)**3*cosh(b*t), t, s)",
    "laplace_transform(sin(a*t)*f(t), t, s, simplify=True)",
    "laplace_transform(sin(a*t + b)**2*f(t), t, s)",
    "laplace_transform(sin(f(t)), t, s)",
    "laplace_transform(sin(a*t)**4, t, s, simplify=True)",
    "laplace_transform(c*exp(-b*t)*cos(a*t), t, s)",
    "laplace_transform(t**2*exp(-t**2), t, s)",
    "laplace_transform((a*t**2 + b*t + c)*f(t), t, s)",
    "laplace_transform(t**np*g(t), t, s)",
    "laplace_transform(diff(f(t), (t, 3)), t, s, noconds=True)",
    "laplace_transform(diff(f(x, t, w), t, 2), t, s)",
    "laplace_transform(a*f(b*t) + g(c*t), t, s, noconds=True)",
    "laplace_transform(f(t)*g(t), t, s, noconds=True)",
    "laplace_transform((exp(2*t) - 1)*exp(-b - t)*Heaviside(t)/2, t, s, noconds=True, simplify=True)",
    "laplace_transform((t - a)**b*exp(-c*(t - a))*Heaviside(t - a), t, s)",
    # DiracDelta, Heaviside, SingularityFunction and Piecewise
    "laplace_transform(DiracDelta(t/42), t, s)",
    "laplace_transform(DiracDelta(t + 42), t, s)",
    "laplace_transform(exp(-t)*(DiracDelta(t) + DiracDelta(t - 42)), t, s, simplify=True)",
    "laplace_transform(f(t)*DiracDelta(b*t - a), t, s)",
    "laplace_transform(f(t)*DiracDelta(b*t + a), t, s)",
    "laplace_transform(DiracDelta(t**2 - 1), t, s)",
    "laplace_transform(DiracDelta(t*(1 - t)), t, s)",
    "laplace_transform((DiracDelta(t) + 1)*(DiracDelta(t - 1) + 1), t, s)",
    "laplace_transform(DiracDelta(-2*t + 2*exp(a)), t, s)",
    "laplace_transform(DiracDelta(t**2), t, s, noconds=True)",
    "laplace_transform((1/(t - 1))*sin(4*pi*(t - 1))*DiracDelta(t - 1)*(Heaviside(t - 1/4) - Heaviside(t - 2)), t, s)",
    "laplace_transform(Heaviside(2*t - 4), t, s)",
    "laplace_transform(Heaviside(-2*t + 4), t, s, simplify=True)",
    "laplace_transform(SingularityFunction(t, a, 1), t, s)",
    "laplace_transform(SingularityFunction(t, a, x), t, s)",
    "laplace_transform(Piecewise((0, t <= 0), (t, t <= 1), (2 - t, t <= 2), (0, True)), t, s)",
    "laplace_transform(Piecewise((exp(t), t <= 0), (1, t <= 1), (exp(-t), True)), t, s)",
    "laplace_transform(a*Piecewise((1, And(t > 1, t <= 3)), (2, True)), t, s)",
    "laplace_transform(Piecewise((0, x <= 0), (1, x <= 1), (0, True)), t, s)",
    "laplace_transform(Piecewise((1, Eq(t, 1)), (2, True)), t, s)",
    # integration, with conditions
    "laplace_transform(b*exp(2*t**2), t, s)",
    "laplace_transform(fresnels(t), t, s, simplify=True)",
    "laplace_transform(fresnelc(t), t, s)",
    "laplace_transform(Ci(x), x, s)",
    "laplace_transform(expint(w, x), x, s, simplify=True)",
    "laplace_transform(expint(2, x), x, s, simplify=True)",
    "laplace_transform(Si(x), x, s, simplify=True)",
    "laplace_transform(Shi(x), x, s, simplify=True)",
    "laplace_transform(besselj(w, x), x, s)",
    # the transform objects and noconds
    "(2*LaplaceTransform(exp(t), t, s) - 1).doit()",
    "LaplaceTransform(exp(t), t, s).doit(noconds=False)",
    "laplace_transform(exp(t), t, s, noconds=True)",
    "laplace_transform(Matrix([[exp(t), t*exp(-t)], [t*exp(-t), exp(t)]]), t, s, legacy_matrix=False)",
    "laplace_transform(Matrix([[exp(t), t*exp(-t)]]), t, s, noconds=True)",
    "LaplaceTransform(f(t), t, s)*exp(-s)",
    "str(LaplaceTransform(f(t), t, s)*exp(-s))",
    # helpers
    "_laplace_deep_collect(exp((t + a)*(t + b)) + besselj(2, exp((t + a)*(t + b) - t**2)), t)",
    "laplace_correspondence(laplace_transform(diff(y(t), t, 1) + g(t), t, s, noconds=True), {y: Y})",
    "laplace_initial_conds(laplace_correspondence(laplace_transform(diff(y(t), t, 3), t, s, noconds=True), {y: Y}), t, {y: [2, 4, 8, 16, 32]})",
    "laplace_correspondence(inverse_laplace_transform(Y(s), s, t), {y: Y})",
    # the inverse transform
    "inverse_laplace_transform(2, s, tr)",
    "inverse_laplace_transform(1/s**w, s, tr)",
    "inverse_laplace_transform(b*s/(s + a)**2, s, tr)",
    "inverse_laplace_transform(c/((s + a)*(s + b)), s, tr, simplify=True)",
    "inverse_laplace_transform(1/(s*(a + s)**3), s, tr, simplify=True)",
    "inverse_laplace_transform(1/(s*(a + s)**w), s, tr)",
    "inverse_laplace_transform((s - a)**(-b), s, tr)",
    "inverse_laplace_transform(1 - 1/(s**2 + 1), s, tr)",
    "inverse_laplace_transform(b*s/(b**2 + (a + s)**2), s, tr)",
    "inverse_laplace_transform((b*s**2 + c)/(a**2 + s**2)**2, s, tr, simplify=True)",
    "inverse_laplace_transform(b/(s**2 - a**2), s, tr)",
    "inverse_laplace_transform(b*s/(s**2 - a**2), s, tr, simplify=True)",
    "inverse_laplace_transform((s + 8)/((s + 2)*(s**2 + 2*s + 10)), s, tr, simplify=True)",
    "inverse_laplace_transform(1/(a*s**2 + b*s + c), s, tr)",
    "inverse_laplace_transform(1/sqrt(s)/(b*s - a), s, tr)",
    "inverse_laplace_transform(1/sqrt(r*s)/(c*s - a)/s, s, tr)",
    "inverse_laplace_transform(1/(sqrt(c*s) + a), s, tr)",
    "inverse_laplace_transform((a - b)*sqrt(s)/(sqrt(s) + sqrt(a))/(s - b), s, tr)",
    "inverse_laplace_transform(a**2/(sqrt(s) + a)/s**(S(3)/2), s, tr)",
    "inverse_laplace_transform(1/(sqrt(s) + sqrt(a))**2/s, s, tr)",
    "inverse_laplace_transform(sqrt(s)/(sqrt(s) + a)**3, s, tr)",
    "inverse_laplace_transform(3/(sqrt(s) + a)**4, s, tr)",
    "inverse_laplace_transform((sqrt(s) - a)**3/(s*(sqrt(s) + a)**3), s, tr)",
    "inverse_laplace_transform(sqrt(s + a)/(s + b), s, tr)",
    "inverse_laplace_transform(1/sqrt(s**2 - a**2), s, tr)",
    "inverse_laplace_transform((s**2*exp(2*s) + 4*exp(s) - 4)*exp(-2*s)/(s*(s**2 + 1)), s, tr)",
    "inverse_laplace_transform(exp(-a*s)*F(s), s, tr)",
    "inverse_laplace_transform(r*F(s - a), s, tr)",
    "inverse_laplace_transform(diff(F(s), s, 3), s, tr)",
    "inverse_laplace_transform(exp(-a*s)/(b + s), s, t)",
    "inverse_laplace_transform(exp(-a*s)/sqrt(s**2 + 1), s, t)",
    "inverse_laplace_transform(1/(s*sqrt(s + 1)), s, t)",
    "inverse_laplace_transform(s**42*f(s), s, t)",
    "inverse_laplace_transform(1 + 2*s + 3*s**2 + 5*s**3, s, t)",
    "inverse_laplace_transform(2*exp(3*s) - 5*exp(-7*s), s, t)",
    "inverse_laplace_transform(exp(r*s), s, t, noconds=False)",
    "inverse_laplace_transform(s**2*(f(s) + 1/(a**2 + s**2)), s, t)",
    "inverse_laplace_transform(f(w), w, t, plane=0)",
    "inverse_laplace_transform((s*eye(2) - Matrix([[1, 0], [0, 2]])).inv(), s, t)",
    "inverse_laplace_transform(1/sqrt(a*s**2 - b), s, t)",
    # the inverse transform by integration (inverse Mellin, meijerint_inversion)
    "inverse_laplace_transform(cos(s), s, t)",
    "inverse_laplace_transform(-log(1 + s**2)/2/s, s, t)",
    "inverse_laplace_transform(log(s + 1)/s, s, x, simplify=True)",
    "inverse_laplace_transform((s - log(s + 1))/s**2, s, x, simplify=True)",
    "inverse_laplace_transform(a**b*(s + sqrt(s**2 - a**2))**(-b)/sqrt(s**2 - a**2), s, t)",
    "inverse_laplace_transform(a**b*(s + sqrt(s**2 + a**2))**(-b)/sqrt(s**2 + a**2), s, t, simplify=True)",
    "inverse_laplace_transform(exp(I*s), s, t, noconds=False)",
    "meijerint_inversion(1/s, s, t)",
    "meijerint_inversion(sqrt(pi/a)*exp(-2*sqrt(a)*sqrt(s)), s, t)",
    "meijerint_inversion(sqrt(pi/r)*exp(-2*sqrt(r)*sqrt(s)), s, t)",
    "meijerint_inversion(exp(r*s), s, t)",
    "meijerint_inversion(exp(-s**2), s, t)",
    "meijerint_inversion(sqrt(s)/sqrt(1 + s**2), s, t)",
    "meijerint_inversion(exp(-a*s)/s**2, s, t)",
    "meijerint_inversion(2**(-s)*gamma(s), s, t)",
    # the condition simplification and expand_dirac_delta
    "_simplifyconds(abs(x**2) < 1, x, 1)",
    "_simplifyconds(abs(x**2) < 1, x, 0)",
    "_simplifyconds(abs(1/x**2) < 1, x, 1)",
    "_simplifyconds(S(1) < abs(1/x), x, 1)",
    "_simplifyconds(Ne(1, x**3), x, 2)",
    "_simplifyconds(Ne(1, x**3), x, 0)",
    "expand_dirac_delta(3*DiracDelta(t) + a*DiracDelta(t - 1) + 5 + 2*DiracDelta(t))",
    # the fast inverse transform of the control plots
    "_fast_inverse_laplace(3/(2*s + 1)**3 + 1/s, s, t)",
    "_fast_inverse_laplace(apart(s/(s**3 + s + 1), s, full=True), s, t)",
    "_fast_inverse_laplace(1/((s + 1)*(s + 2)), s, t)",
]


TABLE_CORRECTIONS = {
    "laplace_transform((t + a)**b, t, s)": (
        "(s**(-b - 1)*exp(-a*s)*uppergamma(b + 1, a*s), S.Zero, S.true)",
        "(s**(-b - 1)*exp(a*s)*uppergamma(b + 1, a*s), S.Zero, S.true)",
    ),
    "laplace_transform(1/(a*sqrt(t) + t**(3/2)), t, s)": (
        "(pi*sqrt(a)*exp(a*s)*erfc(sqrt(a)*sqrt(s)), S.Zero, S.true)",
        "(pi/sqrt(a)*exp(a*s)*erfc(sqrt(a)*sqrt(s)), S.Zero, S.true)",
    ),
    "laplace_transform(t**5/(t + a), t, s)": (
        "(120*a**5*uppergamma(-5, a*s), S.Zero, S.true)",
        "(120*a**5*exp(a*s)*uppergamma(-5, a*s), S.Zero, S.true)",
    ),
    "laplace_transform(b/(t + a), t, s)": (
        "(-b*exp(-a*s)*Ei(-a*s), S.Zero, S.true)",
        "(b*exp(a*s)*expint(1, a*s), S.Zero, S.true)",
    ),
    "laplace_transform(t*exp(-a*t**2), t, s)": (
        "(1/(2*a) - s*erfc(s/(2*sqrt(a)))/(4*sqrt(pi)*a**(S(3)/2)), S.Zero, S.true)",
        "(1/(2*a) - sqrt(pi)*s*exp(s**2/(4*a))*erfc(s/(2*sqrt(a)))/(4*a**(S(3)/2)), S.Zero, S.true)",
    ),
    "laplace_transform(log(t + a), t, s, simplify=True)": (
        "((s*log(a) - exp(s/a)*Ei(-s/a))/s**2, S.Zero, S.true)",
        "((exp(a*s)*expint(1, a*s) + log(a))/s, S.Zero, S.true)",
    ),
    "laplace_transform(besselj(0, a*sqrt(t**2 + b*t)), t, s, simplify=True)": (
        "(exp(b*(s - sqrt(a**2 + s**2)))/sqrt(a**2 + s**2), S.Zero, S.true)",
        "(exp(b*(s - sqrt(a**2 + s**2))/2)/sqrt(a**2 + s**2), S.Zero, S.true)",
    ),
    "laplace_transform(DiracDelta(t*(1 - t)), t, s)": (
        "(1 - exp(-s), -oo, S.true)",
        "(1 + exp(-s), -oo, S.true)",
    ),
    "inverse_laplace_transform(1/sqrt(r*s)/(c*s - a)/s, s, tr)": (
        "(-2*c*sqrt(tr)/(sqrt(pi)*a) + c**(S(3)/2)*exp(a*tr/c)*erf(sqrt(a)*sqrt(tr)/sqrt(c))/a**(S(3)/2))*Heaviside(tr)/(c*sqrt(r))",
        "InverseLaplaceTransform(1/sqrt(r*s)/(c*s - a)/s, s, tr, None)",
    ),
    "inverse_laplace_transform((a - b)*sqrt(s)/(sqrt(s) + sqrt(a))/(s - b), s, tr)": (
        "(sqrt(a)*sqrt(b)*exp(b*tr)*erfc(sqrt(b)*sqrt(tr)) + a*exp(a*tr)*erfc(sqrt(a)*sqrt(tr)) - b*exp(b*tr))*Heaviside(tr)",
        "(sqrt(a)*sqrt(b)*exp(b*tr)*erf(sqrt(b)*sqrt(tr)) + a*exp(a*tr)*erfc(sqrt(a)*sqrt(tr)) - b*exp(b*tr))*Heaviside(tr)",
    ),
    "inverse_laplace_transform(3/(sqrt(s) + a)**4, s, tr)": (
        "(-2*a**3*tr**(S(5)/2)*(2*a**2*tr + 5)/sqrt(pi)/3 + tr*(4*a**4*tr**2 + 12*a**2*tr + 3)*exp(a**2*tr)*erfc(a*sqrt(tr))/3)*Heaviside(tr)*3",
        "(-2*a*tr**(S(3)/2)*(2*a**2*tr + 5)/(3*sqrt(pi)) + tr*(4*a**4*tr**2 + 12*a**2*tr + 3)*exp(a**2*tr)*erfc(a*sqrt(tr))/3)*Heaviside(tr)*3",
    ),
}


@pytest.mark.parametrize("source", CASES)
def test_laplace_same_as_sympy(source, sympy_reference):
    if source == "inverse_laplace_transform(r*F(s - a), s, tr)":
        # PR #30888: the 1.14 reference has the opposite frequency-shift sign.
        s = sympy_bela.Symbol("s")
        t, r = sympy_bela.symbols("t r", real=True)
        a = sympy_bela.Symbol("a", positive=True)
        F = sympy_bela.Function("F")
        expected = normalize(
            sympy_bela.srepr(
                r * sympy_bela.exp(a * t) * sympy_bela.InverseLaplaceTransform(F(s), s, t, None)
            )
        )
    elif source in TABLE_CORRECTIONS:
        # Keep each input and check the erroneous 1.14 value before adopting
        # a result independently certified by quadrature and/or exact moments.
        before, after = TABLE_CORRECTIONS[source]
        assert run(sympy, source) == run(sympy, before)
        expected = run(sympy, after)
    else:
        expected = sympy_reference.expected_value(
            ("test_laplace_same_as_sympy", source), lambda: run(sympy, source)
        )
    assert run(sympy_bela, source) == expected, source


@pytest.mark.parametrize("module", [sympy, sympy_bela])
@pytest.mark.parametrize("ctor", ["MutableDenseMatrix", "ImmutableDenseMatrix"])
def test_matrix_laplace_return_protocol_after_cache_clear(module, ctor):
    clear_cache = importlib.import_module(module.__name__ + ".core.cache").clear_cache
    exceptions = importlib.import_module(module.__name__ + ".utilities.exceptions")
    t, s = module.symbols("t s")
    Matrix = getattr(module, ctor)
    matrix = Matrix(
        [[module.exp(t), t * module.exp(-t)], [t * module.exp(-t), module.exp(t)]]
    )
    expected = Matrix([[1 / (s - 1), (s + 1) ** -2], [(s + 1) ** -2, 1 / (s - 1)]])
    with exceptions.ignore_warnings(exceptions.SymPyDeprecationWarning):
        legacy = Matrix(
            [
                [(1 / (s - 1), 1, True), ((s + 1) ** -2, -1, True)],
                [((s + 1) ** -2, -1, True), (1 / (s - 1), 1, True)],
            ]
        )
    for _ in range(2):
        clear_cache()
        with pytest.warns(exceptions.SymPyDeprecationWarning):
            result = module.laplace_transform(matrix, t, s)
        assert result == legacy
        assert type(result) is Matrix
        assert module.laplace_transform(matrix, t, s, legacy_matrix=False) == (
            expected,
            1,
            module.S.true,
        )
        for legacy_matrix in (True, False):
            assert (
                module.laplace_transform(
                    matrix, t, s, legacy_matrix=legacy_matrix, noconds=True
                )
                == expected
            )


@pytest.mark.parametrize("real", [False, True])
def test_shifted_delta_transform_keeps_the_support_condition(real):
    t, s = sympy_bela.symbols("t s")
    a = sympy_bela.Symbol("a", **({"real": True} if real else {}))
    result = sympy_bela.laplace_transform(sympy_bela.DiracDelta(t - a), t, s, noconds=True)
    for center, expected in [(-2, 0), (0, 1), (2, sympy_bela.exp(-2 * s))]:
        assert result.subs(a, center).doit(noconds=True) == expected

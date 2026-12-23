"""Actual legacy validation, not field cancellation of nonfinite values."""

import pytest
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from sympy_bela.sympy.polys.polyerrors import CoercionFailed

CASES = [
    *[
        (f"integrate({fn}({inf}/x),x)", RecursionError)
        for fn in ["sin", "cos", "exp", "exp_polar"]
        for inf in ["oo", "-oo"]
    ],
    *[
        (f"integrate({p},x)", RecursionError)
        for p in [
            "besseli(0,oo/x)",
            "binomial(zeta(1)/x,x)",
            "chebyshevt(zoo,1/x)",
            "x**(zoo/x)",
            "sinh(log(0,x))",
        ]
    ],
    *[
        (f"integrate(log(x**Rational(1,3),x*zoo),x{options})", RecursionError)
        for options in ["", ",risch=False", ",heurisch=True"]
    ],
    *[
        (f"apart({p},x)", CoercionFailed)
        for p in [
            "x*x/(1-oo*x)",
            "x*x/(1+oo*x)",
            "x*x/(1+x*Symbol('y')*-oo)",
            "x**2/(1+x*Symbol('y')*-oo)+x",
        ]
    ],
    ("integrate(log(x+Symbol('r',real=True)*oo),x)", ValueError),
    (
        "integrate(log(((Float('-2.5',5)*o*x)/log(Integer(1)))+((Integer(1)/k)*x**2)),x)",
        TypeError,
    ),
]

NAN_COEFFICIENT_CASE = CASES[-1][0]


def engines(request):
    # The exception kinds below are pinned against SymPy 1.14. The finite
    # cases have exact residuals as their oracle. Recheck against the upstream
    # engine explicitly, not in every gate (its recursion alone takes seconds).
    if request.config.getoption("--reference-mode") != "cached":
        import sympy

        yield sympy
    yield sympy_bela


@pytest.mark.parametrize("source,error", CASES)
def test_all_original_nonfinite_validation_families(source, error, request):
    for module in engines(request):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            o=module.Symbol("o", odd=True),
            k=module.Symbol("k", integer=True),
        )
        # Independent engines expose independent custom exception classes.
        if module is not sympy_bela and error is CoercionFailed:
            from sympy.polys.polyerrors import CoercionFailed as ReferenceCoercionFailed

            expected = ReferenceCoercionFailed
        else:
            expected = error
        if module is sympy_bela and source == NAN_COEFFICIENT_CASE:
            # docs/known-differences/
            # manualintegrates-trig-substitution-compares-non-real-coefficients-with-0.md
            assert eval(source, ns) is module.nan
            continue
        with pytest.raises(expected):
            eval(source, ns)


@pytest.mark.parametrize("source", ["sin(2/x)", "cos(2/x)", "exp(2/x)", "log(x+2)"])
def test_finite_neighbors_have_actual_differential_certificates(source, request):
    for module in engines(request):
        x = module.Symbol("x")
        ns = public(module)
        ns["x"] = x
        expression = eval(source, ns)
        primitive = module.integrate(expression, x)
        assert not primitive.has(module.Integral)
        assert module.simplify(primitive.diff(x) - expression) == 0


@pytest.mark.parametrize("source", ["x*x/(1-2*x)", "x*x/(1+2*x)", "x**2/(1-2*x*y)+x"])
def test_finite_partial_fractions_have_rational_residual_certificates(source, request):
    for module in engines(request):
        ns = public(module)
        x, y = module.symbols("x y")
        ns.update(x=x, y=y)
        expression = eval(source, ns)
        assert module.cancel(module.apart(expression, x) - expression) == 0


def test_opaque_dependent_coefficients_and_correct_ex_inference_are_preserved(request):
    for module in engines(request):
        x, a = module.symbols("x a")
        opaque = (module.oo + a + module.sin(a)) * x + 1
        assert str(module.Poly(opaque, x).domain) == "EX"
    # The compatibility pass must not undo the adopted constructor policy.
    for coefficient in [sympy_bela.oo, sympy_bela.zoo, sympy_bela.nan, sympy_bela.oo * sympy_bela.Symbol("a")]:
        assert str(sympy_bela.construct_domain([coefficient])[0]) == "EX"

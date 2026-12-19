"""ODE and PDE solvers compared with SymPy (live with --reference-mode=live): the solutions'
structure (srepr), the hint tuples and the helpers."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from ode_factorable_adoptions import LOCAL_EXPECTATIONS


def namespace(m):
    ns = {
        k: getattr(m, k)
        for k in (
            "dsolve",
            "classify_ode",
            "checkodesol",
            "homogeneous_order",
            "pdsolve",
            "classify_pde",
            "Eq",
            "exp",
            "sin",
            "cos",
            "tan",
            "log",
            "sqrt",
            "Rational",
            "Derivative",
            "S",
        )
    }
    x, y, t, a, b = m.symbols("x y t a b")
    ns.update(x=x, y=y, t=t, a=a, b=b)
    ns.update(f=m.Function("f"), g=m.Function("g"), u=m.Function("u"))
    ns["ode"] = m.solvers.ode.ode
    ns["systems"] = m.solvers.ode.systems
    ns["riccati"] = m.solvers.ode.riccati
    ns["lie"] = m.solvers.ode.lie_group
    return ns


def structure(m, value):
    if isinstance(value, dict):
        return ("dict", sorted((str(k), structure(m, v)) for k, v in value.items()))
    if isinstance(value, (list, tuple, set)):
        items = [structure(m, x) for x in value]
        if isinstance(value, set):
            items.sort()
        return (type(value).__name__, items)
    if isinstance(value, (bool, int, str)) or value is None:
        return value
    return m.srepr(value)


CASES = [
    # first order
    "dsolve(f(x).diff(x) - f(x), f(x))",
    "dsolve(f(x).diff(x) + x*f(x), f(x))",
    "dsolve(x*f(x).diff(x) + f(x) - x**2, f(x))",
    "dsolve(f(x).diff(x) - f(x)**2, f(x), hint='Bernoulli')",
    "dsolve(f(x).diff(x) - (x + f(x))/x, f(x), hint='1st_linear_Integral')",
    "dsolve(sin(x)*cos(f(x)) + cos(x)*sin(f(x))*f(x).diff(x), f(x), hint='1st_exact')",
    "dsolve(f(x).diff(x) - (f(x) - x)/(f(x) + x), f(x), hint='1st_homogeneous_coeff_best')",
    "dsolve((f(x) - 2)*f(x).diff(x), f(x))",
    "dsolve(f(x).diff(x)**2 - 1, f(x))",
    "dsolve(2*f(x).diff(x) + f(x)**2 - f(x)/x + 3/x**2, f(x), hint='Riccati_special_minus2')",
    "dsolve(f(x).diff(x) + f(x)**2 - 2, f(x), hint='1st_rational_riccati')",
    "dsolve(f(x).diff(x) - x**2*f(x), f(x), hint='lie_group')",
    "dsolve(f(x).diff(x) - 1/f(x)**2, hint='best')",
    # second and higher order
    "dsolve(f(x).diff(x, 2) + 9*f(x), f(x))",
    "dsolve(f(x).diff(x, 2) - 3*f(x).diff(x) + 2*f(x) - exp(x), f(x))",
    "dsolve(f(x).diff(x, 2) + f(x) - sin(x), f(x), hint='nth_linear_constant_coeff_variation_of_parameters')",
    "dsolve(x**2*f(x).diff(x, 2) + x*f(x).diff(x) - f(x), f(x))",
    "dsolve(f(x).diff(x, 2) - x*f(x), f(x))",
    "dsolve(x**2*f(x).diff(x, 2) + x*f(x).diff(x) + (x**2 - 4)*f(x), f(x))",
    "dsolve(f(x).diff(x, 3) + f(x).diff(x, 2), f(x))",
    "dsolve(f(x).diff(x, 2) + 2*f(x).diff(x)**2/(1 - f(x)), f(x), hint='Liouville')",
    "dsolve(x*(x - 1)*f(x).diff(x, 2) + (S(3)/2 - 2*x)*f(x).diff(x) + 2*f(x), f(x))",
    # Ordinary series is checked by residual in test_ordinary_jet_residual.py.
    "dsolve(f(x).diff(x) - f(x), f(x), ics={f(0): 2})",
    "dsolve(f(x), f(x))",
    # classification
    "classify_ode(f(x).diff(x) - f(x), f(x))",
    "classify_ode(f(x).diff(x, 2) + 3*f(x).diff(x) + 2*f(x) - 4)",
    "classify_ode(f(x).diff(x) - exp(f(x) - x), f(x))",
    # helpers
    "checkodesol(f(x).diff(x) - f(x), Eq(f(x), a*exp(x)))",
    "checkodesol(f(x).diff(x, 2) + f(x), Eq(f(x), sin(x) + cos(x)))",
    "homogeneous_order(x**2 + x*y, x, y)",
    "homogeneous_order(sqrt(x**2 + y**2) + x, x, y)",
    "ode.constantsimp(Eq(f(x), 2*a*x + exp(a + 3)), {a})",
    "ode.constant_renumber(a*x + b*y, variables=[x, y])",
    "lie.infinitesimals(f(x).diff(x) - x*f(x), f(x))",
    "riccati.match_riccati(f(x).diff(x) - x**2 - x*f(x) - x*f(x)**2, f, x)",
    # systems
    "dsolve([Eq(f(t).diff(t), f(t) + g(t)), Eq(g(t).diff(t), f(t) - g(t))])",
    "dsolve([Eq(f(t).diff(t), 2*f(t)), Eq(g(t).diff(t), f(t))])",
    "dsolve([Eq(f(t).diff(t), t*f(t)), Eq(g(t).diff(t), f(t) + t)])",
    "systems.canonical_odes([Eq(f(t).diff(t), g(t)), Eq(g(t).diff(t), f(t))], [f(t), g(t)], t)",
    # PDEs
    "pdsolve(2*u(x, y).diff(x) + 3*u(x, y).diff(y) + u(x, y))",
    "pdsolve(u(x, y).diff(x) + u(x, y).diff(y) + u(x, y) - exp(x + y))",
    "classify_pde(u(x, y).diff(x) + x*u(x, y).diff(y))",
]


@pytest.mark.parametrize("source", CASES)
def test_live(source, sympy_reference):
    expected = sympy_reference.expected(
        source, lambda: repr(structure(sympy, eval(source, namespace(sympy))))
    )
    if source in LOCAL_EXPECTATIONS:
        # Master #27686 changes only genuine factor reductions/default hints.
        old, master = LOCAL_EXPECTATIONS[source]
        assert expected == old
        expected = master
    actual = sympy_reference.measure(
        "sympy_bela", source, lambda: repr(structure(sympy_bela, eval(source, namespace(sympy_bela))))
    )
    assert actual == expected


@pytest.mark.parametrize(
    "source",
    [
        "dsolve(f(x).diff(x), f(y))",
        "dsolve(f(x).diff(x), hint='notarealhint')",
        "dsolve(f(x).diff(x) - f(x), hint='Liouville')",
    ],
)
def test_live_errors(source):
    errors = []
    for m in (sympy, sympy_bela):
        with pytest.raises(Exception) as info:
            eval(source, namespace(m))
        errors.append((type(info.value).__name__, str(info.value)))
    assert errors[1] == errors[0]

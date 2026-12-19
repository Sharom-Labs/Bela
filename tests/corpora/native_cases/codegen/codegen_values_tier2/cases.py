"""Optimization values on owned receivers with real source class methods."""

from _native_case_types import RO, C, E


def sum_approx(bounds, reltol):
    return RO("types.SimpleNamespace", bounds=bounds, reltol=reltol)


def series_approx(bounds, reltol, max_order=4, n_point_checks=4, prec=2):
    return RO(
        "types.SimpleNamespace",
        bounds=bounds,
        reltol=reltol,
        max_order=max_order,
        n_point_checks=n_point_checks,
        _prec=prec,
    )


def rewrite(opportunistic=True, func="exp", replacement="codegen.cfunctions.expm1"):
    return RO(
        "sympy.codegen.rewriting.FuncMinusOneOptim",
        func=C(func),
        func_m_1=C(replacement),
        opportunistic=opportunistic,
    )


CASES = [
    ("SumApprox.value", [sum_approx(bounds, tolerance), E(expr)], {})
    for bounds, tolerance, expr in (
        ({}, 0.01, "x+y"),
        ({E("x"): (1, 2), E("y"): (1000, 2000)}, 0.01, "x+y"),
        ({E("x"): (-1, 1), E("y"): (-2, 2)}, 0.01, "x+y"),
        ({E("x"): (1, 2)}, 0.01, "1000+x"),
        ({E("x"): (1, 2)}, 0.01, "1000+exp(x)"),
        ({E("x"): (1, 2)}, 0.01, "1000+1/x"),
        ({E("x"): (-10, 10)}, 0.01, "1000+sin(x)"),
    )
]
CASES += [
    ("SeriesApprox.value", [series_approx(bounds, tolerance, order), E(expr)], {})
    for bounds, tolerance, order, expr in (
        ({}, 0.01, 4, "sin(x)"),
        ({E("x"): (-0.1, 0.1)}, 0.01, 4, "sin(x+y)"),
        ({E("x"): (-0.1, 0.1)}, 0.01, -1, "sin(x)"),
        ({E("x"): (-0.1, 0.1)}, 0.01, 4, "sin(x)"),
        ({E("x"): (-0.1, 0.1)}, 1e-8, 4, "sin(x)"),
        ({E("x"): (-0.1, 0.1)}, 0.01, 4, "exp(x)"),
        ({E("x"): (1, 2)}, 0.01, 4, "exp(x)"),
    )
]
CASES += [
    ("FuncMinusOneOptim.replace_in_Add", [rewrite(opportunistic), E(expr)], {})
    for opportunistic, expr in (
        (True, "exp(x)-1"),
        (False, "exp(x)-1"),
        (True, "2*exp(x)-1"),
        (False, "2*exp(x)-1"),
        (True, "x+exp(x)"),
        (True, "exp(x)+exp(y)-2"),
    )
]
CASES += [
    (
        "FuncMinusOneOptim.replace_in_Add",
        [rewrite(True, "cos", "codegen.scipy_nodes.cosm1"), E("cos(x)-1")],
        {},
    ),
    (
        "FuncMinusOneOptim.replace_in_Add",
        [rewrite(True, "Pow", "codegen.scipy_nodes.powm1"), E("x**y-1")],
        {},
    ),
    (
        "SeriesApprox.value",
        [series_approx({E("x"): (-0.1, 0.1)}, 0.01, n_point_checks=1), E("exp(x)")],
        {},
    ),
    (
        "SeriesApprox.value",
        [series_approx({E("x"): (-0.1, 0.1)}, 0.01, n_point_checks=0), E("exp(x)")],
        {},
    ),
]

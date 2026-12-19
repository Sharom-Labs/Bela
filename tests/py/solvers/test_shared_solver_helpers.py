"""Exact shared signatures and consumption of replacement-constant streams."""

import importlib
import inspect
import itertools

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize(
    "path",
    [
        "decompogen.decompogen",
        "decompogen.compogen",
        "recurr.rsolve_poly",
        "recurr.rsolve_ratio",
        "recurr.rsolve_hyper",
        "inequalities.solve_poly_inequality",
        "inequalities.solve_poly_inequalities",
        "inequalities.solve_rational_inequalities",
        "inequalities.reduce_rational_inequalities",
        "inequalities.reduce_abs_inequality",
        "inequalities.reduce_abs_inequalities",
        "inequalities.solve_univariate_inequality",
        "inequalities.reduce_inequalities",
        "solveset.invert_real",
        "solveset.linear_eq_to_matrix",
        "solveset.domain_check",
        "solveset.linear_coeffs",
        "solveset.solvify",
        "solveset.solve_decomposition",
        "ode.ode.constant_renumber",
        "ode.ode.constantsimp",
        "ode.ode.homogeneous_order",
        "deutils.ode_order",
        "ode.ode.ode_sol_simplicity",
        "ode.subscheck.sub_func_doit",
        "solvers.solve_linear",
        "solvers.denoms",
        "solvers.unrad",
        "solvers.nsolve",
        "ode.ode.get_numbered_constants",
        "ode.ode.checkinfsol",
        "ode.lie_group.infinitesimals",
        "pde.pdsolve",
        "pde.classify_pde",
        "diophantine.diophantine.classify_diop",
        "polysys.solve_biquadratic",
    ],
)
def test_signature(path):
    home, name = path.rsplit(".", 1)

    def shape(package):
        obj = getattr(importlib.import_module(f"{package}.solvers.{home}"), name)
        return [
            (p.name, p.kind, str(p.default))
            for p in inspect.signature(obj).parameters.values()
        ]

    assert shape("sympy_bela") == shape("sympy")


@pytest.mark.parametrize("variables", [None, ("x",)])
def test_constant_stream_is_lazy(variables):
    def run(package):
        lib = import_compat(package)
        fn = importlib.import_module(f"{package}.solvers.ode.ode").constant_renumber
        x, c2, c3 = lib.symbols("x C2 C3")
        names = (lib.Symbol(f"K{i}") for i in itertools.count())
        out = fn(
            c2 * x + c3,
            variables=None if variables is None else [x],
            newconstants=names,
        )
        return str(out), str(next(names))

    assert run("sympy_bela") == run("sympy")

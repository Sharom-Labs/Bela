"""Shared system solver signatures, literal defaults and ODE constants."""

import importlib
import inspect

import pytest
from compat_imports import import_compat

PATHS = [
    "solvers.det_perm",
    "solvers.det_minor",
    "solvers.det_quick",
    "solvers.inv_quick",
    "solvers.solve_linear_system",
    "solvers.minsolve_linear_system",
    "solvers.solve_linear_system_LU",
    "solvers.solve_undetermined_coeffs",
    "ode.systems.matrix_exp",
    "ode.systems.matrix_exp_jordan_form",
    "ode.systems.linodesolve_type",
    "ode.systems.linodesolve",
    "ode.systems.linear_ode_to_matrix",
    "ode.systems.canonical_odes",
    "ode.systems.dsolve_system",
    "diophantine.diophantine.diophantine",
    "diophantine.diophantine.diop_solve",
]


@pytest.mark.parametrize("path", PATHS)
def test_signature(path):
    home, name = path.rsplit(".", 1)
    fs = [
        getattr(importlib.import_module(f"{p}.solvers.{home}"), name)
        for p in ("sympy_bela", "sympy")
    ]

    def shape(f):
        return [
            (p.name, p.kind, str(p.default))
            for p in inspect.signature(f).parameters.values()
        ]

    assert shape(fs[0]) == shape(fs[1])


@pytest.mark.parametrize("name", ["diophantine", "diop_solve"])
def test_parameter_default_is_integer_symbol(name):
    f = getattr(
        importlib.import_module("sympy_bela.sympy.solvers.diophantine.diophantine"), name
    )
    parameter = inspect.signature(f).parameters["param"].default
    assert parameter.name == "t"
    assert parameter.is_integer is True


@pytest.mark.parametrize("package", ["sympy_bela", "sympy"])
def test_unnamed_constants_retain_identity_and_solve_system(package):
    s = import_compat(package)
    fn = importlib.import_module(f"{package}.solvers.ode.systems").linodesolve
    t = s.Symbol("t")
    a = s.Matrix([[1, 1], [0, 1]])
    result = s.Matrix(fn(a, t))
    constants = set().union(*(e.free_symbols for e in result)) - {t}
    assert len(constants) == 2
    assert all(isinstance(c, s.Dummy) for c in constants)
    residual = result.diff(t) - a * result
    assert all(s.simplify(e) == 0 for e in residual)

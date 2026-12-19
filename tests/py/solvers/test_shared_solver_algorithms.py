"""Shared solver builtins, signatures and numeric Laurent keys."""

import importlib
import inspect

import pytest

PATHS = [
    "ode.riccati.construct_c",
    "ode.riccati.construct_c_case_1",
    "ode.riccati.construct_c_case_2",
    "ode.riccati.construct_d",
    "ode.riccati.construct_d_case_4",
    "ode.riccati.construct_d_case_5",
    "ode.riccati.construct_d_case_6",
    "ode.riccati.inverse_transform_poly",
    "ode.riccati.limit_at_inf",
    "ode.riccati.rational_laurent_series",
    "ode.riccati.riccati_inverse_normal",
    "ode.riccati.riccati_normal",
    "ode.riccati.solve_riccati",
    "ode.riccati.val_at_inf",
    "polysys.factor_system",
    "polysys.factor_system_bool",
    "polysys.factor_system_cond",
    "polysys.factor_system_poly",
    "polysys.solve_poly_system",
    "polysys.solve_triangulated",
]


@pytest.mark.parametrize("path", PATHS)
def test_shared_signature(path):
    home, name = path.rsplit(".", 1)
    functions = [
        getattr(importlib.import_module(f"{package}.solvers.{home}"), name)
        for package in ("sympy_bela", "sympy")
    ]

    def shape(f):
        return [
            (p.name, p.kind, str(p.default))
            for p in inspect.signature(f).parameters.values()
        ]

    assert shape(functions[0]) == shape(functions[1])


@pytest.mark.parametrize(
    "name,args",
    [("construct_d_case_4", ({4: 1}, 2)), ("construct_d_case_5", ({0: 1},))],
)
def test_missing_laurent_coefficient_is_integer_key(name, args):
    errors = []
    for package in ("sympy_bela", "sympy"):
        f = getattr(importlib.import_module(f"{package}.solvers.ode.riccati"), name)
        with pytest.raises(KeyError) as exc:
            f(*args)
        errors.append(exc.value.args)
    assert errors[0] == errors[1]
    assert isinstance(errors[0][0], int)

"""Native model builders with live oracle matrices and option semantics."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "model", ["multi_mass_spring_damper", "n_link_pendulum_on_cart"]
)
@pytest.mark.parametrize("n", [1, 2])
@pytest.mark.parametrize(
    "flags", [(False, False), (True, False), (False, True), (True, True), (1, 1)]
)
def test_model_oracle(model, n, flags):
    def run(M):
        models = importlib.import_module(M.__name__ + ".physics.mechanics.models")
        km = getattr(models, model)(n, *flags)
        values = [
            km.q,
            km.u,
            km.mass_matrix,
            km.forcing,
            km.mass_matrix_full,
            km.forcing_full,
        ]
        if n == 1:
            values.append(km.rhs())
        return (
            [(M.srepr(v), str(v)) for v in values],
            {M.srepr(k): M.srepr(v) for k, v in km.kindiffdict().items()},
            [str(b) for b in km.bodies],
        )

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "model", ["multi_mass_spring_damper", "n_link_pendulum_on_cart"]
)
@pytest.mark.parametrize("n", [0, -1, 1.5, False, True])
def test_model_boundary_inputs(model, n):
    def run(M):
        models = importlib.import_module(M.__name__ + ".physics.mechanics.models")
        try:
            km = getattr(models, model)(n)
        except (ValueError, TypeError, IndexError, NotImplementedError) as error:
            text = str(error)
            # The overlap diagnostic renders a Python set of dynamic symbols;
            # its member order is hash-dependent, not an ordered API result.
            if text.startswith("{") and "} " in text:
                members, suffix = text[1:].split("} ", 1)
                return type(error).__name__, sorted(members.split(", ")), suffix
            return type(error).__name__, text
        return M.srepr(km.mass_matrix), M.srepr(km.forcing)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "name", ["multi_mass_spring_damper", "n_link_pendulum_on_cart"]
)
def test_model_signature(name):
    import inspect

    reference = getattr(importlib.import_module("sympy.physics.mechanics.models"), name)
    candidate = getattr(importlib.import_module("sympy_bela.sympy.physics.mechanics.models"), name)
    assert str(inspect.signature(candidate)) == str(inspect.signature(reference))

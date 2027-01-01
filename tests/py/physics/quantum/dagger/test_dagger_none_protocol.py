"""A held Python None is data, but a hook returning it did not evaluate."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "operation", ["raw", "double", "triple", "conjugate", "transpose", "adjoint"]
)
def test_none_hook_protocol(operation):
    def run(M):
        Q = importlib.import_module(M.__name__ + ".physics.quantum")
        value = None
        try:
            d = Q.Dagger(value)
            result = {
                "raw": lambda: d,
                "double": lambda: Q.Dagger(d),
                "triple": lambda: Q.Dagger(Q.Dagger(d)),
                "conjugate": lambda: M.conjugate(value),
                "transpose": lambda: M.transpose(value),
                "adjoint": lambda: M.adjoint(value),
            }[operation]()
            return "ok", M.srepr(result)
        except Exception as error:  # noqa: BLE001 - exact protocol errors
            return "err", type(error).__name__, str(error), repr(error.args)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("name", ["conjugate", "transpose", "adjoint"])
def test_held_none_is_not_an_evaluation(name):
    def run(M):
        f = getattr(M, name)
        try:
            return "ok", M.srepr(f(f(None, evaluate=False)))
        except Exception as error:  # noqa: BLE001 - exact protocol errors
            return "err", type(error).__name__, str(error), repr(error.args)

    assert run(sympy_bela) == run(sympy)


def test_dagger_preserves_a_formal_tensor_power():
    quantum = importlib.import_module(sympy_bela.__name__ + ".physics.quantum")
    x = sympy_bela.Symbol("x")
    product = quantum.TensorProduct(quantum.Ket("phi"), quantum.Bra("phi"))
    power = product**x
    assert power == sympy_bela.Pow(product, x, evaluate=False)
    assert quantum.Dagger(quantum.Dagger(power)) == power

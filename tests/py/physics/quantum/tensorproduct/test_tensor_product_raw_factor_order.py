"""TensorProduct flattening preserves a postprocessed noncommutative suffix."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "operator", ["Operator", "UnitaryOperator", "HermitianOperator"]
)
@pytest.mark.parametrize("layout", ["single", "left", "right", "triple"])
@pytest.mark.parametrize("operation", ["srepr", "represent"])
def test_raw_factor_order(operator, layout, operation):
    def run(M):
        Q = importlib.import_module(M.__name__ + ".physics.quantum")
        R = importlib.import_module(M.__name__ + ".physics.quantum.represent")
        u = getattr(Q, operator)("U")
        # The postprocessor deliberately leaves this as (U, <phi|phi>),
        # not the canonically sorted (<phi|phi>, U).
        m = (u * Q.Bra("phi")) * Q.Ket("phi")
        args = {"single": [m], "left": [m, u], "right": [u, m], "triple": [m, u, u]}[
            layout
        ]
        try:
            t = Q.TensorProduct(*args)
            return "ok", M.srepr(t if operation == "srepr" else R.represent(t))
        except Exception as error:  # noqa: BLE001 - traversal determines the error
            return "err", type(error).__name__, str(error), repr(error.args)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "coefficient", ["Float('1.0')", "Float('2.0')", "Rational(2,3)", "Integer(2)"]
)
@pytest.mark.parametrize("single", [False, True])
def test_scalar_coefficient_control(coefficient, single):
    def run(M):
        Q = importlib.import_module(M.__name__ + ".physics.quantum")
        c = eval(
            coefficient, {n: getattr(M, n) for n in ("Float", "Rational", "Integer")}
        )
        u = Q.UnitaryOperator("U")
        args = [c * u] if single else [c * u, u]
        return M.srepr(Q.TensorProduct(*args))

    assert run(sympy_bela) == run(sympy)

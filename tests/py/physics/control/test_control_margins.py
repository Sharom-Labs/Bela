"""Frequency margins, exact branch conventions and source error order."""

import json
from importlib import import_module
from pathlib import Path

import pytest
import sympy_bela.sympy as sympy_bela

FIRST = "TransferFunction(2, s + 1, s)"
SECOND = "TransferFunction(10, s**2 + 2*s + 3, s)"
SYSTEMS = {
    "first": FIRST,
    "second": SECOND,
    "third": "TransferFunction(10, (s + 1)*(s + 2)*(s + 3), s)",
    "unit_first": "TransferFunction(1, s + 1, s)",
    "integrator": "TransferFunction(10, s*(s + 1), s)",
    "double_pole": "TransferFunction(10, s**2 + 2*s + 1, s)",
    "negative": f"-({FIRST})",
    "zero": "TransferFunction(0, 1, s)",
    "constant": "TransferFunction(1, 1, s)",
    "unstable": "TransferFunction(3, s - 2, s)",
    "series": f"Series({FIRST}, {SECOND})",
    "parallel": f"Parallel({FIRST}, {SECOND})",
    "extra_symbol": "TransferFunction(t, s + 1, s)",
    "delay": "TransferFunction(exp(-s)*t, s + 1, s)",
    "state_space": "StateSpace()",
    "mimo": "TransferFunctionMatrix.from_Matrix(Matrix([[1/(s + 1), 1], [0, 1/s]]), s)",
    "raw": "s",
}


def observe(engine, method, system):
    control = import_module(f"{engine.__name__}.physics.control.lti")
    s, t = engine.symbols("s t")
    scope = dict(vars(control), s=s, t=t, exp=engine.exp, Matrix=engine.Matrix)
    try:
        value = getattr(control, method)(eval(system, scope))
    except (
        TypeError,
        ValueError,
        AttributeError,
        IndexError,
        NotImplementedError,
        engine.matrices.exceptions.ShapeError,
    ) as error:
        return ["error", type(error).__name__]
    return ["ok", engine.srepr(value) if isinstance(value, engine.Basic) else value]


@pytest.mark.parametrize("method", ["phase_margin", "gain_margin"])
@pytest.mark.parametrize("kind", SYSTEMS)
def test_margin(kind, method, stored_sympy_reference):
    system = SYSTEMS[kind]

    def refresh():
        import sympy

        return observe(sympy, method, system)

    expected = stored_sympy_reference(
        f"sympy.physics.control.lti.{method}({system})",
        {"s": "Symbol('s')", "t": "Symbol('t')"},
        refresh,
    )
    if kind == "series" and method == "phase_margin":
        # The positive cubic-root factors now have exactly master's form.
        # Store the unchanged master expression using 1.14's repr ordering;
        # never rewrite/normalize the native result or reference input.
        adoption = json.loads(
            (Path(__file__).parent / "data/phase_margin_master.json").read_text()
        )
        assert expected == ["ok", adoption["sympy_1_14"]]
        expected = ["ok", adoption["master_114_order"]]
    assert observe(sympy_bela, method, system) == expected


@pytest.mark.parametrize("value", [1, None, "not a system"])
def test_phase_margin_bad_receiver(value):
    from sympy_bela.sympy.physics.control.lti import phase_margin

    with pytest.raises(
        ValueError, match="Margins are only applicable for SISO LTI systems"
    ):
        phase_margin(value)

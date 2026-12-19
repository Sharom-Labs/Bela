"""Native canonical curve heads and user subclass callbacks coexist."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.physics.biomechanics import curve

NAMES = [name for name in curve.__all__ if name.endswith("DeGroote2016")]


def test_user_subclass_eval_callback():
    seen = []

    class UserCurve(curve.TendonForceLengthDeGroote2016):
        @classmethod
        def eval(cls, x, c0, c1, c2, c3):
            seen.append((x, c0, c1, c2, c3))
            return x + 17

    x = sympy_bela.Symbol("x")
    assert UserCurve.with_defaults(x) == x + 17
    assert len(seen) == 1 and len(seen[0]) == 5


@pytest.mark.parametrize("index", [0, 1, 1.0, True, 2, 5, 6, "1"])
def test_partial_derivative_argument_protocol(index):
    import sympy.physics.biomechanics.curve as reference

    def outcome(lib, cls):
        f = cls(lib.Symbol("x"), *lib.symbols("c0:4"))
        try:
            return str(f.fdiff(index))
        except (TypeError, ValueError) as exc:
            return type(exc).__name__, str(exc)

    assert outcome(sympy_bela, curve.TendonForceLengthDeGroote2016) == outcome(
        sympy, reference.TendonForceLengthDeGroote2016
    )

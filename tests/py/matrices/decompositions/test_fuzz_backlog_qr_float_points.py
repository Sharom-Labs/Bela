"""Bounded Float coefficients are enclosed as exact dyadic constants."""

import inspect
import json
import subprocess
import sys

import pytest

MATRICES = {
    "high_precision": "s.Matrix([[5, 0, p**4], [y*2*s.Float('-2.5', 60), 1, 3], [0, q*x, s.sqrt(k)]])",
    "reciprocal": "s.Matrix([[0, -1, 0], [y**-1, 2, 3], [r + s.Float('3.14159'), 0, 2]])",
    "piecewise": "s.Matrix([[-1, p, 0], [s.Piecewise((s.E, s.Eq(-2, 1)), (x, True)), "
    "0, s.Rational(-5, 6) + s.Float('0.1', 30) + 1], [-1, 2, 1]])",
    "wide": "s.Matrix([[6 + k + x, q - s.Float('3.14159'), 0], [5/x, y + k, 0]])",
    # Original 1794883214:62 needs a tighter enclosure in its last norm.
    "cancellation": "s.Matrix([[3*x, 5, 1], [-7 + s.Float('0.1'), -1, 0], [-1, -1, -1]])",
    # Project shrinker: 52 attempts, description cost 18 -> 14.
    "cancellation_shrunk": "s.Matrix([[x, 1, 1], [-7 + s.Float('0.1'), -1, 0], [-1, -1, -1]])",
    # Project shrinker: 80 attempts, 18 -> 13 description nodes.
    "shrunk": "s.Matrix([[0, -1, 0], [1, 2, 0], [x + s.Float('3.14159'), 0, 2]])",
    "dependent": "s.Matrix([[v, v] for v in (s.Float('0.5')*x, s.Integer(1), s.Integer(2))])",
}
SYMBOLS = {
    "x": {},
    "y": {},
    "p": {"positive": True},
    "q": {"rational": True},
    "k": {"integer": True},
    "r": {"real": True},
}


def matrix_for(s, source, symbols):
    scope = {
        name: s.Symbol(name, **assumptions) for name, assumptions in symbols.items()
    }
    return eval(source, dict(scope, s=s))


@pytest.mark.parametrize("case", MATRICES)
def test_complete_float_qr_matches_stored_reference_with_deadline(
    case, stored_sympy_reference
):
    # Originals 1794707269:157, 1794754893:279, 1794859222:287,
    # 1794862850:179, 1794883214:62. Both factors and the full rank must agree.
    source = MATRICES[case]

    def refresh():
        import sympy as s

        a = matrix_for(s, source, SYMBOLS)
        q, r = a.QRdecomposition()
        if case == "dependent":
            assert q.cols == r.rows == 1
        if case in {"cancellation", "cancellation_shrunk"}:
            assert q.cols == r.rows == 3
            x = s.Symbol("x")
            for point in (0, 2, -2):
                # Avoid the shrunk matrix's singular specialization x=1. These
                # identities independently check the Float-precision oracle.
                u = q.subs(x, point).evalf(50)
                v = r.subs(x, point).evalf(50)
                ap = a.subs(x, point).evalf(50)
                assert max(abs(complex(t)) for t in u * v - ap) < 1e-10
                assert max(abs(complex(t)) for t in u.H * u - s.eye(3)) < 1e-10
        return [s.srepr(q), s.srepr(r)]

    expected = stored_sympy_reference(
        "[sympy.srepr(factor) for factor in matrix.QRdecomposition()]",
        {"matrix": source, "symbols": SYMBOLS},
        refresh,
    )
    code = (
        "import json\nimport sympy_bela.sympy as s\n"
        + inspect.getsource(matrix_for)
        + f"\nq, r = matrix_for(s, {source!r}, {SYMBOLS!r}).QRdecomposition()\n"
        + "print(json.dumps([s.srepr(q), s.srepr(r)]))\n"
    )
    result = subprocess.run(
        [sys.executable, "-c", code],
        capture_output=True,
        text=True,
        check=True,
        timeout=15,
    )
    assert json.loads(result.stdout) == expected

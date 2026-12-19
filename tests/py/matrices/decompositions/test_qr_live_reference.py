"""Exact pinned QR factors for the elementary, interval and power witnesses.

Each builder takes SymPy or bela and a case name. The xdist watchdog bounds
live QR in the gate; serial or explicitly unmonitored runs keep a separate
child deadline. Both factors must match the pinned ``srepr`` exactly.
"""

import inspect
import json
import subprocess
import sys

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def elementary_points(s, case):
    """Certificates evaluate elementary functions only at exact special values."""
    x, y = s.symbols("x y")
    if case == "dependent":
        v = [s.sqrt(x), s.cos(y), s.Integer(1)]
        # Identical columns make the dependent control exact even in
        # SymPy 1.14, whose proportional-column path has a separate known
        # zero-testing bug for complex trigonometric/surd expressions.
        return s.Matrix([[a, a] for a in v])
    # Raw backlog 1794856025:97. The actual fuzzer shrink replaces sqrt(x)
    # with x but keeps the complete-reference/native-timeout failure.
    shrunk = case == "fuzzer-shrunk"
    return s.Matrix([[0, x if shrunk else s.sqrt(x), 0], [2, 1, 1], [x, s.cos(y), 0]])


def interval_witness(s, case):
    """Nonidentity uses rigorous complex/surd enclosures, not floating probes.

    Legacy 1794695098:197. A rectangle overlapping zero cannot establish
    that a residual is nonzero.
    """
    x, y = s.symbols("x y")
    if case == "raw-symbolic-roots":
        return s.Matrix([[s.sqrt(y), 1, 1], [0, 5, -1], [-1, 2, s.sqrt(x)]])
    a = s.sqrt(s.Rational(2, 3))
    if case == "dependent-complex-surd-columns":
        v = [a * x, s.I * x, -x]
        return s.Matrix([[e, 2 * e, -e] for e in v])
    if case == "fuzzer-shrunk":
        return s.Matrix([[1, a, 0], [0, s.I, 5], [-1, -y, s.Integer(12) ** x]])
    return s.Matrix([[1, a, 3], [3, s.I + y, 5], [-1, -y, s.Integer(12) ** x]])


def symbolic_powers(s, case):
    """QR must not expand exact symbolic-power norms merely to prove nonzero.

    Legacy 1794743467:233. The certificate may use integer exponents and
    exp(0)=1 at a defined admissible point, never approximate exp or powers.
    """
    x, y = s.symbols("x y")
    if case == "dependent-symbolic-columns":
        return s.Matrix([[s.Integer(2) ** x, s.Integer(2) ** x], [s.exp(x), s.exp(x)]])
    shrunk = case == "fuzzer-shrunk"
    p = s.Symbol("p", positive=True)
    r = s.Symbol("r", real=True)
    return s.Matrix(
        [
            [
                s.Integer(2) ** x if shrunk else s.Integer(3) ** y,
                1,
                x if shrunk else x**2,
            ],
            [0, -5 * p / 6, s.exp(x)],
            [3, 0, r],
        ]
    )


def exact_witness(s, case):
    """Exact nonidentity witnesses must not stall QR or accept a zero norm."""
    if case == "shrunk_complex_symbol":
        # Actual fuzzer-shrunk timeout witness. Keep x unrestricted/complex:
        # a real symbol changes the Hermitian norm and hides the costly proof.
        x = s.Symbol("x")
        return s.Matrix([[0, x, 0], [2, 1, 1], [x, 1, 0]])
    # Raw 1794692672:155: the shrink removes the large coefficient and
    # rounding, so retain both features as a separate differential guard.
    m = s.Symbol("m", integer=True, nonnegative=True)
    n = s.Symbol("n", negative=True)
    return s.Matrix(
        [
            [-s.Rational(1, 2), 18446744073709551617 * m, 1],
            [5, 0, 5],
            [s.ceiling(n), -1, 0],
        ]
    )


CASES = [
    (elementary_points, "raw"),
    (elementary_points, "fuzzer-shrunk"),
    (elementary_points, "dependent"),
    (interval_witness, "raw"),
    (interval_witness, "fuzzer-shrunk"),
    (interval_witness, "dependent-complex-surd-columns"),
    (interval_witness, "raw-symbolic-roots"),
    (symbolic_powers, "raw"),
    (symbolic_powers, "fuzzer-shrunk"),
    (symbolic_powers, "dependent-symbolic-columns"),
    (exact_witness, "shrunk_complex_symbol"),
    (exact_witness, "big_coefficient_rounding"),
]


def _qr_outcome(module, matrix_for, case):
    q, r = matrix_for(module, case).QRdecomposition()
    if case.startswith("dependent"):
        assert q.cols == r.rows == 1
    return [module.srepr(q), module.srepr(r)]


def _isolated_qr(matrix_for, case):
    code = (
        "import json\nimport sympy_bela.sympy as s\n"
        + inspect.getsource(matrix_for)
        + f"\nq, r = {matrix_for.__name__}(s, {case!r}).QRdecomposition()\n"
        + "print(json.dumps([s.srepr(q), s.srepr(r)]))\n"
    )
    result = subprocess.run(
        [sys.executable, "-c", code],
        capture_output=True,
        text=True,
        check=True,
        timeout=15,
    )
    return json.loads(result.stdout)


@pytest.mark.timeout(15)
@pytest.mark.parametrize(
    ("matrix_for", "case"),
    CASES,
    ids=[f"{fn.__name__}-{case}" for fn, case in CASES],
)
def test_qr_matches_live_reference_with_deadline(
    matrix_for, case, request, stored_sympy_reference
):
    config = request.config
    if hasattr(config, "workerinput") and config.pluginmanager.hasplugin(
        "bela-hard-timeout"
    ):
        # A stalled native call can strand the GIL; the hard stage of the
        # watchdog runs outside it and xdist replaces the failed worker.
        actual = _qr_outcome(sympy_bela, matrix_for, case)
    else:
        actual = _isolated_qr(matrix_for, case)

    expected = stored_sympy_reference(
        "two complete QR factors, including rank-deficient cases (srepr)",
        {
            "builder": matrix_for.__name__,
            "case": case,
            "matrix": inspect.getsource(matrix_for),
        },
        lambda: _qr_outcome(sympy, matrix_for, case),
    )
    assert actual == expected

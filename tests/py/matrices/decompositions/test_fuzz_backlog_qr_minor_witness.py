"""Exact original-column minors avoid expanding QR's nonzero norms."""

import inspect
import json
import subprocess
import sys

import pytest

MATRICES = {
    "minimal_pi_minor": "s.Matrix([[0, 1, 0], [x, s.pi, 5], [2, 1, 1]])",
    "large_pivot_pi": "s.Matrix([[0, 5, 0], [s.Integer(2**64 - 1), s.pi/x, 5], [2, 1, 1]])",
    "cosine": "s.Matrix([[0, s.cos(p), -1], [1, 0, -m], [6*p*z, 1, 0]])",
    "symbolic_powers": "s.Matrix([[s.tan(x), 1, 5], [0, y**s.Rational(-5, 6), 2], [1, k**r, y**y]])",
    "exponential_constant": "s.Matrix([[y, s.E, 2], [2, 2, 0], [0, 1, s.tan(z)]])",
}
SYMBOLS = {
    "x": {},
    "y": {},
    "z": {},
    "p": {"positive": True},
    "m": {"integer": True, "nonnegative": True},
    "k": {"integer": True},
    "r": {"real": True},
}


def matrix_for(s, source, symbols):
    scope = {
        name: s.Symbol(name, **assumptions) for name, assumptions in symbols.items()
    }
    return eval(source, dict(scope, s=s))


def certify(s, a, q, r):
    import mpmath

    assert q.shape == r.shape == (3, 3)
    # Check reconstruction and orthonormality independently of the oracle's
    # choice of symbolic form, at three nonsingular complex specializations.
    symbols = sorted(a.free_symbols, key=lambda s: s.name)
    # Evaluate the expression DAG numerically, rather than substituting exact
    # complex radicals into y**y and repeatedly simplifying huge expressions.
    evaluate = s.lambdify(
        symbols, (a, q, r), modules="mpmath", cse=True, docstring_limit=0
    )
    with mpmath.workdps(70):
        for j in range(3):
            values = {
                "x": mpmath.mpc(mpmath.mpf(j + 1) / 3, mpmath.mpf(j + 1) / 5),
                "y": mpmath.mpc(
                    (-1 if j == 2 else 1) * mpmath.mpf(j + 2) / 3,
                    mpmath.mpf(j + 1) / 7,
                ),
                "z": mpmath.mpc(mpmath.mpf(j + 4) / 3, mpmath.mpf(j + 1) / 9),
                "p": mpmath.mpf(j + 3) / 2,
                "m": j + 2,
                "k": -(j + 2) if j == 2 else j + 2,
                "r": mpmath.mpf(j + 1) / 2,
            }
            an, qn, rn = evaluate(*(values[s.name] for s in symbols))
            scale = max(1, max(abs(t) for t in an))
            assert max(abs(t) for t in qn * rn - an) / scale < mpmath.mpf("1e-45")
            assert max(abs(t) for t in qn.H * qn - mpmath.eye(3)) < mpmath.mpf("1e-45")


@pytest.mark.parametrize("case", MATRICES)
def test_complete_qr_factors_match_stored_reference_with_deadline(
    case, stored_sympy_reference
):
    source = MATRICES[case]

    def refresh():
        import sympy

        a = matrix_for(sympy, source, SYMBOLS)
        q, r = a.QRdecomposition()
        certify(sympy, a, q, r)
        return [sympy.srepr(q), sympy.srepr(r)]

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


def certify_log_minor(float_literal, pinned):
    import hashlib

    import mpmath as mp
    import sympy_bela.sympy as s

    y = s.Symbol("y")
    a = s.Matrix([[s.log(6), 3, 0], [0, 5, 5], [y, s.Float(float_literal) / 4, 6]])
    q, r = a.QRdecomposition()
    assert (
        tuple(hashlib.sha256(s.srepr(m).encode()).hexdigest() for m in (q, r)) == pinned
    )
    assert q.shape == r.shape == (3, 3)
    assert all(r[i, j] == 0 for i in range(3) for j in range(i))
    evaluate = s.lambdify(y, (a, q, r), "mpmath", cse=True, docstring_limit=0)
    with mp.workdps(60):
        for value in (1, mp.mpc(-2, 1)):
            an, qn, rn = evaluate(value)
            residual = qn * rn - an
            for i in range(3):
                for j in range(3):
                    assert abs(residual[i, j]) < mp.mpf("1e-13") * (1 + abs(an[i, j]))
            assert mp.norm(qn.H * qn - mp.eye(3), mp.inf) < mp.mpf("1e-12")


@pytest.mark.slow
@pytest.mark.parametrize(
    "float_literal,pinned",
    [
        # SHA-256 of the two SymPy 1.14.0 srepr strings (roughly 600 KB per case).
        (
            "2.0e+10",
            (
                "c65410867e4a7f13aba8ecb7b4dd8ab4e94b00c3abc2751a6095a527561bec85",
                "f14260d4db91f669305530fd2056523bb8a669fbd00006ea415bc36172ef00b5",
            ),
        ),
        (
            "10.0",
            (
                "1431ff9f2d53baa6ba33486cc6af0834852ae06eaaaf7586201564fa619c7705",
                "c041703b126f1be89e9d91cd027c3fba493d7f2c1a23bae2a4b80afa998e0421",
            ),
        ),
    ],
    ids=["original", "small-float"],
)
def test_qr_with_closed_log_and_dyadic_entry_finishes(float_literal, pinned):
    # A child bounds the old runaway simplification, even when it holds the GIL.
    code = (
        inspect.getsource(certify_log_minor)
        + f"\ncertify_log_minor({float_literal!r}, {pinned!r})"
    )
    subprocess.run([sys.executable, "-c", code], check=True, timeout=5)

"""Scoped source QR full-span correction, independently certified from input."""

import importlib
import inspect
from contextlib import contextmanager
from types import CodeType, FunctionType
from unittest.mock import patch

import sympy as S


def exact_input(matrix):
    def dyadic(node):
        if not isinstance(node, S.Float):
            return node
        sign, man, exponent, _ = node._mpf_
        assert abs(exponent) <= 256
        return (-1 if sign else 1) * S.Rational(man) * S.Integer(2) ** exponent

    return matrix.applyfunc(
        lambda e: e.replace(lambda v: isinstance(v, S.Float), dyadic)
    )


def certify_prefix(matrix):
    assert matrix.shape == (2, 3)
    exact = exact_input(matrix)
    a, b, _, d, e, _ = exact
    assert all(value.is_real and value.is_finite for value in (a, d, e))
    assert all(value.is_finite and value.is_commutative for value in exact[:, 2])
    assert a**2 + d**2 > 0
    determinant = S.expand(a * e - d * b)
    symbols = sorted(determinant.free_symbols, key=str)
    if symbols:
        assert len(symbols) == 1
        polynomial = S.Poly(determinant, symbols[0])
        assert polynomial.degree() == 1 and polynomial.LC() == 1
        assert all(
            coefficient.is_finite is True for coefficient in polynomial.all_coeffs()
        )
    else:
        assert determinant.is_nonzero is True
    return exact


@contextmanager
def reference_qr_closed_dyadic(matrix):
    certify_prefix(matrix)
    module = importlib.import_module("sympy.matrices.decompositions")
    original = module._QRdecomposition_optional
    source = inspect.getsource(original)
    hits = []

    def certified(m):
        assert S.srepr(m) == S.srepr(matrix)
        certify_prefix(m)
        hits.append(S.srepr(m))
        return True

    changes = [
        ("    Q = A\n", "    Q = A\n    original_columns = A.copy()\n"),
        (
            "    for j in range(A.cols):\n",
            "    for j in range(A.cols):\n        full_span = j == A.rows and len(ranked) == A.rows and certified(M)\n",
        ),
        (
            "dot(Q[:, i], Q[:, j]) / dot(Q[:, i], Q[:, i])",
            "dot(Q[:, i], original_columns[:, j] if full_span else Q[:, j]) / dot(Q[:, i], Q[:, i])",
        ),
        (
            "            Q[:, j] -= Q[:, i] * R[i, j]\n",
            "            if not full_span:\n                Q[:, j] -= Q[:, i] * R[i, j]\n",
        ),
        (
            "        Q[:, j] = dps(Q[:, j])\n",
            "        Q[:, j] = A.zeros(A.rows, 1) if full_span else dps(Q[:, j])\n",
        ),
    ]
    for old, new in changes:
        assert source.count(old) == 1, ("reference QR implementation drifted", old)
        source = source.replace(old, new)
    namespace = {**original.__globals__, "certified": certified}
    compiled = compile(source, "<certified-qr-closed-dyadic>", "exec")
    functions = [
        value
        for value in compiled.co_consts
        if isinstance(value, CodeType) and value.co_name == original.__name__
    ]
    assert len(functions) == 1
    replacement = FunctionType(
        functions[0],
        namespace,
        original.__name__,
        original.__defaults__,
    )
    with patch.object(module, original.__name__, replacement):
        yield hits

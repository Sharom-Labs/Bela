"""Reviewed verified-bug data: matrices. Pure-moved from the shared ledger."""

import json
from pathlib import Path

# Two purported orthonormal columns supported in the same one-dimensional
# coordinate subspace have a singular Gram matrix, never the identity.
# Only the reviewed input's shape observation is corrected; its complete
# native factors are independently checked against the rank-one formula.
QR_ROW_SUPPORT_CORRECTIONS = {
    ("qr.single-row-support", case): (
        ("ok", (2, 2), (2, 2)),
        ("ok", (2, 1), (1, 2)),
    )
    for case in ("original", "minimal")
}

# SymPy bug 24: EXRAW block coefficients are not numerically orderable.
# Only these two reviewed triangular inputs are corrected, not charpoly errors
# in general. Upstream afb25b0d7 uses Expr.sort_key in _sort_factors.
CHARPOLY_SORT_CORRECTIONS = {
    ("charpoly.symbolic-block-order", case): (
        ("TypeError", "cannot determine truth value of Relational: -x < -1"),
        (
            "ok",
            "Add(Pow(Symbol('lamda'), Integer(2)), Mul(Symbol('lamda'), Add(Mul(Integer(-1), Symbol('x')), Integer(-1))), Symbol('x'))",
        ),
    )
    for case in ("sqrt-offdiagonal", "golden-offdiagonal")
}

# Additional approved main-branch corrections, moved without outcome changes.
_qr_full_span = json.loads(
    (Path(__file__).parents[2] / "matrices/data/qr_full_span.json").read_text()
)

QR_FULL_SPAN_CORRECTIONS = {
    ("qr.full-span", row["id"]): (tuple(row["sympy"]), tuple(row["reviewed"]))
    for row in _qr_full_span["cases"]
}
# Further complete literal pairs with exact real-prefix/Hermitian-norm
# certificates. No shape-only or general QR-output normalization.
_qr_defined_span = json.loads(
    (Path(__file__).parents[2] / "matrices/data/qr_defined_span.json").read_text()
)
QR_FULL_SPAN_CORRECTIONS.update(
    {
        ("qr.full-span", row["id"]): (tuple(row["sympy"]), tuple(row["reviewed"]))
        for row in _qr_defined_span["cases"]
    }
)

_qr_closed_dyadics = json.loads(
    (Path(__file__).parents[2] / "matrices/data/qr_closed_dyadics.json").read_text()
)
QR_FULL_SPAN_CORRECTIONS.update(
    {
        ("qr.full-span", "closed-dyadic-" + row["id"]): (
            tuple(row["sympy"]),
            tuple(row["reviewed"]),
        )
        for row in _qr_closed_dyadics["cases"]
    }
)

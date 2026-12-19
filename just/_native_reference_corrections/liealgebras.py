"""Reviewed native reference corrections: liealgebras. Pure-moved from the shared ledger."""

from fractions import Fraction as _WeylFraction

from _native_case_types import OB as _WeylObject
from _native_case_types import T

CORRECTIONS = {}

# Bug 29: exact first E reflection from alpha=(1,-1,-1,-1,-1,-1,-1,1)/2.
# Pin the complete old matrix; no result is inferred from bela.
_weyl_old = [
    [3, 1, 1, 1, 1, 1, 1, -1],
    [1, 3, -1, -1, -1, -1, 1, -1],
    [1, -1, 3, -1, -1, -1, -1, 1],
    [1, -1, -1, 3, -1, -1, -1, 1],
    [1, -1, -1, -1, 3, -1, -1, 1],
    [1, -1, -1, -1, -1, 3, -1, 1],
    [1, -1, -1, -1, -1, -1, -3, 1],
    [1, -1, -1, -1, -1, -1, -1, 3],
]

_weyl_old = [[_WeylFraction(x, 4) for x in row] for row in _weyl_old]

_weyl_root = [1, -1, -1, -1, -1, -1, -1, 1]

_weyl_fixed = [
    [
        _WeylFraction(int(i == j)) - _WeylFraction(_weyl_root[i] * _weyl_root[j], 4)
        for j in range(8)
    ]
    for i in range(8)
]

for _weyl_word in ("r1", "r1*r1"):
    _weyl_texts = []
    for _weyl_matrix in (_weyl_old, _weyl_fixed):
        if _weyl_word == "r1*r1":
            _weyl_matrix = [
                [
                    sum(_weyl_matrix[i][k] * _weyl_matrix[k][j] for k in range(8))
                    for j in range(8)
                ]
                for i in range(8)
            ]
        _weyl_texts.append(
            "Matrix(["
            + ", ".join("[" + ", ".join(map(str, row)) + "]" for row in _weyl_matrix)
            + "])"
        )
    for _weyl_rank in (6, 7, 8):
        _weyl_fixture = _WeylObject(
            "sympy.liealgebras.weyl_group.WeylGroup", T(f"E{_weyl_rank}")
        )
        CORRECTIONS[
            ("WeylGroup.matrix_form", repr([_weyl_fixture, T(_weyl_word)]), "{}")
        ] = (
            *_weyl_texts,
            "docs/known-differences/e-series-weyl-generator-1-is-not-a-reflection.md",
        )

# Bug 30: each generating reflection is an involution; pin 1.14's wrong 6.0.
for _g2_word in ("r1*r1", "r2*r2"):
    CORRECTIONS[
        (
            "WeylGroup.element_order",
            repr(
                [
                    _WeylObject("sympy.liealgebras.weyl_group.WeylGroup", T("G2")),
                    T(_g2_word),
                ]
            ),
            "{}",
        )
    ] = (
        "6.0",
        "1",
        "docs/known-differences-index.md#30-g2-element-order-loses-an-initial-fixed-point-reduction",
    )

# The same fixed-point defect with a nonempty residual word, not identity-only.
for _g2_word, _g2_old, _g2_fixed in (
    ("r1*r1*r2*r1", "3.0", "6.0"),
    ("r1*r1*r2*r1*r2*r1", "2.0", "3.0"),
):
    CORRECTIONS[
        (
            "WeylGroup.element_order",
            repr(
                [
                    _WeylObject("sympy.liealgebras.weyl_group.WeylGroup", T("G2")),
                    T(_g2_word),
                ]
            ),
            "{}",
        )
    ] = (
        _g2_old,
        _g2_fixed,
        "docs/known-differences-index.md#30-g2-element-order-loses-an-initial-fixed-point-reduction",
    )

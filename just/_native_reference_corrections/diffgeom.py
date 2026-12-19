"""Reviewed literal diffgeom corrections, independently proved."""

from _native_cases_data.diffgeom.diffgeom21_base_covar.cases import (
    CASES as _BASE_COVAR_CASES,
)
from _native_cases_data.diffgeom.diffgeom21_covar.cases import CASES as _COVAR_CASES

CORRECTIONS = {}

# Bug 32: independently checked with the polar coordinate connection formula.
# Pin the exact cache-sensitive 1.14 outcomes; no native observation is used
# to construct either expectation. The standalone proof replays real public
# calls, and eighteen independent component controls check the native result.
for _covar_case, _covar_op, _covar_wrong, _covar_right in (
    (
        _BASE_COVAR_CASES[33],
        "BaseCovarDerivativeOp.__call__",
        "y*Subs(Derivative(_#_0(_xi), _xi), _xi, y) + e_y",
        "-x*y*e_x + e_y",
    ),
    (
        _COVAR_CASES[26],
        "CovarDerivativeOp.__call__",
        "y*(y*Subs(Derivative(_#_0(_xi), _xi), _xi, y) + e_y) + y*e_y",
        "y*(-x*y*e_x + e_y) + y*e_y",
    ),
):
    assert _covar_case[0] == _covar_op
    CORRECTIONS[(_covar_op, repr(_covar_case[1]), repr(_covar_case[2]))] = (
        _covar_wrong,
        _covar_right,
        "docs/known-differences-index.md#32-covariant-derivatives-depend-on-temporary-function-cache-state",
    )

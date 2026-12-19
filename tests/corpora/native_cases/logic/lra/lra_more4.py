"""Old-assumption extraction shares the LRA solver's validation."""

from _native_case_types import E, T

CASES = [
    (
        "extract_pred_from_old_assum",
        [[E("Symbol('x',positive=True)"), E("Symbol('y',negative=True)"), 2, T("z")]],
        {},
    ),
    ("extract_pred_from_old_assum", [[E("Symbol('x',real=True)")]], {}),
    ("extract_pred_from_old_assum", [[E("x")]], {}),
    ("extract_pred_from_old_assum", [[E("Symbol('n',integer=True)")]], {}),
    ("extract_pred_from_old_assum", [[E("Symbol('x',nonnegative=True)")]], {}),
    ("extract_pred_from_old_assum", [[E("Symbol('x',nonpositive=True)")]], {}),
    ("extract_pred_from_old_assum", [[]], {}),
]

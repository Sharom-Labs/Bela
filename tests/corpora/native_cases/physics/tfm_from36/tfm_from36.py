"""Explicit classmethod receivers and helper absent-tolist errors."""

from _native_case_types import C

TFM = C("physics.control.lti.TransferFunctionMatrix")
CASES = [
    ("TransferFunctionMatrix.from_Matrix", args, kw)
    for args, kw in (
        ([TFM], {}),
        ([TFM, None], {}),
        ([TFM, None, None], {}),
        ([TFM, None, None, None], {}),
        ([TFM, None, None], {"wrong": 1}),
    )
] + [("_to_TFM", [None, None], {})]

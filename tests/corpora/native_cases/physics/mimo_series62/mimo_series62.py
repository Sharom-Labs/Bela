"""Actual MIMO systems, both cancellation modes, state-space and binding errors."""

from _native_case_types import ST, T

from _native_cases_data.physics.control_queries.control_queries import ss, tf

LEFT = ST("control.TransferFunctionMatrix", ((tf("s-1", "s+1"),),))
RIGHT = ST("control.TransferFunctionMatrix", ((tf("s+1", "s-1"),),))
SERIES = ST("control.MIMOSeries", LEFT, RIGHT)
STATE = ST(
    "control.MIMOSeries",
    ss("[[-1]]", "[[1]]", "[[2]]", "[[0]]"),
    ss("[[-2]]", "[[3]]", "[[1]]", "[[0]]"),
)
CASES = [
    ("MIMOSeries.doit", [SERIES], {}),
    ("MIMOSeries.doit", [SERIES], {"cancel": True}),
    ("MIMOSeries.doit", [SERIES, True], {"ignored": True}),
    ("MIMOSeries.doit", [STATE], {}),
    ("MIMOSeries.doit", [STATE], {"cancel": True}),
    ("MIMOSeries.doit", [], {}),
    ("MIMOSeries.doit", [None], {}),
    ("MIMOSeries.doit", [T("bad")], {}),
    ("MIMOSeries.doit", [None, False, 1], {}),
]

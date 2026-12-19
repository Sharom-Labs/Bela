"""State-space responses and validation through both shared adapters."""

from _native_case_types import E, M, T

from _native_cases_data.physics.control_queries.control_queries import ss

SYSTEM = ss("[[-2,0],[1,-1]]", "[[1],[0]]", "[[2,1]]", "[[0]]")
CASES = [
    ("StateSpace.dsolve", [SYSTEM], {}),
    ("StateSpace.dsolve", [SYSTEM, M("[[1],[2]]")], {}),
    ("StateSpace.dsolve", [SYSTEM, M("[[0],[0]]"), M("[[5]]")], {}),
    ("StateSpace.dsolve", [SYSTEM], {"input_vector": M("[[t]]")}),
    ("StateSpace.dsolve", [SYSTEM], {"var": T("t")}),
    ("StateSpace.dsolve", [SYSTEM, M("[[1]]")], {}),
    ("StateSpace.dsolve", [SYSTEM], {"input_vector": M("[[1],[2]]")}),
    ("StateSpace.dsolve", [SYSTEM], {"var": E("tau")}),
    ("StateSpace.dsolve", [E("ss")], {}),
]

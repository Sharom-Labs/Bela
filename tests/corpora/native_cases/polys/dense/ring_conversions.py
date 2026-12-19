"""Reviewed shared-API cases: a ring's own conversions between its
elements and dense polynomials (`IPolys.wrap`, `to_dense`, `from_dense`)
and `IPolys.dup_real_imag`."""

from _native_case_types import RG, X

_Z1, _Z2, _Q2 = RG("ZZ[x]"), RG("ZZ[x,y]"), RG("QQ[x,y]")

CASES = [
    ("IPolys.wrap", [_Z2, X("ZZ[x,y]", "x*y + 2")], {}),
    ("IPolys.wrap", [_Z2, 3], {}),
    ("IPolys.wrap", [_Z1, X("QQ", "4")], {}),
    ("IPolys.wrap", [_Q2, X("QQ", "1/2")], {}),
    ("IPolys.wrap", [_Z2, X("ZZ[x]", "x")], {}),
    ("IPolys.to_dense", [_Z2, X("ZZ[x,y]", "x*y + 2")], {}),
    ("IPolys.to_dense", [_Z2, 5], {}),
    ("IPolys.to_dense", [_Z1, X("ZZ[x]", "x**2 + 1")], {}),
    ("IPolys.to_dense", [_Z1, 0], {}),
    ("IPolys.to_dense", [_Q2, X("QQ[x,y]", "x**2/2 - y")], {}),
    ("IPolys.to_dense", [_Z2, X("ZZ[x]", "x")], {}),
    ("IPolys.from_dense", [_Z2, [[1, 0], [2]]], {}),
    ("IPolys.from_dense", [_Z1, [1, 2, 3]], {}),
    ("IPolys.from_dense", [_Z1, []], {}),
    (
        "IPolys.from_dense",
        [_Q2, [[X("QQ", "1/2")], [], [X("QQ", "-1"), X("QQ", "0")]]],
        {},
    ),
    ("IPolys.dup_real_imag", [_Z2, X("ZZ[x,y]", "x**3 + x**2 + x + 1")], {}),
    ("IPolys.dup_real_imag", [_Z2, X("ZZ[x,y]", "x**2 - 2")], {}),
    ("IPolys.dup_real_imag", [_Q2, X("QQ[x,y]", "x**2/2 + 1")], {}),
    ("IPolys.dup_real_imag", [_Z2, 7], {}),
    ("IPolys.dup_real_imag", [_Z2, X("ZZ[x,y]", "x*y")], {}),
    ("IPolys.dup_real_imag", [_Z1, X("ZZ[x]", "x")], {}),
]

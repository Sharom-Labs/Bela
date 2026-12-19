"""Sparse ring conversion and generator-reordering results and errors."""
from _native_case_types import RG, X

CASES = [
    ("PolyElement.set_ring", [X("ZZ[x,y]", "x**2+3*y"), RG("QQ[y,x]")], {}),
    ("PolyElement.set_ring", [X("ZZ[x,y]", "x**2"), RG("QQ[x]")], {}),
    ("PolyElement.set_ring", [X("ZZ[x,y]", "y"), RG("QQ[x]")], {}),
    ("PolyElement.set_ring", [X("QQ[x]", "x/2"), RG("ZZ[x]")], {}),
    ("_dict_reorder", [{(2, 0): 3, (0, 0): 7}, ["x", "y"], ["y", "x", "z"]], {}),
    ("_dict_reorder", [{(2, 0): 3}, ["x", "y"], ["y"]], {}),
    ("_dict_reorder", [{}, ["x"], []], {}),
]

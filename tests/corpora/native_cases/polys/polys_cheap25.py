"""Delegation and existing expression/monomial helpers."""

from _native_case_types import OB, D, E, T

DENSE = OB("sympy.polys.matrices.ddm.DDM", [[0, 2], [3, 0]], (2, 2), D("ZZ"))
SPARSE = OB("sympy.polys.matrices.sdm.SDM", {0: {0: 0, 1: 2}}, (2, 2), D("ZZ"))
# Source deliberately does not constrain self's type; rep is the protocol.
PROXY = OB("sympy.polys.agca.modules.ModuleElement", None, None, rep=DENSE)
SPROXY = OB("sympy.polys.agca.modules.ModuleElement", None, None, rep=SPARSE)
CASES = [
    ("DomainMatrix.iter_values", [PROXY], {}),
    ("DomainMatrix.iter_items", [PROXY], {}),
    ("DomainMatrix.iter_values", [SPROXY], {}),
    ("DomainMatrix.iter_items", [SPROXY], {}),
    ("ExpressionRawDomain.new", [D("EXRAW"), E("x + 1")], {}),
    ("ExpressionRawDomain.new", [D("EXRAW"), T("x + 1")], {}),
    ("ExpressionRawDomain.new", [D("EXRAW"), [1, 2]], {}),
    ("sdm_monomial_deg", [(5, 2, 1)], {}),
    ("sdm_monomial_deg", [(5,)], {}),
    ("sdm_monomial_deg", [()], {}),
    ("sdm_monomial_deg", [[5, E("x"), E("y")]], {}),
]

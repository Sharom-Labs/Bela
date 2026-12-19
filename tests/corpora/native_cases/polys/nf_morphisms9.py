"""Numberfield morphisms: duck-typed empty modules and retained callbacks."""

from _native_case_types import OB, ST, D, T

MOD = "sympy.polys.numberfields.modules."
# The Source protocol accepts arbitrary modules/callbacks. These use only
# ordinary dict-layout state and shared bound methods, so both standalone C and Python
# exercise the actual matrix/nullspace paths without a Python-only module.
DOMAIN = OB(
    MOD + "ModuleHomomorphism",
    None,
    None,
    None,
    n=0,
    basis_elements=ST(
        "_obj_attr_get", OB("sympy.polys.polyclasses.DMF", [], D("ZZ")), T("numer")
    ),
    submodule_from_matrix=ST(
        "_obj_attr_get", OB(MOD + "EndomorphismRing", None), T("__init__")
    ),
)
HOM = OB(MOD + "ModuleHomomorphism", DOMAIN, DOMAIN, None)
ENDO = OB(
    MOD + "ModuleEndomorphism", None, None, matrix=ST("_obj_attr_get", HOM, T("matrix"))
)
RING = OB(MOD + "EndomorphismRing", None)
CASES = [
    ("NFModuleHomomorphism.matrix", [HOM], {}),
    ("NFModuleHomomorphism.matrix", [HOM], {"modulus": 3}),
    ("NFModuleHomomorphism.kernel", [HOM], {}),
    ("NFModuleHomomorphism.kernel", [HOM], {"modulus": 3}),
    ("EndomorphismRing.represent", [RING, ENDO], {}),
    ("EndomorphismRing.inner_endomorphism", [RING, 2], {}),
    ("NFModuleHomomorphism.__init__", [HOM, None, None, None], {}),
    ("ModuleEndomorphism.__init__", [ENDO, None, None], {}),
    (
        "InnerEndomorphism.__init__",
        [OB(MOD + "InnerEndomorphism", None, 2), None, 3],
        {},
    ),
    ("EndomorphismRing.__init__", [RING, None], {}),
]

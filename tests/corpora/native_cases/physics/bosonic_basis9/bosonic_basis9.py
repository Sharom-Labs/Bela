"""Ordinary instance fixtures, built through the shared object API."""

from _native_case_types import ST, T

KEY = T("sympy.physics.secondquant.VarBosonicBasis")


def basis(n=3):
    return ST("_obj_construct", KEY, n)


CASES = [
    ("VarBosonicBasis.__init__", [ST("_obj_new", KEY), 3], {}),
    ("VarBosonicBasis._build_states", [basis()], {}),
    ("VarBosonicBasis.__getitem__", [basis(), 1], {}),
    ("VarBosonicBasis.__getitem__", [basis(), -1], {}),
    ("VarBosonicBasis.__len__", [basis()], {}),
    ("VarBosonicBasis.__len__", [basis(-2)], {}),
    ("VarBosonicBasis.__repr__", [basis()], {}),
    ("VarBosonicBasis.index", [basis(), ST("VarBosonicBasis.state", basis(), 2)], {}),
    ("VarBosonicBasis.state", [basis(), 0], {}),
    ("VarBosonicBasis.state", [basis(), 10], {}),
]

FKEY = T("sympy.physics.secondquant.FixedBosonicBasis")


def fixed(n=2, levels=2):
    return ST("_obj_construct", FKEY, n, levels)


CASES += [
    ("FixedBosonicBasis.__init__", [ST("_obj_new", FKEY), 2, 2], {}),
    ("FixedBosonicBasis._build_particle_locations", [fixed()], {}),
    ("FixedBosonicBasis._build_states", [fixed()], {}),
    ("FixedBosonicBasis.__getitem__", [fixed(), 1], {}),
    ("FixedBosonicBasis.__len__", [fixed()], {}),
    ("FixedBosonicBasis.__repr__", [fixed()], {}),
    (
        "FixedBosonicBasis.index",
        [fixed(), ST("FixedBosonicBasis.state", fixed(), 1)],
        {},
    ),
    ("FixedBosonicBasis.state", [fixed(), 2], {}),
    ("FixedBosonicBasis.state", [fixed(), 20], {}),
    ("FixedBosonicBasis.__len__", [fixed(0)], {}),
    ("FixedBosonicBasis.__len__", [fixed(-1)], {}),
]

# Native formatting and range edge cases (constructor errors stay inside call()).
CASES += [
    ("FixedBosonicBasis.__init__", [ST("_obj_new", FKEY), 2, ()], {}),
    ("FixedBosonicBasis.__init__", [ST("_obj_new", FKEY), 2, (2,)], {}),
    ("FixedBosonicBasis.__init__", [ST("_obj_new", FKEY), 2, (2, 3)], {}),
]

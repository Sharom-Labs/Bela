"""Source-legal ordinary field records, not nominal NO/fermion stand-ins."""

from _native_case_types import OB

HOME = "sympy.physics.quantum.matrixcache.MatrixCache"


def receiver(flags):
    ops = tuple(OB(HOME, is_q_annihilator=flag) for flag in flags)
    return OB(HOME, args=(OB(HOME, args=ops),))


CASES = [
    ("NO.iter_q_annihilators", [receiver(flags)], {})
    for flags in (
        (),
        (False,),
        (True,),
        (True, True),
        (True, True, False, True),
        (1, 0, 1),
    )
]
CASES += [
    ("NO.iter_q_annihilators", [None], {}),
    ("NO.iter_q_annihilators", [], {}),
    ("NO.iter_q_annihilators", [None], {"unexpected": True}),
]

"""HyperRep prefix normalization, preserving the final polar argument."""

from _native_case_types import C, E

CASES = []
for name in ("HyperRep", "HyperRep_power1", "HyperRep_power2"):
    for args in (
        (),
        (E("x"),),
        (E("exp_polar(x)"),),
        (E("exp_polar(x)"), E("z")),
        (E("x"), E("exp_polar(z)")),
    ):
        CASES.append(
            ("HyperRep.eval", [C("functions.special.hyper." + name), *args], {})
        )

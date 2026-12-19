"""Beam reaction and influence-line solves over genuine complete state."""

from _native_case_types import BS, E

_load = "R0*SingularityFunction(x,0,-1)+R5*SingularityFunction(x,5,-1)-3*SingularityFunction(x,2,-1)"
CASES = [
    (
        "Beam.solve_for_reaction_loads",
        [BS(_load, boundary={"deflection": [(0, 0), (5, 0)]}), E("R0"), E("R5")],
        {},
    ),
    (
        "Beam.solve_for_reaction_loads",
        [
            BS(_load, boundary={"slope": [(0, 0)], "deflection": [(0, 0)]}),
            E("R0"),
            E("R5"),
        ],
        {},
    ),
    ("Beam._solve_for_ild_equations", [BS("3*SingularityFunction(x,1,-1)"), 1], {}),
    (
        "Beam.solve_for_ild_reactions",
        [BS(_load, boundary={"deflection": [(0, 0), (5, 0)]}), 1, E("R0"), E("R5")],
        {},
    ),
    ("Beam.solve_for_ild_shear", [BS("3*SingularityFunction(x,1,-1)"), 2, 1], {}),
    ("Beam.solve_for_ild_moment", [BS("3*SingularityFunction(x,1,-1)"), 2, 1], {}),
]

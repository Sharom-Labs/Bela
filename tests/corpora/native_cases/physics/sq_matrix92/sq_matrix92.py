"""Real adopted bosonic bases and Fock states; no basis-shaped stand-ins."""

from _native_case_types import OB, ST, E

B = ST("secondquant.AnnihilateBoson", 0)
BD = ST("secondquant.CreateBoson", 0)
CASES = [
    ("matrix_rep", [B, OB("sympy.physics.secondquant.VarBosonicBasis", n)], {})
    for n in (0, 1, 3, 5)
]
CASES += [
    ("matrix_rep", [BD, OB("sympy.physics.secondquant.VarBosonicBasis", 3)], {}),
    (
        "matrix_rep",
        [
            E("1"),
            [
                ST("secondquant.FockStateBosonKet", (0,)),
                ST("secondquant.FockStateBosonKet", (1,)),
            ],
        ],
        {},
    ),
    ("matrix_rep", [B, None], {}),
    ("matrix_rep", [], {}),
    ("matrix_rep", [B], {}),
    ("matrix_rep", [B, []], {"extra": True}),
]

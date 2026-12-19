"""Live-SymPy and standalone C cases for numberfield utility frames."""

from _native_case_types import DMX, OB, P

A = OB("sympy.polys.numberfields.modules.PowerBasis", P("x**2 - 2"))
B = OB("sympy.polys.numberfields.modules.Submodule", A, DMX([[2, 0], [0, 2]], "ZZ"))
U = OB("sympy.polys.numberfields.modules.Submodule", A, DMX([[1, 0], [0, 1]], "ZZ"))
E0 = OB("sympy.polys.numberfields.modules.PowerBasisElement", A, DMX([[1], [0]], "ZZ"))
E1 = OB("sympy.polys.numberfields.modules.PowerBasisElement", A, DMX([[0], [1]], "ZZ"))
BE = OB("sympy.polys.numberfields.modules.ModuleElement", B, DMX([[1], [2]], "ZZ"))

CASES = [
    (
        "AlgIntPowers.__init__",
        [
            OB("sympy.polys.numberfields.utilities.AlgIntPowers", P("x**2 - 2")),
            P("x**3 - x - 1"),
        ],
        {"modulus": 5},
    ),
    (
        "AlgIntPowers.get",
        [OB("sympy.polys.numberfields.utilities.AlgIntPowers", P("x**2 - 2")), 0],
        {},
    ),
    (
        "AlgIntPowers.get",
        [OB("sympy.polys.numberfields.utilities.AlgIntPowers", P("x**2 - 2")), 7],
        {},
    ),
    (
        "AlgIntPowers.get",
        [
            OB(
                "sympy.polys.numberfields.utilities.AlgIntPowers",
                P("x**2 - 2"),
                powers_n_and_up=OB("sympy.core.cache._cache", [[2, 0]]),
            ),
            3,
        ],
        {},
    ),
    (
        "AlgIntPowers.__getitem__",
        [
            OB("sympy.polys.numberfields.utilities.AlgIntPowers", P("x**3 - x - 1"), 5),
            9,
        ],
        {},
    ),
    (
        "AlgIntPowers.compute_up_through",
        [OB("sympy.polys.numberfields.utilities.AlgIntPowers", P("x**2 - 2")), 6],
        {},
    ),
    (
        "AlgIntPowers.red",
        [OB("sympy.polys.numberfields.utilities.AlgIntPowers", P("x**2 - 2")), -7],
        {},
    ),
    (
        "AlgIntPowers.__rmod__",
        [OB("sympy.polys.numberfields.utilities.AlgIntPowers", P("x**2 - 2"), 5), -7],
        {},
    ),
]

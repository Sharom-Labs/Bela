"""Deprecated matrix methods and complex-part conveniences."""

from _native_case_types import E, M

CASES = []
for cls in ["MatrixBase", "MatrixDeprecated"]:
    for name in ["permuteFwd", "permuteBkwd"]:
        CASES += [
            (f"{cls}.{name}", [M("((1,2),(3,4),(5,6))"), p], {})
            for p in [[1, 2, 0], [0, 1, 2], [1, 0]]
        ]
    CASES += [
        (f"{cls}.berkowitz_eigenvals", [M("((2,0),(0,3))")], flags)
        for flags in [{}, {"multiple": True}]
    ]
    CASES += [
        (f"{cls}.berkowitz_minors", [m], {})
        for m in [M("()"), M("((1,2),(3,4))"), M("((x,1),(2,y))"), M("((1,2,3),)")]
    ]
    CASES += [(f"{cls}.jordan_cell", [M("((1,),)"), E("x"), n], {}) for n in [0, 2, -1]]
    CASES += [
        (f"{cls}.jordan_cells", [M("((2,1),(0,2))")], {"calc_transformation": b})
        for b in [False, True]
    ]
for cls in ["MatrixBase", "MatrixOperations"]:
    CASES += [
        (f"{cls}.as_real_imag", [m], hints)
        for m in [M("()"), M("((1+I,x),(0,2))")]
        for hints in [{}, {"deep": False, "complex": True}]
    ]

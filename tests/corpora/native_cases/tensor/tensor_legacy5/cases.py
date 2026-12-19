"""Deprecated tensor views still use the common engine symmetry kernels."""

from _native_case_types import ST, C, E

from _native_cases_data.tensor.tensor5.cases import L, node

CASES = []
for shapes in [[], [[1]], [[2]], [[1, 1]], [[2, 2]], [[2], [1]], [[3, 2]]]:
    CASES.append(("tensorsymmetry", shapes, {}))
CASES.append(
    (
        "tensorsymmetry",
        [[0], [ST("Permutation.from_sequence", C("Permutation"), [1, 0, 2, 3])]],
        {},
    )
)
for typ in [L, node("TensorIndexType", E("M"), E("M"), E("n"))]:
    CASES.append(("TensorIndexType.get_kronecker_delta", [typ], {}))

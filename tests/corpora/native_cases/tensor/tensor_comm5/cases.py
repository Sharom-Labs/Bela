"""Head commutation and adjacent component grouping."""

from _native_case_types import E

from _native_cases_data.tensor.tensor5.cases import A, B, L, node

C = node("TensorHead", E("C"), [L], None, 1)
D = node("TensorHead", E("D"), [L], None, 2)
CASES = []
for left, right in [(A, B), (A, C), (C, C), (D, D), (A, 1)]:
    CASES.append(("TensorHead.commutes_with", [left, right], {}))
for heads in [[], [A], [A, A, B, A], [C, C, D], [None]]:
    CASES.append(("components_canon_args", [heads], {}))

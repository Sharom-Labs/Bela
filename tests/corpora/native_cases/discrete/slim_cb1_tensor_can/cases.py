"""CB1 tensor BSGS Source/Python/C verifier cases (generate at combine)."""
from _native_case_types import R

_PERM = "__import__(__name__.split('.')[0] + '.combinatorics').combinatorics.Permutation"
CASES = [
    ("_is_minimal_bsgs", [[0], [R(f"{_PERM}([1, 0])")]], {}),
    ("_is_minimal_bsgs", [[1], [R(f"{_PERM}([1, 0])")]], {}),
]

"""Direct source ordering, including unequal equal-named index types."""

from _native_case_types import ST, E

L = ST("tensor.tensor.TensorIndexType", E("L"), E("L"), 3)
M = ST("tensor.tensor.TensorIndexType", E("M"), E("M"), 3)
L4 = ST("tensor.tensor.TensorIndexType", E("L"), E("L"), 4)
i = ST("tensor.tensor.TensorIndex", E("i"), L)
j = ST("tensor.tensor.TensorIndex", E("j"), L)
i4 = ST("tensor.tensor.TensorIndex", E("i"), L4)
A = ST("tensor.tensor.TensorHead", E("A"), [L])
B = ST("tensor.tensor.TensorHead", E("B"), [L])
A4 = ST("tensor.tensor.TensorHead", E("A"), [L4])

CASES = [
    ("TensorIndexType.__lt__", [L, M], {}),
    ("TensorIndexType.__lt__", [L, L4], {}),
    ("TensorIndexType.__lt__", [L4, L], {}),
    ("TensorIndex.__lt__", [i, j], {}),
    ("TensorIndex.__lt__", [i, i4], {}),
    ("TensorIndex.__lt__", [i4, i], {}),
    ("TensorHead.__lt__", [A, B], {}),
    ("TensorHead.__lt__", [A, A4], {}),
    ("TensorHead.__lt__", [A4, A], {}),
]

"""Result-class reflection uses fixtures with matching nominal C types.

M's C encoding is an immutable expression while its Python encoding is mutable;
MM retains genuine mutable storage. Mutable sparse class behavior is tested at
its Python interface; the C ABI's untagged sparse-expression constructor cannot
represent that nominal input.
"""

from _native_case_types import MM, E

MATRICES = [
    MM("((1,2),(3,4))"),
    E("ImmutableMatrix([[1,2],[3,4]])"),
    E("ImmutableSparseMatrix([[0,2],[0,0]])"),
]
CASES = [("classof", [a, b], {}) for a in MATRICES for b in MATRICES]
CASES += [("classof", [a, b], {}) for a, b in [(1, 2), ([], []), (None, MATRICES[0])]]

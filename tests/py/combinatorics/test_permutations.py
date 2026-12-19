"""sympy.combinatorics.permutations against SymPy."""

import copy
import pickle
import random

import pytest
import sympy
import sympy.combinatorics.permutations
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.combinatorics.permutations as _bela_sympy_combinatorics_permutations  # noqa: F401 - load the submodule
from sympy.combinatorics import Cycle as SC
from sympy.combinatorics import Permutation as SP
from sympy.combinatorics.graycode import random_bitstring as sp_bits
from sympy_bela.sympy.combinatorics import Cycle, Permutation
from sympy_bela.sympy.combinatorics import Permutation as RP
from sympy_bela.sympy.combinatorics.graycode import random_bitstring as rs_bits

PERMS = [
    "Permutation([2, 5, 1, 6, 3, 0, 4])",
    "Permutation([[1], [0, 3, 5, 6, 2, 4]])",
    "Permutation(1, 3)(4, 6)",
    "Permutation(5)",
    "Permutation([])",
    "Permutation([0, 1, 3, 2, 4, 5, 6, 7])",
    "Permutation([[4, 5, 6], [0, 1], [19]])",
]
QUERIES = [
    "array_form",
    "cyclic_form",
    "full_cyclic_form",
    "size",
    "support()",
    "rank()",
    "rank_nonlex()",
    "rank_trotterjohnson()",
    "parity()",
    "is_even",
    "is_Identity",
    "ascents()",
    "descents()",
    "inversions()",
    "order()",
    "length()",
    "cycle_structure",
    "cycles",
    "index()",
    "runs()",
    "inversion_vector()",
    "transpositions()",
    "next_lex()",
    "next_nonlex()",
    "next_trotterjohnson()",
    "max()",
    "min()",
    "signature()",
    "list()",
    "list(10)",
    "list(-1)",
    "atoms()",
    "cardinality",
    "~p",
    "p**3",
    "p**-2",
    "p + 5",
    "p - 3",
    "resize(9)",
    "get_precedence_matrix()",
    "get_adjacency_matrix()",
    "str(p)",
    "repr(p)",
    "sstr(p, perm_cyclic=False)",
    "srepr(p, perm_cyclic=False)",
    "latex(p)",
    "pretty(p, use_unicode=False)",
    "Cycle(p)",
    "str(Cycle(p))",
]

CASES = [
    f"(lambda p: {q if q[0] in '~(' or q.startswith(('str', 'repr', 'sstr', 'srepr', 'latex', 'pretty', 'Cycle')) or ' ' in q or '*' in q else 'p.' + q})({p})"
    for p in PERMS
    for q in QUERIES
] + [
    "Permutation(1, 2, 3)*Permutation(0, 3)",
    "Permutation(1, 2, 3)^Permutation(0, 3)",
    "Permutation(1, 2, 3).commutator(Permutation(0, 3))",
    "Permutation.rmul(Permutation(0, 1), Permutation(1, 2), Permutation(2, 3))",
    "Permutation.rmul_with_af(Permutation(0, 1), Permutation(1, 2))",
    "Permutation.unrank_lex(6, 300)",
    "Permutation.unrank_nonlex(6, 300)",
    "Permutation.unrank_trotterjohnson(6, 300)",
    "Permutation.from_inversion_vector([3, 2, 1, 0, 0])",
    "Permutation.josephus(3, 9, 2)",
    "Permutation.from_sequence('SymPy')",
    "Permutation([[0, 1], [0, 2]])",
    "Permutation([1, 1, 0])",
    "Permutation([4, 5], size=10)",
    "Permutation([1, 2], [0])",
    "Permutation(3, size=3)",
    # constructor forms
    "Permutation()",
    "Permutation(3)",
    "Permutation([1, 2, 0])",
    "Permutation([[0, 1, 2]])",
    "Permutation(0, 1, 2)",
    "Permutation([0, 2, 1]).resize(2)",
    "Permutation(0, 2)(1, 3).get_precedence_distance(Permutation(3))",
    "Permutation(0, 2)(1, 3).get_adjacency_distance(Permutation(3))",
    "Permutation(0, 2)(1, 3).get_positional_distance(Permutation(3))",
    "Permutation(0, 1, 2)(3)",
    "Permutation(0, 1, 2).apply(Symbol('x'))",
    "Permutation(0, 1, 2).apply(1)",
    "Eq(Permutation(0, 1, 2), Permutation(0, 1, 2))",
    "Eq(Permutation(0, 1, 2), Permutation(0, 2, 1))",
    "Eq(Permutation(0, 1, 2), Permutation(0, 2, 1, size=4))",
    "hash(Permutation(0, 1, 2)) == hash(Permutation([1, 2, 0]))",
    "Cycle(1, 2)(2, 3)",
    "Cycle(1, 2)(2, 3).list(6)",
    "str(Cycle(1, 3)(4, 5))",
    "Cycle()",
    "Cycle(1, 2, 1)",
    "_af_rmul([0, 2, 1, 3], [0, 1, 3, 2])",
    "_af_rmuln([0, 2, 1, 3], [0, 1, 3, 2], [1, 0, 2, 3])",
    "_af_parity([0, 4, 1, 3, 2])",
    "_af_invert([2, 0, 1])",
    "_af_pow([1, 2, 3, 0], 7)",
]


def run(M, src):
    ns = dict(vars(M.combinatorics.permutations))
    ns.update(
        {
            "sstr": M.sstr,
            "srepr": M.srepr,
            "latex": M.latex,
            "pretty": M.pretty,
            "Symbol": M.Symbol,
            "Eq": M.Eq,
        }
    )
    try:
        r = eval(src, ns)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(r, M.Basic):
        return M.srepr(r)
    return repr(r)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    expected = run(sympy, src)
    if src == "Permutation(0, 1, 2)(3)":
        # Master corrects the exclusive application bound. Retain the old
        # descriptor and check its 1.14 error literally; never rewrite actual.
        assert expected == "ERR IndexError: list index out of range"
        expected = "ERR TypeError: 3 should be an integer between 0 and 2"
    assert run(sympy_bela, src) == expected


def test_subclass_and_cycle_storage():
    class P(Permutation):
        pass

    class C(Cycle):
        pass

    p = P(0, 1, 2)
    assert type(p) is P
    assert type(p**2) is P
    assert Permutation(C(0, 1, 2)).array_form == SP(SC(0, 1, 2)).array_form
    assert P(p) is p


@pytest.mark.parametrize("protocol", range(6))
def test_copy_and_pickle(protocol):
    p, source = Permutation(0, 1, 2), SP(0, 1, 2)
    for actual, expected in (
        (copy.copy(p), copy.copy(source)),
        (copy.deepcopy(p), copy.deepcopy(source)),
    ):
        assert actual.array_form == expected.array_form
        assert type(actual) is Permutation
    if protocol < 2:
        for value in (p, source):
            with pytest.raises(NotImplementedError, match="protocol 2"):
                pickle.dumps(value, protocol)
    else:
        restored = pickle.loads(pickle.dumps(p, protocol))
        assert (
            restored.array_form
            == pickle.loads(pickle.dumps(source, protocol)).array_form
        )
        assert type(restored) is Permutation


def test_cycle_helpers():
    actual, expected = Cycle(0, 1)(1, 2), SC(0, 1)(1, 2)
    assert actual.list() == expected.list()
    assert str(actual) == str(expected)
    assert repr(actual) == repr(expected)


@pytest.mark.parametrize("seed", [0, 1, 73, -19])
@pytest.mark.parametrize("n", [0, 1, 2, 7, 33])
def test_stdlib_stream_matches_sympy(seed, n):
    state = random.getstate()
    try:
        random.seed(seed)
        expected = SP.random(n).array_form, sp_bits(19)
        expected_state = random.getstate()
        random.seed(seed)
        got = RP.random(n).array_form, rs_bits(19)
        assert got == expected
        assert random.getstate() == expected_state
    finally:
        random.setstate(state)


def test_random_primitive_exception_identity(monkeypatch):
    error = RuntimeError("randbelow callback sentinel")

    def draw(n):
        raise error

    monkeypatch.setattr(random._inst, "_randbelow", draw)
    for operation in (lambda: RP.random(3), lambda: rs_bits(3)):
        with pytest.raises(RuntimeError) as caught:
            operation()
        assert caught.value is error


def test_rmul_preserves_operand_classes():
    class P(RP):
        pass

    a, b = RP(0, 1), P(1, 2)
    assert type(RP.rmul(a, b)) is P
    assert type(RP.rmul(b, a)) is RP
    assert RP.rmul(a, [0, 2, 1]).array_form == SP.rmul(SP(0, 1), [0, 2, 1]).array_form

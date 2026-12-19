"""sympy.combinatorics.prufer, partitions, group_numbers and
schur_number against SymPy."""

import copy
import importlib
import inspect

import pytest
import sympy
import sympy.combinatorics.group_numbers
import sympy.combinatorics.partitions
import sympy.combinatorics.prufer
import sympy.combinatorics.schur_number
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.combinatorics.group_numbers as _bela_sympy_combinatorics_group_numbers  # noqa: F401 - load the submodule
import sympy_bela.sympy.combinatorics.partitions as _bela_sympy_combinatorics_partitions  # noqa: F401 - load the submodule
import sympy_bela.sympy.combinatorics.prufer as _bela_sympy_combinatorics_prufer  # noqa: F401 - load the submodule
import sympy_bela.sympy.combinatorics.schur_number as _bela_sympy_combinatorics_schur_number  # noqa: F401 - load the submodule
from sympy import Symbol as SourceSymbol
from sympy.combinatorics import Prufer as ST
from sympy.combinatorics import Prufer as SourcePrufer
from sympy.combinatorics.group_numbers import _holder_formula as source_holder
from sympy.combinatorics.schur_number import SchurNumber as SourceSchur
from sympy_bela.sympy import Symbol
from sympy_bela.sympy.combinatorics import Prufer
from sympy_bela.sympy.combinatorics import Prufer as RT
from sympy_bela.sympy.combinatorics.group_numbers import _holder_formula
from sympy_bela.sympy.combinatorics.schur_number import SchurNumber

TREES = [
    "[[0, 1], [0, 2], [0, 3]]",
    "[[2, 4], [1, 4], [1, 3], [0, 5], [0, 4]]",
    "[(0, 1), (1, 5), (0, 3), (0, 2), (2, 6), (4, 7), (2, 4)]",
]
SEQS = ["[]", "[0]", "[3, 3, 1]", "[4, 1, 4, 0]", "[6, 6, 6, 6]"]
PRUFER = ["prufer_repr", "tree_repr", "nodes", "rank", "size", "next().tree_repr"]

CASES = (
    [f"Prufer({t}).{m}" for t in TREES + SEQS for m in PRUFER]
    + [
        "Prufer.edges([0, 1, 2, 3], [1, 4, 5], [1, 4, 6])",
        "Prufer.edges([1, 2], [3, 4])",
        "Prufer.edges([1, 3], [3, 4])",
        "Prufer.edges([1, 2], [5, 6])",
        "Prufer.unrank(100, 6).prufer_repr",
        "Prufer.to_prufer([[0, 1], [1, 2], [1, 3]], 4)",
        "Prufer.to_tree([2, 2])",
        "Prufer([[1, 2], [3, 4]])",
        "Prufer([[2, 3], [3, 4]])",
        "Prufer([[]])",
        "Prufer([[0, 1], [0, 2]])",
    ]
    + [f"RGS_unrank({r}, {m})" for r, m in ((0, 4), (7, 5), (14, 4), (40, 8))]
    + [f"RGS_rank({g})" for g in ("[0, 0, 1, 0, 2]", "[0]", "[0, 1, 2, 3]")]
    + [f"RGS_enum({m})" for m in (-1, 0, 1, 2, 6)]
    + ["RGS_generalized(4)", "RGS_unrank(-1, 3)", "RGS_unrank(3, 0)"]
    + [
        "Partition([1, 2, 3], [4])",
        "Partition([3, 1], [4, 2]).partition",
        "(Partition([1, 2], [3, 4]) + 3).partition",
        "(Partition([1, 2], [3, 4]) - 5).partition",
        "Partition([1, 2, 3], [4]).RGS",
        "Partition([1, 2, 3], [4]).rank",
        "Partition([1, 2, 3], [4]).members",
        "Partition.from_rgs([0, 1, 1, 0], ['a', 'b', 'c', 'd'])",
        "Partition.from_rgs([0, 2], [1, 2])",
        "Partition([1, 1, 2])",
        "Partition(1, 2)",
    ]
    + [
        "IntegerPartition(8, [1, 3, 4]).next_lex().partition",
        "IntegerPartition([5, 1, 1]).prev_lex().partition",
        "IntegerPartition({3: 2, 1: 1}).partition",
        "IntegerPartition([4, 2, 2, 1]).conjugate",
        "IntegerPartition([4, 2, 2, 1]).as_dict()",
        "IntegerPartition(7, [1, 2])",
        "IntegerPartition([1, 0])",
        "str(IntegerPartition([2, 3]))",
        "IntegerPartition([2, 3])",
        "random_integer_partition(10, seed=[1, 3, 2, 1, 5, 1])",
        "random_integer_partition(30, seed=3)",
    ]
    + [
        f"IntegerPartition({p}).{a}"
        for p in ("[3, 2, 1]", "{3: 2, 1: 1}", "[1]")
        for a in ("integer", "partition", "conjugate")
    ]
    + [f"groups_count({n})" for n in (1, 15, 16, 30, 60, 105, 2310, 7**5, 13**7, 96)]
    + [f"is_nilpotent_number({n})" for n in (21, 45, -1)]
    + ["is_abelian_number(99)", "is_cyclic_number(33)", "_holder_formula({2, 3, 5, 7})"]
    + [f"schur_partition({n})" for n in (1, 3, 4, 20, 41, 200)]
    + ["schur_partition(0)", "SchurNumber(4)", "SchurNumber(9).lower_bound()"]
    # unevaluated beyond the known values
    + ["SchurNumber(6)"]
)


def run(M, src):
    ns = {}
    for mod in ("prufer", "partitions", "group_numbers", "schur_number"):
        ns.update(vars(getattr(M.combinatorics, mod)))
    try:
        r = eval(src, ns)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(r, M.Basic):
        return M.srepr(r)
    return repr(r)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


def shape(value):
    if isinstance(value, list):
        return ("list", tuple(shape(v) for v in value))
    return (type(value).__name__, str(value))


@pytest.mark.parametrize("data", [[], [0], [0, 1], [[0, 1], [1, 2], [1, 3]]])
def test_prufer_results_and_integer_provenance(data):
    expected = SourcePrufer(data)
    actual = Prufer(data)
    # Exercise both directions and their cached repeats, not just numeric values.
    for name in (
        "nodes",
        "tree_repr",
        "prufer_repr",
        "rank",
        "size",
        "rank",
        "tree_repr",
    ):
        assert shape(getattr(actual, name)) == shape(getattr(expected, name))
    result = actual.tree_repr
    result.clear()
    assert shape(actual.tree_repr) == shape(expected.tree_repr)


@pytest.mark.parametrize("primes", [[], [2], [2, 3], [2, 3, 5], [3, 5, 7]])
def test_holder(primes):
    primes = set(primes)
    expected = source_holder(primes)
    actual = _holder_formula(primes)
    assert (type(actual).__name__, str(actual)) == (
        type(expected).__name__,
        str(expected),
    )


@pytest.mark.parametrize("n", [6, 7, 8])
def test_schur_lower_bound(n):
    expected = SourceSchur(n).lower_bound()
    actual = SchurNumber(n).lower_bound()
    assert (type(actual).__name__, str(actual)) == (
        type(expected).__name__,
        str(expected),
    )


def test_symbolic_schur_lower_bound():
    assert str(SchurNumber(Symbol("k")).lower_bound()) == str(
        SourceSchur(SourceSymbol("k")).lower_bound()
    )


def owner(root):
    return importlib.import_module(root + ".combinatorics.partitions")


def test_partition_sort_key_signature():
    actual, reference = (owner(root).Partition.sort_key for root in ("sympy_bela", "sympy"))
    assert inspect.signature(actual) == inspect.signature(reference)
    assert not inspect.isfunction(actual)


@pytest.mark.parametrize("blocks", [([],), ([1, 2],), ([1], [2]), ([1, 3], [2, 4])])
@pytest.mark.parametrize("order", [None, "lex", "grlex", "grevlex"])
def test_partition_sort_keys(blocks, order):
    def run(root):
        try:
            obj = owner(root).Partition(*blocks)
        except ValueError as error:
            return type(error).__name__, str(error)
        return str(obj.sort_key(order)), str(obj.sort_key()), obj.rank

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("receiver", [None, 1, []])
def test_partition_sort_key_bad_receiver(receiver):
    def run(root):
        try:
            owner(root).Partition.sort_key(receiver)
        except AttributeError as error:
            return type(error).__name__, str(error)
        pytest.fail("invalid receiver accepted")

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize(
    "tree,n",
    [
        ([[0, 1], [0, 2], [0, 3]], 4),
        ([[1, 2], [0, 1], [0, 3], [0, 4]], 5),
        ([[0, 1]], 2),
    ],
)
def test_to_prufer_preserves_destructive_conversion(tree, n):
    reference = copy.deepcopy(tree)
    actual = copy.deepcopy(tree)
    assert RT.to_prufer(actual, n) == ST.to_prufer(reference, n)
    assert actual == reference


def test_to_tree_keeps_each_equal_label_object():
    from sympy_bela.sympy import Integer

    first, second = Integer(2), 2
    result = RT.to_tree([first, second])
    assert result[0][1] is first
    assert result[1][1] is second

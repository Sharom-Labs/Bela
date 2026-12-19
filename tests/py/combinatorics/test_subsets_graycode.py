"""sympy.combinatorics.subsets and graycode against SymPy."""

import pytest
import sympy
import sympy.combinatorics.graycode
import sympy.combinatorics.subsets
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.combinatorics.graycode as _bela_sympy_combinatorics_graycode  # noqa: F401 - load the submodule
import sympy_bela.sympy.combinatorics.subsets as _bela_sympy_combinatorics_subsets  # noqa: F401 - load the submodule
from sympy.combinatorics.graycode import GrayCode as SourceGrayCode
from sympy.combinatorics.subsets import Subset as SourceSubset
from sympy_bela.sympy.combinatorics.graycode import GrayCode
from sympy_bela.sympy.combinatorics.subsets import Subset, ksubsets

SUP = "['a', 'b', 'c', 'd', 'e']"
SUBSETS = ["[]", "['a']", "['c', 'd']", "['e', 'b']", "['a', 'b', 'c', 'd', 'e']"]
METHODS = [
    "next_binary().subset",
    "prev_binary().subset",
    "next_lexicographic().subset",
    "prev_lexicographic().subset",
    "next_gray().subset",
    "prev_gray().subset",
    "rank_binary",
    "rank_lexicographic",
    "rank_gray",
    "cardinality",
    "size",
]

CASES = (
    [f"Subset({s}, {SUP}).{m}" for s in SUBSETS for m in METHODS]
    + [f"Subset.unrank_binary({r}, {SUP}).subset" for r in (0, 5, 31, 32)]
    + [f"Subset.unrank_gray({r}, {SUP}).subset" for r in (0, 7, 31)]
    + [
        f"Subset.bitlist_from_subset(['b', 'e'], {SUP})",
        f"Subset.subset_indices(['e', 'a'], {SUP})",
        f"Subset.subset_indices(['x'], {SUP})",
        "Subset(['a', 'b'], ['a'])",
        "Subset(['z'], ['a', 'b'])",
        "Subset.subset_from_bitlist(['a', 'b'], '010')",
        "list(ksubsets([1, 2, 3, 4], 3))",
        "list(GrayCode(4).generate_gray())",
        "list(GrayCode(4).generate_gray(start='0110'))",
        "list(GrayCode(4).generate_gray(rank=5))",
        "[GrayCode(5, rank=r).current for r in (0, 3, 17, 31, 40)]",
        "[GrayCode(5, start=s).rank for s in ('00000', '10101', '11111', '011')]",
        "GrayCode(3).next(-1).current",
        "GrayCode(3, rank=2).next(3).current",
        "GrayCode.unrank(6, 21)",
        "bin_to_gray('1011001')",
        "gray_to_bin('1110101')",
        "get_subset_from_bitstring('abcde', '10110')",
        "list(graycode_subsets([1, 2, 3]))",
        "GrayCode(0)",
        "GrayCode(2, start='101')",
        "list(GrayCode(3).generate_gray(start='1111'))",
        "GrayCode(4)",
        "GrayCode(4, rank=3).selections",
    ]
)


def run(M, src):
    ns = dict(vars(M.combinatorics.subsets))
    ns.update(vars(M.combinatorics.graycode))
    try:
        r = eval(src, ns)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"
    return repr(r)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


def test_skip():
    def walk(M):
        g = M.combinatorics.graycode.GrayCode(3)
        got = []
        for i in g.generate_gray():
            if i.endswith("1"):
                g.skip()
            got.append((i, g.current))
        return got, g.current

    assert walk(sympy_bela) == walk(sympy)


@pytest.mark.parametrize("hints", [{}, {"start": "010"}, {"rank": 2}])
def test_traversal_current_skip_and_reset(hints):
    actual, expected = GrayCode(3), SourceGrayCode(3)
    ai, ei = actual.generate_gray(**hints), expected.generate_gray(**hints)
    assert next(ai) == next(ei)
    assert actual.current == expected.current
    actual.skip()
    expected.skip()
    assert list(ai) == list(ei)
    assert actual.current == expected.current == "000"
    assert list(ai) == []


def test_interleaved_iterators():
    actual, expected = GrayCode(3), SourceGrayCode(3)
    ai, aj = actual.generate_gray(), actual.generate_gray(start="010")
    ei, ej = expected.generate_gray(), expected.generate_gray(start="010")
    for a, e in ((ai, ei), (aj, ej), (ai, ei), (aj, ej)):
        assert next(a) == next(e)
        assert actual.current == expected.current


@pytest.mark.parametrize("subset", [[], [0], [0, 2], [0, 1, 2]])
def test_subset_cached_ranks(subset):
    actual, source = Subset(subset, [0, 1, 2]), SourceSubset(subset, [0, 1, 2])
    assert actual.rank_binary == source.rank_binary
    assert actual.rank_gray == source.rank_gray
    assert actual.rank_lexicographic == source.rank_lexicographic
    assert Subset.subset_indices(subset, [0, 1, 2]) == SourceSubset.subset_indices(
        subset, [0, 1, 2]
    )


def test_ksubsets_lazy_position_order_and_duplicates():
    a, b = [], []
    pool = [a, b, a]
    it = ksubsets(pool, 2)
    assert iter(it) is it
    first = next(it)
    assert first[0] is a and first[1] is b
    rest = list(it)
    assert rest[0][0] is a and rest[0][1] is a
    assert rest[1][0] is b and rest[1][1] is a
    assert list(ksubsets("abc", 2)) == [("a", "b"), ("a", "c"), ("b", "c")]

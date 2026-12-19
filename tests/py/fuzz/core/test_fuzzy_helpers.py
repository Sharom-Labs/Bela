"""The fuzzy-logic helpers of ``sympy_bela.core.logic`` against
``sympy.core.logic`` on non-boolean values, SymPy booleans and lazily
consumed iterators (bela had a second, divergent copy in a private
``sympy_bela.fuzzy`` module)."""

import itertools

import sympy
import sympy.core.logic as sl
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.core.logic as rl

NAMES = ["fuzzy_and", "fuzzy_or", "fuzzy_xor", "fuzzy_nand", "_torf", "_fuzzy_group"]
VALUES = [True, False, None, 1, 0, 2, "x"]


def native(v, m):
    """``'x'`` stands for a Symbol, ``2`` for ``S.true``."""
    if v == "x":
        return m.Symbol("x")
    if v == 2:
        return m.S.true
    return v


def test_sequences_match_sympy():
    for n in range(4):
        for seq in itertools.product(VALUES, repeat=n):
            for name in NAMES:
                want = getattr(sl, name)([native(v, sympy) for v in seq])
                got = getattr(rl, name)([native(v, sympy_bela) for v in seq])
                assert got is want, (name, seq)


def test_single_values():
    for v in VALUES:
        for name in ("fuzzy_bool", "fuzzy_not"):
            want = getattr(sl, name)(native(v, sympy))
            assert getattr(rl, name)(native(v, sympy_bela)) is want


def test_quick_exit_and_laziness():
    assert rl._fuzzy_group([False, False, True], quick_exit=1) is None
    assert rl._fuzzy_group([False, True], 1) is False

    seen = []

    def gen():
        for v in (True, False, None):
            seen.append(v)
            yield v

    assert rl.fuzzy_and(gen()) is False
    assert seen == [True, False]
    seen.clear()
    assert rl.fuzzy_or(x for x in [False, True, None]) is True

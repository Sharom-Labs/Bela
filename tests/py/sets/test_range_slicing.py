"""``Range[slice]`` against SymPy for finite, infinite and symbolic ranges
(the slicing runs in Rust)."""

import itertools

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def ranges(m):
    n = m.Symbol("n", integer=True)
    o = m.oo
    return [
        m.Range(10),
        m.Range(3, 20, 4),
        m.Range(10, -5, -3),
        m.Range(0),
        m.Range(5, 5),
        m.Range(0, o, 2),
        m.Range(-o, 1),
        m.Range(1, -o, -2),
        m.Range(o, 0, -1),
        m.Range(-o, o),
        m.Range(n, n + 7, 2),
        m.Range(n, o),
    ]


BOUNDS = [None, -3, -1, 0, 1, 2, 5, 30]
STEPS = [None, -2, -1, 1, 2, 3, 0]


def outcome(f):
    try:
        return ("ok", str(f()))
    except Exception as e:  # noqa: BLE001 (the exception is compared)
        return (type(e).__name__, str(e))


@pytest.mark.parametrize("k", range(len(ranges(sympy))))
def test_slices_match_sympy(k):
    rs, sp = ranges(sympy_bela)[k], ranges(sympy)[k]
    for a, b, s in itertools.product(BOUNDS, BOUNDS, STEPS):
        sl = slice(a, b, s)
        got = outcome(lambda sl=sl: rs[sl])
        assert got == outcome(lambda sl=sl: sp[sl]), (sp, sl)


def test_sympy_integer_bounds_and_identity():
    r = sympy_bela.Range(-sympy_bela.oo, 1)
    assert r[sympy_bela.Integer(0) :: sympy_bela.Integer(1)] is r
    assert str(r[: sympy_bela.Integer(-2)]) == str(sympy.Range(-sympy.oo, 1)[:-2])
    assert str(sympy_bela.Range(0, sympy_bela.oo, 2)[0:]) == "Range(0, 0, 1)"  # as SymPy
    f = sympy_bela.Range(10)
    assert str(f[sympy_bela.Integer(2) : sympy_bela.Integer(8) : 3]) == "Range(2, 8, 3)"


def test_integer_index_and_iteration_have_distinct_pinned_semantics():
    for module in (sympy, sympy_bela):
        # These indexing quirks must not be 'fixed' by changing lazy iteration.
        assert module.Range(3)[3] == 3
        with pytest.raises(IndexError, match="Range index out of range"):
            module.Range(0, module.oo)[1]
        assert module.Range(-module.oo, 5)[-2] == 3
        assert list(itertools.islice(module.Range(0, module.oo), 3)) == [0, 1, 2]

"""The small dense functions' shortcut over Python lists (``Fast::Dense``)
returns what SymPy's code returns: the same values and types, the given
list itself where SymPy returns it, and SymPy's errors."""

import itertools

import pytest
import sympy
import sympy.polys.densearith as sa
import sympy.polys.densebasic as sb
import sympy.polys.densetools as st
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.polys.densearith as ra
import sympy_bela.sympy.polys.densebasic as rb
import sympy_bela.sympy.polys.densetools as rt

BIG = 2**70

DUPS = [
    [],
    [0],
    [1],
    [0, 0],
    [0, 1, 2],
    [1, 2],
    [3],
    [1, 2, 3, 4, 5, 6, 7, 8],
    [3, 4, 5, 6, 7, 8, 9, 10],
    [-1, 0, 5],
    [BIG, 1],
    [1, BIG],
    [2**62, 2**62],
    [True, 2],
    [False, 1],
    (1, 2),
    (),
    (0, 1),
]

DMPS = [
    ([], 0),
    ([[]], 1),
    ([[], [1, 2]], 1),
    ([[1], [2, 3]], 1),
    ([[0], [1]], 1),
    ([[[]]], 2),
    ([[[]], [[1]]], 2),
    ([[], []], 1),
    (([], [1]), 1),
    ([[1, 2]], 1),
    ([[]], 2),
    ([1, 2], 0),
]


def outcome(f, *args):
    try:
        r = f(*args)
    except Exception as e:  # noqa: BLE001 - compared with SymPy's
        return ("raise", type(e).__name__, str(e))
    return ("value", type(r).__name__, repr(r), [a is r for a in args])


def same(name, args):
    sym = {
        "dup_LC": sb,
        "dup_TC": sb,
        "dup_degree": sb,
        "dmp_degree": sb,
        "dmp_strip": sb,
    }
    if name in sym:
        s, r = getattr(sb, name), getattr(rb, name)
    elif name == "dup_eval":
        s, r = st.dup_eval, rt.dup_eval
    else:
        s, r = getattr(sa, name), getattr(ra, name)
    sargs = [sympy.ZZ if a == "ZZ" else sympy.QQ if a == "QQ" else a for a in args]
    rargs = [sympy_bela.ZZ if a == "ZZ" else sympy_bela.QQ if a == "QQ" else a for a in args]
    assert outcome(r, *rargs) == outcome(s, *sargs), (name, args)


@pytest.mark.parametrize("f", DUPS, ids=repr)
@pytest.mark.parametrize("K", ["ZZ", "QQ"])
def test_lc_tc_degree(f, K):
    same("dup_LC", (f, K))
    same("dup_TC", (f, K))
    same("dup_degree", (f,))


@pytest.mark.parametrize(("f", "u"), DMPS, ids=repr)
def test_dmp_degree_strip(f, u):
    same("dmp_degree", (f, u))
    same("dmp_strip", (f, u))


@pytest.mark.parametrize(("f", "g"), list(itertools.product(DUPS, DUPS)), ids=repr)
def test_add_sub(f, g):
    same("dup_add", (f, g, "ZZ"))
    same("dup_sub", (f, g, "ZZ"))


@pytest.mark.parametrize("f", DUPS, ids=repr)
@pytest.mark.parametrize("c", [0, 1, 3, -2, BIG, True, False, 0.5])
def test_mul_ground_eval(f, c):
    same("dup_mul_ground", (f, c, "ZZ"))
    same("dup_eval", (f, c, "ZZ"))
    same("dup_eval", (f, c, "QQ"))


def test_eval_overflow_to_big_ints():
    f = [2**40, 2**40, 2**40]
    same("dup_eval", (f, 2**30, "ZZ"))
    same("dup_eval", (f, -(2**62), "ZZ"))


def test_errors_of_operators():
    for f in (ra.dup_add, sa.dup_add):
        with pytest.raises(TypeError):
            f([1, "a"], [2, 3], sympy.ZZ)


def test_horner_reads_coefficients_from_the_live_list():
    coefficients = [1, 2]

    class Point:
        def __rmul__(self, accumulated):
            if accumulated == 0:
                coefficients.append(3)
            return accumulated * 2

    assert rt.dup_eval(coefficients, Point(), sympy_bela.ZZ) == 11

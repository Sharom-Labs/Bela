"""Where an inner `Piecewise` has no value, the outer one has none either."""

from sympy_bela.sympy import Piecewise, integrate, nan, piecewise_fold, simplify, symbols

x, y = symbols("x y", real=True)
GAP = Piecewise((Piecewise((1, x > 0)), x < 3), (5, True))


def test_fold():
    folded = piecewise_fold(GAP)
    assert folded.subs(x, -1) is nan
    assert folded.subs(x, 1) == 1
    assert folded.subs(x, 4) == 5


def test_integral():
    assert integrate(GAP, (x, -2, -1)) is nan
    # 1 from 1 to 3, and 5 from 3 to 4
    assert integrate(GAP, (x, 1, 4)) == 7


def test_covered_part_stays_plain():
    two = Piecewise((0, x < 0), (1, x >= 0))
    three = Piecewise((0, x < 0), (1, (x >= 0) & (x < 1)), (2, x >= 1))
    for inner in (two, three):
        folded = piecewise_fold(Piecewise((inner, x < 3), (5, True)))
        assert not folded.has(nan)


def test_simplify_keeps_the_gap():
    for condition in (x > 1, x > y):
        e = simplify(Piecewise((0, condition)))
        assert e.subs({x: 2, y: 1}) == 0
        assert e.subs({x: 0, y: 1}) is nan


def test_a_pair_that_covers_the_outer_condition_stays_first():
    z = symbols("z", real=True)
    either = (x > 0) | (y > 0)
    inner = Piecewise((1, either), (2, z > 1))
    e = Piecewise((inner, either & (z > 0)), (5, True))
    for evaluate in (True, None):
        folded = piecewise_fold(e, evaluate=evaluate)
        assert folded.subs({x: 1, y: 1, z: 2}) == 1
        assert folded.subs({x: 1, y: 1, z: -1}) == 5

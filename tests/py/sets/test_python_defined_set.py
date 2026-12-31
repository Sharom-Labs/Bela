"""Sets defined in Python take part in every operation, as in SymPy."""

import copy
import pickle

import pytest
import sympy_bela.sympy as sp

x, y = sp.symbols("x y")
UNIT = sp.Interval(0, 3)
FEW = sp.FiniteSet(1, 2, 4)


class Odd(sp.Set):
    def __new__(cls):
        return sp.Basic.__new__(cls)

    def _contains(self, other):
        return other.is_odd if other.is_Integer else None


class ThirdOfIntegers(sp.Set):
    """1, 4, 7, ... with the constructor of ``Set``."""

    def _contains(self, other):
        return sp.S(int(other) % 3 == 1) if other.is_Integer else None


class Bounded(sp.Set):
    _inf = sp.S(2)
    _sup = sp.S(5)
    _measure = sp.S(3)
    is_empty = False

    def _contains(self, other):
        return sp.And(other >= 2, other <= 5)


class Pair(sp.Set):
    is_finite_set = True
    is_iterable = True

    def __iter__(self):
        return iter([sp.S(1), sp.S(2)])

    def _contains(self, other):
        return other in (1, 2)


class Above(sp.Set):
    def __new__(cls, bound):
        return sp.Basic.__new__(cls, sp.sympify(bound))

    def _contains(self, other):
        return super()._contains(other) if other == 0 else other > self.args[0]


class Unknown(sp.Set):
    pass


class Broken(sp.Set):
    def _contains(self, other):
        raise KeyError("mine")


THIRD = ThirdOfIntegers()


def test_membership():
    assert 3 in Odd()
    assert 4 not in Odd()
    assert Odd().contains(3) is sp.true


def test_undecided_membership():
    with pytest.raises(TypeError, match="did not evaluate to a bool: None"):
        sp.Symbol("x") in Odd()  # noqa: B015


def test_class_without_a_constructor_keeps_its_identity():
    assert type(THIRD) is ThirdOfIntegers
    assert str(THIRD) == "ThirdOfIntegers()"
    assert THIRD != Bounded()
    assert ThirdOfIntegers() == THIRD


def test_contains_asks_the_class():
    assert sp.Contains(4, THIRD) is sp.true
    assert sp.Contains(5, THIRD) is sp.false
    assert sp.Contains(x, THIRD).args == (x, THIRD)
    assert sp.Contains(x, THIRD).subs(x, 4) is sp.true
    assert sp.Contains(x, THIRD).as_set() == THIRD


def test_union():
    both = sp.Union(THIRD, UNIT)
    assert set(both.args) == {THIRD, UNIT} == set((THIRD + UNIT).args)
    assert both.contains(7) is sp.true
    assert both.contains(8) is sp.false
    assert set(sp.Union(THIRD, FEW).args) == {THIRD, sp.FiniteSet(2)}
    assert sp.Union(THIRD, sp.EmptySet) == THIRD == sp.Union(THIRD, THIRD)
    assert len(sp.Union(THIRD, Bounded()).args) == 2


def test_intersection_and_complement():
    assert sp.Intersection(THIRD, FEW) == sp.FiniteSet(1, 4)
    both = sp.Intersection(THIRD, UNIT)
    assert set(both.args) == {THIRD, UNIT}
    assert both.contains(1) is sp.true
    assert both.contains(4) is sp.false
    assert FEW - THIRD == sp.FiniteSet(2)
    assert (UNIT - THIRD).args == (UNIT, THIRD)
    assert sp.Complement(THIRD, THIRD) is sp.EmptySet


def test_condition_set_and_solveset():
    some = sp.ConditionSet(x, x > 1, THIRD)
    assert some.base_set == THIRD
    assert some.contains(4) is sp.true
    assert some.contains(1) is sp.false
    assert sp.ConditionSet(x, True, THIRD) == THIRD
    assert sp.solveset(x**2 - 16, x, THIRD) == sp.FiniteSet(4)


def test_products_images_and_subsets():
    assert sp.ProductSet(THIRD, UNIT).contains((1, 1)) is sp.true
    assert sp.ProductSet(THIRD, UNIT).contains((2, 1)) is sp.false
    assert sp.ImageSet(sp.Lambda(x, x**2), THIRD).contains(16) is sp.true
    assert sp.FiniteSet(1, 4).is_subset(THIRD) is True
    assert FEW.is_subset(THIRD) is False
    assert THIRD.is_subset(UNIT) is None
    assert THIRD.is_subset(sp.S.UniversalSet) is True
    assert UNIT.is_subset(sp.S.UniversalSet) is True


def test_bounds_and_measure_come_from_the_class():
    assert (Bounded().inf, Bounded().sup, Bounded().measure) == (2, 5, 3)
    both = sp.Union(Bounded(), UNIT)
    assert (both.inf, both.sup, both.is_empty) == (0, 5, False)
    with pytest.raises(NotImplementedError):
        THIRD.inf  # noqa: B018


def test_elements_come_from_the_class():
    assert sp.Intersection(Pair(), UNIT).is_finite_set is True
    assert list(sp.Intersection(Pair(), FEW)) == [1, 2]
    assert set(sp.Union(Pair(), FEW)) == {1, 2, 4}
    with pytest.raises(TypeError, match="not iterable"):
        iter(THIRD)


def test_arguments_are_substituted():
    assert Above(y).subs(y, 4) == Above(4)
    assert sp.Union(Above(y), UNIT).subs(y, 4) == sp.Union(Above(4), UNIT)
    assert Above(y).contains(5) == (sp.S(5) > y)


@pytest.mark.parametrize("source", [Unknown(), Above(1)])
def test_undefined_membership_raises(source):
    with pytest.raises(NotImplementedError):
        sp.Contains(0, source)
    with pytest.raises(NotImplementedError):
        sp.Intersection(source, sp.FiniteSet(0))


def test_an_exception_of_the_class_reaches_the_caller():
    with pytest.raises(KeyError, match="mine"):
        sp.Contains(1, Broken())
    with pytest.raises(KeyError, match="mine"):
        sp.Intersection(Broken(), FEW)


class Named(sp.FiniteSet):
    pass


class Stretch(sp.Interval):
    pass


@pytest.mark.parametrize(
    "rebuild",
    [copy.copy, copy.deepcopy, lambda s: pickle.loads(pickle.dumps(s))],
    ids=["copy", "deepcopy", "pickle"],
)
@pytest.mark.parametrize(
    "make",
    [
        lambda: Named(1, x, 3),
        lambda: Stretch(0, y, True, False),
        Unknown,
        lambda: Above(3),
    ],
    ids=["FiniteSet", "Interval", "Set", "Set-with-arguments"],
)
def test_a_copy_is_of_the_same_class(make, rebuild):
    original = make()
    made = rebuild(original)
    assert type(made) is type(original)
    assert made == original and made.args == original.args

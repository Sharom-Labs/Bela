"""Solution sets in one variable, as pieces that relations can express."""

import operator
from dataclasses import dataclass, field

from sympy_bela import sympy as bela

EVERY_REAL = ("every real number",)
EVERY_NUMBER = ("every number",)

_COMPARE = {
    operator.lt: lambda d: d.is_negative,
    operator.le: lambda d: d.is_nonpositive,
    operator.gt: lambda d: d.is_positive,
    operator.ge: lambda d: d.is_nonnegative,
    operator.eq: lambda d: d.is_zero,
    operator.ne: lambda d: None if d.is_zero is None else not d.is_zero,
}
_UNSOLVED = (NotImplementedError, ValueError, TypeError, ArithmeticError)
# As many integers of an interval are listed one by one.
_MOST_INTEGERS = 200
_NO_NUMBERS = (bela.nan, bela.zoo, bela.oo, -bela.oo)


def all_of(truths):
    """`True`, `False`, or `None` for "not known"."""
    truths = list(truths)
    if any(t is False for t in truths):
        return False
    return True if all(truths) else None


@dataclass
class Target:
    """What is known about a variable that is solved for."""

    facts: dict = field(default_factory=dict)
    bounds: list = field(default_factory=list)

    def admits(self, value, real=False):
        """Whether the variable can have this value."""
        words = [w for w in _WORDS if self.facts.get(w)]
        real = real or bool(self.facts.get("real"))
        if value.is_finite is False:
            return False
        checks = []
        if real:
            checks.append(is_real(value))
        checks += [getattr(value, f"is_{word}") for word in words]
        checks += [compare(value, op, bound) for op, bound in self.bounds]
        return all_of(checks)

    def interval(self):
        """The real numbers that satisfy the bounds."""
        allowed = bela.S.Reals
        for op, bound in self.bounds:
            allowed = allowed.intersect(_HALF_LINES[op](bound))
        return allowed


_WORDS = ("integer", "even", "odd", "rational", "irrational", "imaginary")
_HALF_LINES = {
    operator.lt: lambda b: bela.Interval.open(-bela.oo, b),
    operator.le: lambda b: bela.Interval(-bela.oo, b),
    operator.gt: lambda b: bela.Interval.open(b, bela.oo),
    operator.ge: lambda b: bela.Interval(b, bela.oo),
    operator.eq: lambda b: bela.FiniteSet(b),
    operator.ne: lambda b: bela.S.Reals - bela.FiniteSet(b),
}


def is_real(value):
    if value.is_real is not None:
        return value.is_real
    imaginary = bela.im(value)
    if imaginary.is_zero is None:
        imaginary = bela.simplify(imaginary)
    return imaginary.is_zero


def compare(value, op, bound):
    """`value op bound`, or `None` if it cannot be decided."""
    if op is not operator.ne:
        real = is_real(value)
        if not real:
            return real
    if bound.is_infinite:
        return _COMPARE[op](-bound)
    difference = value - bound
    truth = _COMPARE[op](difference)
    if truth is None and not difference.is_number:
        truth = _COMPARE[op](bela.simplify(difference))
    return truth


def vanishes(expression, symbol, value):
    """Whether an expression is 0 at a value: a check of a solution."""
    result = expression.subs(symbol, value)
    if result.has(*_NO_NUMBERS):
        return False
    if result.is_zero:
        return True
    if not result.is_number:
        return bela.simplify(result).is_zero
    size = abs(complex(result.evalf(20, chop=False)))
    if size > 1e-9:
        # Rounding errors of Floats grow with the terms.
        terms = [abs(complex(t.evalf(20))) for t in bela.Add.make_args(result)]
        return False if not result.has(bela.Float) else size < 1e-9 * max(1, *terms)
    return True


@dataclass
class Pieces:
    """Pieces of a solution set, and whether these are all of it."""

    found: list
    complete: bool = True


class Unsure(Exception):
    """A part of a set that relations cannot express, or that is not decided."""


class Problem:
    """Relations in one symbol that hold together."""

    def __init__(self, symbol, target, real):
        self.symbol = symbol
        self.target = target
        self.real = real
        self.domain = bela.S.Reals if real else bela.S.Complexes

    def solve(self, relations):
        """`Pieces`, or `None` if the relations are all that can be said."""
        kept = []
        for relation in relations:
            truth = self._without_symbol(relation)
            if truth is False:
                return Pieces([])
            if truth is None:
                return None
            if truth is not True:
                kept.append(relation)
        if not kept:
            return Pieces(self._everything())
        try:
            sets = [self._set(relation) for relation in kept]
            total = sets[0]
            if len(sets) > 1:
                total = self._common(sets)
            return Pieces(self._pieces(total, kept))
        except (Unsure, *_UNSOLVED):
            return self._some(kept)

    def _without_symbol(self, relation):
        """The truth of a relation without the symbol, else the relation."""
        if self.symbol in relation.free_symbols:
            return relation
        if isinstance(relation, (bela.Eq, bela.Ne)):
            difference = relation.lhs - relation.rhs
            zero = difference.is_zero or bela.simplify(difference).is_zero
            # A condition on parameters does not hold for most of them.
            return bool(zero) == isinstance(relation, bela.Eq)
        truth = relation.doit()
        return bool(truth) if truth in (bela.true, bela.false) else None

    def _everything(self):
        if not self.real:
            return [EVERY_NUMBER]
        return [EVERY_REAL]

    def _set(self, relation):
        """The solution set of one relation, before what is assumed."""
        if not isinstance(relation, bela.Eq):
            return bela.solveset(relation, self.symbol, self.domain)
        expression = relation.lhs - relation.rhs
        if expression.free_symbols != {self.symbol}:
            generic = self._generic_roots(expression)
            if generic is not None:
                return generic
        return bela.solveset(expression, self.symbol, self.domain)

    def _generic_roots(self, expression):
        """All roots of a rational function with parameters, if known."""
        top, bottom = bela.fraction(bela.together(expression))
        if not (top.is_polynomial(self.symbol) and bottom.is_polynomial(self.symbol)):
            return None
        polynomial = bela.Poly(top, self.symbol)
        roots = bela.roots(polynomial)
        if sum(roots.values()) != polynomial.degree():
            raise Unsure
        kept = [
            root
            for root in roots
            if bela.simplify(bottom.subs(self.symbol, root)).is_zero is not True
        ]
        return bela.FiniteSet(*kept)

    def _common(self, sets):
        finite = [s for s in sets if isinstance(s, bela.FiniteSet)]
        if not finite:
            total = sets[0]
            for other in sets[1:]:
                total = total.intersect(other)
            if total.has(bela.ImageSet):
                raise Unsure
            return total
        kept = []
        for value in finite[0]:
            truth = all_of(_member(s, value) for s in sets if s is not finite[0])
            if truth is None:
                raise Unsure
            if truth:
                kept.append(value)
        return bela.FiniteSet(*kept)

    def _pieces(self, total, relations):
        if total is bela.S.Complexes:
            if self.target.bounds or any(self.target.facts.get(w) for w in _WORDS):
                raise Unsure
            return self._everything()
        if self.real and _made_of_intervals(total):
            allowed = self.target.interval()
            total = total.intersect(allowed)
            if total == allowed:
                return self._everything()
        parts = total.args if isinstance(total, bela.Union) else (total,)
        found = []
        for part in parts:
            found += self._part(part, relations)
        return found

    def _part(self, part, relations):
        if part is bela.S.EmptySet:
            return []
        if isinstance(part, bela.FiniteSet):
            return [
                ("value", v)
                for v in part
                if self._keep(v) and self._check(v, relations)
            ]
        if isinstance(part, bela.Interval) and self.real:
            return self._interval(part)
        if isinstance(part, bela.ImageSet):
            return self._family(part, relations)
        if isinstance(part, bela.ConditionSet):
            return self._generic(part, relations)
        if isinstance(part, bela.Complement):
            inner, removed = part.args
            if isinstance(inner, bela.FiniteSet) and isinstance(
                removed, bela.FiniteSet
            ):
                kept = [v for v in inner if not any(_same(v, r) for r in removed)]
                return self._part(bela.FiniteSet(*kept), relations)
        raise Unsure

    def _keep(self, value):
        truth = self.target.admits(value, self.real)
        if truth is None:
            raise Unsure
        return truth

    def _check(self, value, relations):
        for relation in relations:
            if isinstance(relation, bela.Eq) and not vanishes(
                relation.lhs - relation.rhs, self.symbol, value
            ):
                raise Unsure
        return True

    def _interval(self, part):
        low, high = part.start, part.end
        whole = self.target.facts.get("integer") or any(
            self.target.facts.get(w) for w in ("even", "odd")
        )
        length = high - low
        if whole and length.is_number and length < _MOST_INTEGERS:
            numbers = range(int(bela.ceiling(low)), int(bela.floor(high)) + 1)
            return [
                ("value", bela.Integer(n))
                for n in numbers
                if part.contains(n) == bela.true and self._keep(bela.Integer(n))
            ]
        return [("interval", low, high, bool(part.left_open), bool(part.right_open))]

    def _family(self, part, relations):
        """One solution for each integer."""
        function, *bases = part.args
        if bases != [bela.S.Integers] or len(function.variables) != 1:
            raise Unsure
        [old] = function.variables
        number = bela.Dummy("k", integer=True)
        value = function.expr.subs(old, number)
        if not self._keep(value):
            return []
        for sample in (-7, -2, -1, 0, 1, 2, 7):
            one = value.subs(number, sample)
            if one.has(*_NO_NUMBERS):
                raise Unsure
            self._check(one, relations)
        return [("value", value)]

    def _generic(self, part, relations):
        """A set under a condition on the parameters."""
        condition = part.condition
        if self.symbol in condition.free_symbols or part.sym in condition.free_symbols:
            raise Unsure
        if isinstance(condition, bela.Eq):
            return []
        if isinstance(condition, bela.Ne):
            return self._part(part.base_set, relations)
        raise Unsure

    def _some(self, relations):
        """Solutions that are found another way, without a claim to be all."""
        equations = [r for r in relations if isinstance(r, bela.Eq)]
        if not equations:
            return None
        try:
            values = bela.solve(equations[0].lhs - equations[0].rhs, self.symbol)
        except _UNSOLVED:
            return None
        found = []
        for value in values:
            if not isinstance(value, bela.Expr) or self.symbol in value.free_symbols:
                continue
            try:
                good = self.target.admits(value, self.real) and all(
                    vanishes(r.lhs - r.rhs, self.symbol, value)
                    if isinstance(r, bela.Eq)
                    else r.subs(self.symbol, value).doit() == bela.true
                    for r in relations
                )
            except _UNSOLVED:
                continue
            if good and ("value", value) not in found:
                found.append(("value", value))
        return Pieces(found, complete=False) if found else None


def _same(a, b):
    return a == b or bool(bela.simplify(a - b).is_zero)


def _member(total, value):
    truth = total.contains(value)
    return bool(truth) if truth in (bela.true, bela.false) else None


def _made_of_intervals(total):
    parts = total.args if isinstance(total, bela.Union) else (total,)
    return any(isinstance(part, bela.Interval) for part in parts) and all(
        isinstance(part, (bela.Interval, bela.FiniteSet)) for part in parts
    )

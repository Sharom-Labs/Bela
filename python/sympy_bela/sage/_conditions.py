"""Conditions on parameters: what the assumptions decide, and what is redundant."""

import operator

from sympy_bela import sympy as bela

_HALF_LINES = {
    operator.lt: lambda b: bela.Interval.open(-bela.oo, b),
    operator.le: lambda b: bela.Interval(-bela.oo, b),
    operator.gt: lambda b: bela.Interval.open(b, bela.oo),
    operator.ge: lambda b: bela.Interval(b, bela.oo),
    operator.eq: lambda b: bela.FiniteSet(b),
    operator.ne: lambda b: bela.S.Reals - bela.FiniteSet(b),
}
_UNDECIDED = (NotImplementedError, ValueError, TypeError, ArithmeticError)


def interval(bounds, allowed=bela.S.Reals):
    """The real numbers that satisfy the bounds."""
    for op, bound in bounds:
        allowed = allowed.intersect(_HALF_LINES[op](bound))
    return allowed


class Conditions:
    """Simplifies conditions with the bounds that the session assumes.

    Bela's symbols know only the sign of a variable, not `a > 1` or
    `abs(a) < 1`.
    """

    def __init__(self, assumptions, names):
        self.bounds, self.sizes = assumptions.bounds, assumptions.sizes
        self.names = names

    def within(self, expression):
        """The expression with all its case distinctions simplified."""
        if not isinstance(expression, bela.Basic):
            return expression
        cases = sorted(expression.atoms(bela.Piecewise), key=bela.count_ops)
        changes = {}
        for case in cases:
            inner = case.xreplace(changes)
            if isinstance(inner, bela.Piecewise):
                inner = self.piecewise(inner)
            if inner != case:
                changes[case] = inner
        return expression.xreplace(changes) if changes else expression

    def piecewise(self, obj):
        """The value, or a `Piecewise` without the clauses that never hold."""
        clauses, seen = [], []
        for value, condition in obj.args:
            condition = _new_parts(self.simplify(condition), seen)
            if condition is bela.false:
                continue
            clauses.append((value, condition))
            if condition is bela.true:
                break
        if clauses and clauses[0][1] is bela.true:
            return clauses[0][0]
        return bela.Piecewise(*clauses, evaluate=False) if clauses else bela.nan

    def simplify(self, condition):
        if isinstance(condition, (bela.And, bela.Or)):
            parts = [self.simplify(part) for part in condition.args]
            if isinstance(condition, bela.And):
                parts = _without_consequences(list(map(_oriented, parts)))
            return _absorbed(condition.func, parts)
        if isinstance(condition, bela.Not):
            return bela.Not(self.simplify(condition.args[0]))
        if isinstance(condition, bela.core.relational.Relational):
            return self._relation(condition)
        return condition

    def _relation(self, relation):
        for symbol in relation.free_symbols:
            if not self.names.is_free(symbol):
                continue
            name = symbol.name
            subjects = []
            if name in self.sizes:
                size = interval(self.sizes[name], bela.Interval(0, bela.oo))
                subjects.append((bela.Abs(symbol), size))
                if (
                    symbol.is_real
                    and isinstance(size, bela.Interval)
                    and size.sup.is_finite
                ):
                    inside = bela.Interval(
                        -size.sup, size.sup, size.right_open, size.right_open
                    )
                    subjects.append((symbol, inside))
            if name in self.bounds:
                subjects.append((symbol, interval(self.bounds[name])))
            for subject, allowed in subjects:
                truth = _decide(relation, subject, allowed)
                if truth is not None:
                    return bela.true if truth else bela.false
        return _oriented(relation)


def _decide(relation, subject, allowed):
    number = bela.Dummy("u", real=True)
    relation = relation.xreplace({subject: number})
    if relation in (bela.true, bela.false):
        return bool(relation)
    if relation.free_symbols != {number}:
        return None
    try:
        holds = relation.as_set()
        if allowed.is_subset(holds):
            return True
        if allowed.intersect(holds) is bela.S.EmptySet:
            return False
    except _UNDECIDED:
        pass
    return None


def _without_consequences(parts):
    """Leave out what follows from the equations: `m == n` if both are 0."""
    done = 0
    while done < len(parts):
        equation = parts[done]
        done += 1
        if not (isinstance(equation, bela.Eq) and equation.lhs.is_Symbol):
            continue
        symbol, value = equation.args
        if symbol in value.free_symbols:
            continue
        kept = []
        for part in parts:
            if part is not equation:
                part = _oriented(part.xreplace({symbol: value}))
            if part is not bela.true and part not in kept:
                kept.append(part)
        if kept != parts:
            parts, done = kept, 0
    return parts


def _oriented(relation):
    """A linear equation, solved for its first symbol."""
    if not isinstance(relation, bela.Eq):
        return relation
    difference = bela.expand(relation.lhs - relation.rhs)
    if not difference.free_symbols:
        return relation
    symbol = min(difference.free_symbols, key=str)
    factor = difference.coeff(symbol)
    rest = bela.expand(difference - factor * symbol)
    if not factor.is_Rational or factor == 0 or symbol in rest.free_symbols:
        return relation
    return bela.Eq(symbol, bela.expand(-rest / factor))


def _new_parts(condition, seen):
    """The condition without parts that an earlier clause has covered."""
    parts = condition.args if isinstance(condition, bela.Or) else (condition,)
    kept = []
    for part in parts:
        atoms = set(part.args) if isinstance(part, bela.And) else {part}
        if not any(earlier <= atoms for earlier in seen):
            kept.append(part)
            seen.append(atoms)
    return bela.Or(*kept)


def _absorbed(function, parts):
    """Leave out `p & q` beside `p` in an "or", and `p | q` in an "and"."""
    combined = function(*parts)
    if not isinstance(combined, function):
        return combined
    other = bela.Or if function is bela.And else bela.And
    parts = combined.args
    single = {p for p in parts if not isinstance(p, other)}
    kept = [
        p for p in parts if not (isinstance(p, other) and single.intersection(p.args))
    ]
    return function(*kept)

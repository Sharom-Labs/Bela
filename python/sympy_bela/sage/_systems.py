"""Systems of equations, and equations in several variables."""

import operator

from sympy_bela import sympy as bela
from sympy_bela.sage import _to_bela, _to_sage
from sympy_bela.sage._errors import ConversionError
from sympy_bela.sage._solution_sets import all_of

_UNSOLVED = (NotImplementedError, ValueError, TypeError, ArithmeticError)


def solve(equations, variables, domain=None):
    """One list for each solution, with one equation for each variable.

    If other solutions are possible, the last list has the system itself.
    """
    from sympy_bela.sage._solve import problem_names

    names, targets = problem_names(variables)
    converter = _to_bela.Converter(names=names)
    symbols = [
        names.symbol(v, {"real": True} if t.facts.get("real") else {})
        for v, t in zip(variables, targets, strict=True)
    ]
    if domain == "real":
        for target in targets:
            target.facts["real"] = True
    relations = [converter.convert(e) for e in equations]
    unchanged = [list(equations)]
    try:
        found, complete = _System(relations, symbols, targets).solve()
        back = _to_sage.Converter(names)
        answer = [
            [v == back.build(value) for v, value in zip(variables, s, strict=True)]
            for s in found
        ]
    except (ConversionError, *_UNSOLVED):
        return unchanged
    return answer if complete else answer + unchanged


class _System:
    def __init__(self, relations, symbols, targets):
        self.symbols = symbols
        self.targets = targets
        self.differences = [r.lhs - r.rhs for r in relations if isinstance(r, bela.Eq)]
        self.others = [r for r in relations if not isinstance(r, bela.Eq)]

    def solve(self):
        """Solutions as tuples of values, and whether these are all."""
        differences = []
        for difference in self.differences:
            if difference.free_symbols & set(self.symbols):
                differences.append(difference)
            elif bela.simplify(difference).is_zero is not True:
                return [], True
        if not differences:
            return [], False
        fractions = [bela.fraction(bela.together(d)) for d in differences]
        rational = all(
            top.is_polynomial(*self.symbols) and bottom.is_polynomial(*self.symbols)
            for top, bottom in fractions
        )
        if rational:
            tops = [top for top, _ in fractions]
            answers = bela.solve(tops, self.symbols, dict=True)
        else:
            answers = bela.solve(differences, self.symbols, dict=True)
        found, complete, values = [], rational, []
        for answer in answers:
            value = self._values(answer)
            if value is None:
                complete = False
            elif value not in values:
                values.append(value)
        if rational and complete:
            complete = _all_solutions(tops, self.symbols, values)
        for value in values:
            truth = self._holds(value, differences, fractions)
            if truth is None:
                complete = False
            elif truth:
                found.append(value)
        return found, complete

    def _values(self, answer):
        """A value for each symbol; one that stays free gets a new name."""
        if not set(answer) <= set(self.symbols):
            return None
        free = {}
        for symbol, target in zip(self.symbols, self.targets, strict=True):
            if symbol not in answer:
                facts = {"real": True} if target.facts.get("real") else {}
                if any(target.facts.get(w) for w in ("integer", "even", "odd")):
                    facts = {"integer": True}
                free[symbol] = bela.Dummy("r", **facts)
        values = tuple(answer.get(s, s).subs(free) for s in self.symbols)
        if any(v.free_symbols & set(self.symbols) for v in values):
            return None
        return values

    def _holds(self, values, differences, fractions):
        at = dict(zip(self.symbols, values, strict=True))
        checks = [
            target.admits(value)
            for target, value in zip(self.targets, values, strict=True)
        ]
        for difference in differences:
            checks.append(_is_zero(difference.subs(at, simultaneous=True)))
        for _, bottom in fractions:
            zero = _is_zero(bottom.subs(at, simultaneous=True))
            # A denominator with parameters vanishes only for some of them.
            checks.append(not zero)
        for relation in self.others:
            truth = relation.subs(at, simultaneous=True).doit()
            known = truth in (bela.true, bela.false)
            checks.append(bool(truth) if known else None)
        return all_of(checks)


def _is_zero(value):
    if value.has(bela.nan, bela.zoo, bela.oo, -bela.oo):
        return False
    if value.is_zero is not None:
        return value.is_zero
    if value.is_number:
        size = abs(complex(value.evalf(20)))
        return size < 1e-9
    return bool(bela.simplify(value).is_zero)


def _all_solutions(polynomials, symbols, values):
    """Whether a polynomial system has no other solutions than these."""
    if all(bela.Poly(p, *symbols).total_degree() <= 1 for p in polynomials):
        return True
    try:
        basis = bela.groebner(polynomials, *symbols, order="grevlex")
        if basis.exprs == [1]:
            return not values
        if not basis.is_zero_dimensional:
            return False
        return len(values) == _count(polynomials, symbols)
    except _UNSOLVED:
        return False


def _count(polynomials, symbols):
    """The number of different solutions of a system with finitely many.

    With the square-free part of a polynomial in each single variable, the
    ideal is radical (Seidenberg), and the monomials that no leading monomial
    divides are as many as the solutions.
    """
    radical = list(polynomials)
    for symbol in symbols:
        others = [s for s in symbols if s != symbol]
        basis = bela.groebner(polynomials, *others, symbol, order="lex")
        [single] = [p for p in basis.exprs if not p.free_symbols & set(others)]
        radical.append(bela.Poly(single, symbol).sqf_part().as_expr())
    basis = bela.groebner(radical, *symbols, order="grevlex")
    leading = [p.monoms(order="grevlex")[0] for p in basis.polys]
    seen, waiting = set(), [(0,) * len(symbols)]
    while waiting:
        monomial = waiting.pop()
        if monomial in seen or any(
            all(map(operator.le, lead, monomial)) for lead in leading
        ):
            continue
        seen.add(monomial)
        for i in range(len(symbols)):
            waiting.append(tuple(e + (i == j) for j, e in enumerate(monomial)))
    return len(seen)

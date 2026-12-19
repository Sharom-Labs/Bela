"""Exact bounded Laurent identities, including dead integer Piecewise arms."""

from fractions import Fraction as Q

from just.fuzzing._fuzz_extended_checks import good, rational
from just.fuzzing._wigner_certificates import dyadic


def check(m, original, candidate):
    if (
        not isinstance(candidate, m.Expr)
        or not candidate.free_symbols <= original.free_symbols
    ):
        return None
    symbols = tuple(sorted(original.free_symbols, key=repr))
    if len(symbols) > 5 or any(
        type(x) is not m.Symbol or x.is_commutative is not True for x in symbols
    ):
        return None
    zero = (0,) * len(symbols)
    fuel = 120

    def term(x, n):
        return tuple(n if x == y else 0 for y in symbols)

    def multiply(left, right):
        if len(left) * len(right) > 256:
            raise ValueError("Laurent product budget")
        product = {}
        for j, v in left.items():
            for k, w in right.items():
                key = tuple(a + b for a, b in zip(j, k))
                product[key] = product.get(key, Q(0)) + v * w
        return {k: v for k, v in product.items() if v}

    def visit(e, poles, *, conditions=True):
        nonlocal fuel
        fuel -= 1
        if fuel < 0:
            raise ValueError("Laurent expression budget")
        if type(e) is m.Symbol and e in symbols:
            return {term(e, 1): Q(1)}
        if e.func == m.Pow and e.base in symbols and e.exp.is_Integer:
            n = int(e.exp)
            if abs(n) > 16:
                raise ValueError("Laurent degree budget")
            if n < 0:
                poles.add(e.base)
            return {term(e.base, n): Q(1)}
        if e.func == m.Add:
            result = {}
            for a in e.args:
                for k, v in visit(a, poles, conditions=conditions).items():
                    result[k] = result.get(k, Q(0)) + v
            return {k: v for k, v in result.items() if v}
        if e.func == m.Mul:
            result = {zero: Q(1)}
            for a in e.args:
                result = multiply(result, visit(a, poles, conditions=conditions))
            return result
        if e.func == m.Pow and e.exp.is_Integer and 1 <= e.exp <= 4:
            base = visit(e.base, poles, conditions=conditions)
            result = {zero: Q(1)}
            for _ in range(int(e.exp)):
                result = multiply(result, base)
            return result
        if conditions and e.func == m.Piecewise and len(e.args) == 2:
            (value, guard), (_, default) = e.args
            if guard.func == m.Ne and default is m.true:
                guard_poles = set()
                a, b = (visit(t, guard_poles, conditions=False) for t in guard.args)
                delta = {k: a.get(k, 0) - b.get(k, 0) for k in a.keys() | b.keys()}
                coeffs = {k: v for k, v in delta.items() if k != zero and v}
                # An integer plus a noninteger rational cannot equal zero.
                integer_linear = {term(x, 1) for x in symbols if x.is_integer is True}
                if (
                    not guard_poles
                    and coeffs.keys() <= integer_linear
                    and all(v.denominator == 1 for v in coeffs.values())
                    and Q(delta.get(zero, 0)).denominator != 1
                ):
                    return visit(value, poles)
            raise ValueError("guard not universally true")
        if isinstance(e, m.Float):
            if abs(int(e._mpf_[2])) + int(e._mpf_[1]).bit_length() > 4096:
                raise ValueError("dyadic budget")
            v = dyadic(e)
        else:
            v = rational(e)
        return {zero: v} if v else {}

    try:
        left, right = set(), set()
        if visit(original, left) == visit(candidate, right) and left == right:
            return good()
    except (AttributeError, TypeError, ValueError, ArithmeticError):
        pass
    return None

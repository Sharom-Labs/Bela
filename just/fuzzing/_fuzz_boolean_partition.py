"""Independent exact truth partitions for Boolean combinations of thresholds."""

import operator
from collections import Counter
from fractions import Fraction
from itertools import pairwise

from just.fuzzing._fuzz_extended_checks import bad, good, rational, unknown

_COMPARE = {
    "==": operator.eq,
    "!=": operator.ne,
    "<": operator.lt,
    "<=": operator.le,
    ">": operator.gt,
    ">=": operator.ge,
}


def check(m, original, result):
    # Never decide feasibility with a CAS simplifier, substitution, or solver.
    symbols = original.free_symbols
    if len(symbols) != 1 or not result.free_symbols <= symbols:
        return unknown("not one shared Boolean threshold variable")
    (x,) = symbols
    if not isinstance(x, m.Symbol):
        return unknown("not a Boolean threshold symbol")
    facts = x._assumptions_orig
    if any(
        key not in ("commutative", "real", "extended_real") or value is not True
        for key, value in facts.items()
    ):
        return unknown("restricted threshold domain")
    boundaries = set()
    fuel = 512

    def endpoint(t):
        if t == -m.oo:
            return float("-inf")
        if t == m.oo:
            return float("inf")
        value = rational(t)
        boundaries.add(value)
        return value

    def affine(e):
        coeff, offset = None, Fraction(0)
        for term in m.Add.make_args(e):
            if term == x or (term.func == m.Mul and term.as_coeff_Mul()[1] == x):
                # A held x - 2*x cannot cancel at an infinite endpoint.
                if coeff is not None:
                    return None
                coeff = Fraction(1) if term == x else rational(term.as_coeff_Mul()[0])
            else:
                try:
                    offset += rational(term)
                except ValueError:
                    return None
        return (coeff, offset) if coeff else None

    def scaled_threshold(coeff, offset, bound):
        if bound in (m.oo, -m.oo):
            return endpoint(bound if coeff > 0 else -bound)
        cut = (rational(bound) - offset) / coeff
        boundaries.add(cut)
        return cut

    def compile_node(e):
        nonlocal fuel
        fuel -= 1
        if fuel < 0:
            raise ValueError("Boolean partition node budget")
        if e in (m.true, m.false):
            return lambda _: e == m.true
        if isinstance(e, m.Rel):
            cmp = _COMPARE[e.rel_op]
            left, right = e.lhs, e.rhs
            if (form := affine(left)) is not None:
                coeff, offset = form
                bound = scaled_threshold(coeff, offset, right)
                return (
                    (lambda at: cmp(at, bound))
                    if coeff > 0
                    else (lambda at: cmp(bound, at))
                )
            if (form := affine(right)) is not None:
                coeff, offset = form
                bound = scaled_threshold(coeff, offset, left)
                return (
                    (lambda at: cmp(bound, at))
                    if coeff > 0
                    else (lambda at: cmp(at, bound))
                )
            raise ValueError("not a direct or scaled threshold")
        if e.func in (m.And, m.Or, m.Not, m.Xor, m.Equivalent, m.Implies):
            args = tuple(compile_node(a) for a in e.args)
            if e.func == m.And:
                return lambda at: all(a(at) for a in args)
            if e.func == m.Or:
                return lambda at: any(a(at) for a in args)
            if e.func == m.Not:
                return lambda at: not args[0](at)
            if e.func == m.Xor:
                return lambda at: bool(sum(a(at) for a in args) % 2)
            if e.func == m.Equivalent:
                return lambda at: len({a(at) for a in args}) <= 1
            return lambda at: not args[0](at) or args[1](at)
        raise ValueError("not a threshold formula")

    left, right = compile_node(original), compile_node(result)
    cuts = sorted(boundaries)
    if len(cuts) > 32:
        return unknown("too many Boolean partition endpoints")
    probes = [*cuts, *((a + b) / 2 for a, b in pairwise(cuts))]
    probes.extend([cuts[0] - 1, cuts[-1] + 1] if cuts else [Fraction(0)])
    if facts.get("extended_real") and not facts.get("real"):
        probes.extend([float("-inf"), float("inf")])
    for at in probes:
        expected, actual = left(at), right(at)
        if expected != actual:
            return bad(
                "boolean-threshold-truth",
                at=str(at),
                expected=expected,
                returned=actual,
            )
    if facts.get("real") or facts.get("extended_real"):
        return good()
    return unknown("unrestricted symbol; certified only on real inputs")


_REVERSE_COMPARE = {"<": ">", "<=": ">=", ">": "<", ">=": "<=", "==": "==", "!=": "!="}


def infinite_threshold(m, relation):
    """Recognize a*x+b against signed infinity without changing its domain."""
    lhs, rhs = relation.lhs, relation.rhs
    compare = relation.rel_op
    if lhs in (m.oo, -m.oo):
        lhs, rhs = rhs, lhs
        compare = _REVERSE_COMPARE[compare]
    if rhs not in (m.oo, -m.oo):
        return relation
    candidates = []
    for term in m.Add.make_args(lhs):
        factor, tail = term.as_coeff_Mul()
        if term.is_Rational or term in (m.E, m.pi):
            continue
        finite_offset = (
            type(tail) is m.Symbol
            and tail.is_real is True
            and tail.is_finite is True
            and factor.is_Rational
        )
        candidates.append((factor, tail, finite_offset))
    if len(candidates) != 1:
        candidates = [item for item in candidates if not item[2]]
    if len(candidates) != 1:
        return relation
    factor, variable, _ = candidates[0]
    if type(variable) is not m.Symbol and not (
        type(variable) is m.Pow
        and type(variable.base) is m.Symbol
        and variable.exp.is_Integer
        and variable.exp.is_positive
    ):
        return relation
    if factor.is_Float:
        # Only the sign of this finite stored dyadic matters.
        sign, mantissa, _, _ = factor._mpf_
        coefficient_sign = (-1 if sign else 1) if mantissa else 0
    else:
        try:
            coefficient_sign = rational(factor)
        except ValueError:
            return relation
    if not coefficient_sign:
        return relation
    # A finite translation leaves both infinite endpoints unchanged. A
    # finite nonzero scale preserves them or swaps them with the order.
    if coefficient_sign < 0:
        rhs = -rhs
        compare = _REVERSE_COMPARE[compare]
    return variable, compare, rhs


def _rational_translation(m, lhs, kind, rhs):
    """Canonical affine translations against an exact real bound."""

    def literal(value):
        if value.is_Float and value.is_zero is True:
            return Fraction(0)
        return rational(value)

    original = (lhs, kind, rhs)
    try:
        bound = literal(rhs)
    except ValueError:
        try:
            bound = literal(lhs)
        except ValueError:
            return lhs, kind, rhs
        lhs, kind = rhs, _REVERSE_COMPARE[kind]
    terms = Counter()
    for term in m.Add.make_args(lhs):
        try:
            bound -= literal(term)
        except ValueError:
            terms[term] += 1
    if not terms:
        return original
    # Retain the nonconstant terms exactly, including duplicates in a held
    # sum. In particular, do not cancel terms that can be infinite.
    return ("translated-sum", frozenset(terms.items())), kind, bound


def _comparison_key(m, e):
    threshold = infinite_threshold(m, e)
    if isinstance(threshold, tuple):
        left, kind, right = threshold
    else:
        left, kind, right = _rational_translation(m, e.lhs, e.rel_op, e.rhs)
    if kind in ("==", "!="):
        return ("==", frozenset((left, right))), kind == "!="
    if kind in (">", "<="):
        left, right = right, left
    return ("<", left, right), kind in (">=", "<=")


def propositional(m, original, result):
    return _propositional(m, original, result, False) or _propositional(
        m, original, result, True
    )


def _propositional(m, original, result, complements):
    """Prove Boolean identities even when predicates are correlated.

    Independent assignments overapproximate feasible relational valuations:
    a match is a proof, but a mismatch refutes only unrestricted symbols.
    """
    from itertools import product

    atoms = {}
    comparisons = set()
    fuel = 128
    logic = m.logic.boolalg

    def compile_node(e):
        nonlocal fuel
        fuel -= 1
        if fuel < 0:
            raise ValueError("truth table node budget")
        if e in (m.true, m.false):
            return lambda _: e == m.true
        if isinstance(e, (m.Symbol, m.Rel)):
            negated = False
            if complements and isinstance(e, m.Rel):
                atom, negated = _comparison_key(m, e)
                comparisons.add(atom)
            else:
                atom = infinite_threshold(m, e) if isinstance(e, m.Rel) else e
            index = atoms.setdefault(atom, len(atoms))
            return lambda row: row[index] != negated
        funcs = {
            logic.And: all,
            logic.Or: any,
            logic.Not: lambda xs: not xs[0],
            logic.Xor: lambda xs: bool(sum(xs) % 2),
            logic.Equivalent: lambda xs: len(set(xs)) <= 1,
            logic.Implies: lambda xs: not xs[0] or xs[1],
            logic.ITE: lambda xs: xs[1] if xs[0] else xs[2],
        }
        if e.func not in funcs:
            raise ValueError("unsupported Boolean connective")
        fn = funcs[e.func]
        children = [compile_node(v) for v in e.args]
        return lambda row: fn([child(row) for child in children])

    try:
        left = compile_node(original)
        original_comparisons = comparisons.copy()
        comparisons.clear()
        right = compile_node(result)
        # Do not certify an erased or newly imposed comparison domain in
        # this path. On each shared domain, >= is the complement of <.
        if complements and original_comparisons != comparisons:
            return None
    except (ValueError, AttributeError):
        return None
    if len(atoms) > 8:
        return None
    for row in product((False, True), repeat=len(atoms)):
        if left(row) != right(row):
            if all(type(a) is m.Symbol and not a._assumptions_orig for a in atoms):
                return bad(
                    "propositional-truth", assignment=dict(zip(map(str, atoms), row))
                )
            return None
    return good()

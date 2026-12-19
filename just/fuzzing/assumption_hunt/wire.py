"""Transport real region structure without invoking backend simplifiers."""

import sympy as S
from region import Unsupported, X


def scalar(m, e, x):
    if e == x:
        return X
    if e.is_Atom:
        return S.sympify(m.srepr(e)) if m is not S else e
    args = tuple(scalar(m, a, x) for a in e.args)
    name = e.func.__name__
    if name in {
        "Add",
        "Mul",
        "Pow",
        "Piecewise",
        "Abs",
        "sign",
        "Equality",
        "Unequality",
        "StrictGreaterThan",
        "GreaterThan",
        "StrictLessThan",
        "LessThan",
        "sin",
        "cos",
        "log",
        "exp",
        "tanh",
        "coth",
        "asin",
        "acos",
    }:
        return getattr(S, name)(*args, evaluate=False)
    if name == "ExprCondPair":
        return S.functions.elementary.piecewise.ExprCondPair(*args)
    if name in {"ComplexRootOf", "CRootOf"}:
        return S.CRootOf(*args)
    raise Unsupported(f"unknown scalar output: {name}")


def region(m, value, x):
    def read(e):
        return scalar(m, e, x)

    def rec(v):
        if v is True or v == m.true or v == m.S.Reals:
            return ("const", True)
        if v is False or v == m.false or v == m.S.EmptySet:
            return ("const", False)
        if getattr(v, "is_Relational", False):
            return ("rel", v.rel_op, read(v.lhs), read(v.rhs))
        if isinstance(v, m.Interval):
            return (
                "interval",
                read(v.start),
                read(v.end),
                bool(v.left_open),
                bool(v.right_open),
            )
        if isinstance(v, m.FiniteSet):
            return ("points", *map(read, v.args))
        for names, tag in (
            (("Or", "Union"), "or"),
            (("And", "Intersection"), "and"),
            (("Complement",), "diff"),
            (("Not",), "not"),
            (("Xor", "SymmetricDifference"), "xor"),
        ):
            if any(v.func is getattr(m, name) for name in names):
                return (tag, *map(rec, v.args))
        raise Unsupported(f"unknown region output: {v}")

    return rec(value)


def source(c):
    x, v = c.inputs(S, oracle=True)
    part = lambda w: region(S, w, x)
    if isinstance(v, list):
        return ("and", *map(part, v))
    if isinstance(v, tuple):
        return (
            {"union": "or", "intersect": "and", "difference": "diff"}[c.op],
            *map(part, v),
        )
    return part(v)
